// Migrations are constructed by domain, and stored in a table in the connection db with domain name,
// effected tables, actual query text, and order.
// If any of the query texts of completed migrations don't match, migrating fails with a `MigrationMismatch`
// Otherwise any missing migrations are run on the connection

use std::ffi::CString;

use anyhow::{Context as _, Result};
use indoc::indoc;
use libsqlite3_sys::{
    SQLITE_CONSTRAINT, SQLITE_CORRUPT, SQLITE_ERROR, SQLITE_NOTADB, sqlite3_exec,
};
use thiserror::Error;

use crate::connection::{Connection, SqliteError};

/// The database has completed other migrations than the ones that the caller knows, so its schema
/// may not match what this version expects.
#[derive(Debug, Error)]
pub enum MigrationMismatch {
    /// A newer version of the app migrated the database, and not all of its migrations are additive.
    #[error(
        "{domain} has {completed} completed migrations, but only {known} are known. A newer version likely migrated this database."
    )]
    Unknown {
        domain: &'static str,
        known: usize,
        completed: usize,
    },
    #[error(
        "Migration changed for {domain} at step {index}\n\nStored migration:\n{stored}\n\nProposed migration:\n{proposed}"
    )]
    Changed {
        domain: &'static str,
        index: usize,
        stored: String,
        proposed: String,
    },
}

/// Whether a database couldn't be opened because of what's in it: its schema isn't one that this
/// version can work with, or it's corrupt. Other causes, like a lock or a full disk, can go away.
pub fn is_unreadable_database_error(error: &anyhow::Error) -> bool {
    error.is::<MigrationMismatch>()
        || error.downcast_ref::<SqliteError>().is_some_and(|error| {
            matches!(
                error.primary_code(),
                SQLITE_ERROR | SQLITE_CONSTRAINT | SQLITE_CORRUPT | SQLITE_NOTADB
            )
        })
}

/// Whether a migration only creates tables or indexes, or adds columns. A version of the app
/// that doesn't know such a migration still works, because its queries name their columns.
/// A unique index isn't additive: rows that the older version inserts can violate it.
fn is_additive_migration(migration: &str) -> bool {
    migration.split(';').all(|statement| {
        let mut words = statement.split_whitespace().map(str::to_ascii_uppercase);
        match words.next().as_deref() {
            None => true,
            Some("CREATE") => matches!(words.next().as_deref(), Some("TABLE" | "INDEX")),
            Some("ALTER") => {
                words.next().as_deref() == Some("TABLE") && words.nth(1).as_deref() == Some("ADD")
            }
            _ => false,
        }
    })
}

impl Connection {
    fn eager_exec(&self, sql: &str) -> anyhow::Result<()> {
        let sql_str = CString::new(sql).context("Error creating cstr")?;
        unsafe {
            sqlite3_exec(
                self.sqlite3,
                sql_str.as_c_str().as_ptr(),
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
        }
        self.last_error()
            .with_context(|| format!("Prepare call failed for query:\n{}", sql))?;

        Ok(())
    }

    /// Migrate the database, for the given domain.
    /// Note: Unlike everything else in SQLez, migrations are run eagerly, without first
    /// preparing the SQL statements. This makes it possible to do multi-statement schema
    /// updates in a single string without running into prepare errors.
    pub fn migrate(&self, domain: &'static str, migrations: &[&'static str]) -> Result<()> {
        self.with_savepoint("migrating", || {
            // Setup the migrations table unconditionally
            self.exec(indoc! {"
                CREATE TABLE IF NOT EXISTS migrations (
                    domain TEXT,
                    step INTEGER,
                    migration TEXT
                )"})?()?;

            let completed_migrations =
                self.select_bound::<&str, (String, usize, String)>(indoc! {"
                    SELECT domain, step, migration FROM migrations
                    WHERE domain = ?
                    ORDER BY step
                    "})?(domain)?;

            if completed_migrations
                .iter()
                .skip(migrations.len())
                .any(|(_, _, migration)| !is_additive_migration(migration))
            {
                anyhow::bail!(MigrationMismatch::Unknown {
                    domain,
                    known: migrations.len(),
                    completed: completed_migrations.len(),
                });
            }

            let mut store_completed_migration = self
                .exec_bound("INSERT INTO migrations (domain, step, migration) VALUES (?, ?, ?)")?;

            let mut did_migrate = false;
            for (index, migration) in migrations.iter().enumerate() {
                if completed_migrations
                    .get(index)
                    .is_some_and(|(_, _, completed)| completed.as_str() == *migration)
                {
                    continue;
                }
                let migration =
                    sqlformat::format(migration, &sqlformat::QueryParams::None, Default::default());
                if let Some((_, _, completed_migration)) = completed_migrations.get(index) {
                    // Reformat completed migrations with the current `sqlformat` version, so that past migrations stored
                    // conform to the new formatting rules.
                    let completed_migration = sqlformat::format(
                        completed_migration,
                        &sqlformat::QueryParams::None,
                        Default::default(),
                    );
                    if completed_migration == migration {
                        // Migration already run. Continue
                        continue;
                    } else {
                        anyhow::bail!(MigrationMismatch::Changed {
                            domain,
                            index,
                            stored: completed_migration,
                            proposed: migration,
                        });
                    }
                }

                self.eager_exec(&migration)?;
                did_migrate = true;
                store_completed_migration((domain, index, migration))?;
            }

            if did_migrate {
                self.delete_rows_with_orphaned_foreign_key_references()?;
                self.exec("PRAGMA foreign_key_check;")?()?;
            }

            Ok(())
        })
    }

    /// Delete any rows that were orphaned by a migration. This is needed
    /// because we disable foreign key constraints during migrations, so
    /// that it's possible to re-create a table with the same name, without
    /// deleting all associated data.
    fn delete_rows_with_orphaned_foreign_key_references(&self) -> Result<()> {
        let foreign_key_info: Vec<(String, String, String, String)> = self.select(
            r#"
                SELECT DISTINCT
                    schema.name as child_table,
                    foreign_keys.[from] as child_key,
                    foreign_keys.[table] as parent_table,
                    foreign_keys.[to] as parent_key
                FROM sqlite_schema schema
                JOIN pragma_foreign_key_list(schema.name) foreign_keys
                WHERE
                    schema.type = 'table' AND
                    schema.name NOT LIKE "sqlite_%"
            "#,
        )?()?;

        if !foreign_key_info.is_empty() {
            log::info!(
                "Found {} foreign key relationships to check",
                foreign_key_info.len()
            );
        }

        for (child_table, child_key, parent_table, parent_key) in foreign_key_info {
            self.exec(&format!(
                "
                DELETE FROM {child_table}
                WHERE {child_key} IS NOT NULL and {child_key} NOT IN
                (SELECT {parent_key} FROM {parent_table})
                "
            ))?()?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use indoc::indoc;

    use crate::{
        connection::Connection,
        migrations::{MigrationMismatch, is_additive_migration, is_unreadable_database_error},
    };

    #[test]
    fn test_migrations_are_added_to_table() {
        let connection = Connection::open_memory(Some("migrations_are_added_to_table"));

        // Create first migration with a single step and run it
        connection
            .migrate(
                "test",
                &[indoc! {"
                CREATE TABLE test1 (
                    a TEXT,
                    b TEXT
                )"}],
            )
            .unwrap();

        // Verify it got added to the migrations table
        assert_eq!(
            &connection
                .select::<String>("SELECT (migration) FROM migrations")
                .unwrap()()
            .unwrap()[..],
            &[indoc! {"CREATE TABLE test1 (a TEXT, b TEXT)"}],
        );

        // Add another step to the migration and run it again
        connection
            .migrate(
                "test",
                &[
                    indoc! {"
                    CREATE TABLE test1 (
                        a TEXT,
                        b TEXT
                    )"},
                    indoc! {"
                    CREATE TABLE test2 (
                        c TEXT,
                        d TEXT
                    )"},
                ],
            )
            .unwrap();

        // Verify it is also added to the migrations table
        assert_eq!(
            &connection
                .select::<String>("SELECT (migration) FROM migrations")
                .unwrap()()
            .unwrap()[..],
            &[
                indoc! {"CREATE TABLE test1 (a TEXT, b TEXT)"},
                indoc! {"CREATE TABLE test2 (c TEXT, d TEXT)"},
            ],
        );
    }

    #[test]
    fn test_migration_setup_works() {
        let connection = Connection::open_memory(Some("migration_setup_works"));

        connection
            .exec(indoc! {"
                CREATE TABLE IF NOT EXISTS migrations (
                    domain TEXT,
                    step INTEGER,
                    migration TEXT
                );"})
            .unwrap()()
        .unwrap();

        let mut store_completed_migration = connection
            .exec_bound::<(&str, usize, String)>(indoc! {"
                INSERT INTO migrations (domain, step, migration)
                VALUES (?, ?, ?)"})
            .unwrap();

        let domain = "test_domain";
        for i in 0..5 {
            // Create a table forcing a schema change
            connection
                .exec(&format!("CREATE TABLE table{} ( test TEXT );", i))
                .unwrap()()
            .unwrap();

            store_completed_migration((domain, i, i.to_string())).unwrap();
        }
    }

    #[test]
    fn migrations_dont_rerun() {
        let connection = Connection::open_memory(Some("migrations_dont_rerun"));

        // Create migration which clears a table

        // Manually create the table for that migration with a row
        connection
            .exec(indoc! {"
                CREATE TABLE test_table (
                    test_column INTEGER
                );"})
            .unwrap()()
        .unwrap();
        connection
            .exec(indoc! {"
            INSERT INTO test_table (test_column) VALUES (1);"})
            .unwrap()()
        .unwrap();

        assert_eq!(
            connection
                .select_row::<usize>("SELECT * FROM test_table")
                .unwrap()()
            .unwrap(),
            Some(1)
        );

        // Run the migration verifying that the row got dropped
        connection
            .migrate("test", &["DELETE FROM test_table"])
            .unwrap();
        assert_eq!(
            connection
                .select_row::<usize>("SELECT * FROM test_table")
                .unwrap()()
            .unwrap(),
            None
        );

        // Recreate the dropped row
        connection
            .exec("INSERT INTO test_table (test_column) VALUES (2)")
            .unwrap()()
        .unwrap();

        // Run the same migration again and verify that the table was left unchanged
        connection
            .migrate("test", &["DELETE FROM test_table"])
            .unwrap();
        assert_eq!(
            connection
                .select_row::<usize>("SELECT * FROM test_table")
                .unwrap()()
            .unwrap(),
            Some(2)
        );
    }

    #[test]
    fn changed_migration_fails() {
        let connection = Connection::open_memory(Some("changed_migration_fails"));

        // Create a migration with two steps and run it
        connection
            .migrate(
                "test migration",
                &[
                    "CREATE TABLE test (col INTEGER)",
                    "INSERT INTO test (col) VALUES (1)",
                ],
            )
            .unwrap();

        // Create another migration with the same domain but different steps
        let error = connection
            .migrate(
                "test migration",
                &[
                    "CREATE TABLE test (color INTEGER )",
                    "INSERT INTO test (color) VALUES (1)",
                ],
            )
            .unwrap_err();

        let Some(MigrationMismatch::Changed {
            index,
            stored,
            proposed,
            ..
        }) = error.downcast_ref()
        else {
            panic!("unexpected error: {error:?}");
        };
        assert_eq!(*index, 0);
        assert_eq!(stored, "CREATE TABLE test (col INTEGER)");
        assert_eq!(proposed, "CREATE TABLE test (color INTEGER)");
    }

    #[test]
    fn only_errors_from_the_contents_make_a_database_unreadable() {
        let name = "only_errors_from_the_contents_make_a_database_unreadable";
        let connection = Connection::open_memory(Some(name));
        let migrate = |migrations| connection.migrate("test", migrations);
        migrate(&["CREATE TABLE test (col INTEGER)"]).unwrap();

        let changed = migrate(&["CREATE TABLE test (color INTEGER)"]).unwrap_err();
        assert!(is_unreadable_database_error(&changed));
        let failing = migrate(&[
            "CREATE TABLE test (col INTEGER)",
            "ALTER TABLE missing ADD COLUMN col INTEGER",
        ])
        .unwrap_err();
        assert!(is_unreadable_database_error(&failing), "{failing:?}");

        connection.exec("PRAGMA max_page_count = 5").unwrap()().unwrap();
        let full = migrate(&[
            "CREATE TABLE test (col INTEGER)",
            "INSERT INTO test (col) VALUES (zeroblob(100000))",
        ])
        .unwrap_err();
        assert!(format!("{full:?}").contains("disk is full"), "{full:?}");
        assert!(!is_unreadable_database_error(&full), "{full:?}");

        let locking_connection = Connection::open_memory(Some(name));
        locking_connection.exec("BEGIN IMMEDIATE").unwrap()().unwrap();
        let locked = connection
            .exec("INSERT INTO test (col) VALUES (1)")
            .and_then(|mut insert| insert())
            .unwrap_err();
        assert!(!is_unreadable_database_error(&locked), "{locked:?}");
    }

    #[test]
    fn migrations_from_newer_version() {
        let connection = Connection::open_memory(Some("migrations_from_newer_version"));
        let migrations = [
            "CREATE TABLE test (col INTEGER)",
            "ALTER TABLE test ADD COLUMN added TEXT; CREATE INDEX test_col ON test (col)",
            "ALTER TABLE test RENAME COLUMN col TO renamed",
        ];
        let migrate = |known| connection.migrate("test", &migrations[..known]);

        let is_unknown = |result: anyhow::Result<()>| {
            matches!(
                result.unwrap_err().downcast_ref(),
                Some(MigrationMismatch::Unknown { .. })
            )
        };

        migrate(2).unwrap();
        migrate(1).unwrap();

        migrate(3).unwrap();
        assert!(is_unknown(migrate(2)));
        assert!(is_unknown(migrate(1)));
    }

    #[test]
    fn non_additive_migrations() {
        for migration in [
            "CREATE UNIQUE INDEX test_col ON test (col)",
            "ALTER TABLE test DROP COLUMN col",
            "CREATE TABLE test_2 (col INTEGER); DROP TABLE test",
            "UPDATE test SET col = 1",
        ] {
            assert!(!is_additive_migration(migration), "{migration}");
        }
    }

    #[test]
    fn test_create_alter_drop() {
        let connection = Connection::open_memory(Some("test_create_alter_drop"));

        connection
            .migrate("first_migration", &["CREATE TABLE table1(a TEXT) STRICT;"])
            .unwrap();

        connection
            .exec("INSERT INTO table1(a) VALUES (\"test text\");")
            .unwrap()()
        .unwrap();

        connection
            .migrate(
                "second_migration",
                &[indoc! {"
                    CREATE TABLE table2(b TEXT) STRICT;

                    INSERT INTO table2 (b)
                    SELECT a FROM table1;

                    DROP TABLE table1;

                    ALTER TABLE table2 RENAME TO table1;
                "}],
            )
            .unwrap();

        let res = &connection.select::<String>("SELECT b FROM table1").unwrap()().unwrap()[0];

        assert_eq!(res, "test text");
    }
}
