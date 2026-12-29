pub mod kvp;
pub mod query;

// Re-export
pub use anyhow;
use anyhow::Context as _;
pub use gpui;
use gpui::{App, AppContext, Global};
pub use indoc::indoc;
pub use inventory;
pub use paths::database_dir;
pub use sqlez;
pub use sqlez_macros;
pub use uuid;

use codecraft_env_vars::CODECRAFT_STATELESS;
pub use release_channel::RELEASE_CHANNEL;
use release_channel::ReleaseChannel;
use sqlez::domain::Migrator;
use sqlez::migrations::is_unreadable_database_error;
use sqlez::thread_safe_connection::ThreadSafeConnection;
use sqlez_macros::sql;
use std::fs::create_dir_all;
use std::future::Future;
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "test-support"))]
use std::sync::LazyLock;
use std::sync::OnceLock;
use util::{ResultExt, maybe};

/// A migration registered via `static_connection!` and collected at link time.
pub struct DomainMigration {
    pub name: &'static str,
    pub migrations: &'static [&'static str],
    pub dependencies: &'static [&'static str],
}

inventory::collect!(DomainMigration);

/// The shared database connection backing all domain-specific DB wrappers.
/// Set as a GPUI global per-App. Falls back to a shared LazyLock if not set.
pub struct AppDatabase(pub ThreadSafeConnection);

impl Global for AppDatabase {}

/// Migrator that runs all inventory-registered domain migrations.
pub struct AppMigrator;

impl Migrator for AppMigrator {
    fn migrate(connection: &sqlez::connection::Connection) -> anyhow::Result<()> {
        let registrations: Vec<&DomainMigration> = inventory::iter::<DomainMigration>().collect();
        let sorted = topological_sort(&registrations);
        for reg in &sorted {
            connection.migrate(reg.name, reg.migrations)?;
        }
        Ok(())
    }
}

impl AppDatabase {
    /// Opens the production database and runs all inventory-registered
    /// migrations in dependency order.
    ///
    /// Only the sole running instance replaces a database that it can't read, because
    /// another one may still be using it.
    pub fn new(is_only_instance: bool) -> Self {
        let (connection, failure) = gpui::block_on(open_db::<AppMigrator>(
            database_dir(),
            *RELEASE_CHANNEL,
            is_only_instance,
        ));
        if let Some(failure) = failure {
            FILE_DB_FAILURE.get_or_init(|| failure);
        }
        Self(connection)
    }

    /// Creates a new in-memory database with a unique name and runs all
    /// inventory-registered migrations in dependency order.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_new() -> Self {
        let name = format!("test-db-{}", uuid::Uuid::new_v4());
        let connection = gpui::block_on(open_test_db::<AppMigrator>(&name));
        Self(connection)
    }

    /// Returns the per-App connection if set, otherwise falls back to
    /// the shared LazyLock.
    pub fn global(cx: &App) -> &ThreadSafeConnection {
        #[allow(unreachable_code)]
        if let Some(db) = cx.try_global::<Self>() {
            return &db.0;
        } else {
            #[cfg(any(feature = "test-support", test))]
            return &TEST_APP_DATABASE.0;

            panic!("database not initialized")
        }
    }
}

fn topological_sort<'a>(registrations: &[&'a DomainMigration]) -> Vec<&'a DomainMigration> {
    let mut sorted: Vec<&DomainMigration> = Vec::new();
    let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();

    fn visit<'a>(
        name: &str,
        registrations: &[&'a DomainMigration],
        sorted: &mut Vec<&'a DomainMigration>,
        visited: &mut std::collections::HashSet<&'a str>,
    ) {
        if visited.contains(name) {
            return;
        }
        if let Some(reg) = registrations.iter().find(|r| r.name == name) {
            for dep in reg.dependencies {
                visit(dep, registrations, sorted, visited);
            }
            visited.insert(reg.name);
            sorted.push(reg);
        }
    }

    for reg in registrations {
        visit(reg.name, registrations, &mut sorted, &mut visited);
    }
    sorted
}

/// Shared fallback `AppDatabase` used when no per-App global is set.
#[cfg(any(test, feature = "test-support"))]
static TEST_APP_DATABASE: LazyLock<AppDatabase> = LazyLock::new(AppDatabase::test_new);

const CONNECTION_INITIALIZE_QUERY: &str = sql!(
    PRAGMA foreign_keys=TRUE;
);

const DB_INITIALIZE_QUERY: &str = sql!(
    PRAGMA journal_mode=WAL;
    PRAGMA busy_timeout=500;
    PRAGMA case_sensitive_like=TRUE;
    PRAGMA synchronous=NORMAL;
);

const FALLBACK_DB_NAME: &str = "FALLBACK_MEMORY_DB";

const DB_FILE_NAME: &str = "db.sqlite";

static FILE_DB_FAILURE: OnceLock<FileDbFailure> = OnceLock::new();

/// What happened when the database file couldn't be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileDbFailure {
    /// This version can't read the database, so a new one replaced it.
    Replaced { backup_dir: PathBuf },
    /// An in-memory database stands in for the file, so nothing is saved.
    NotLoaded,
}

pub fn file_db_failure() -> Option<&'static FileDbFailure> {
    FILE_DB_FAILURE.get()
}

/// Returns the path to the `AppDatabase` SQLite file for the given release channel
/// under `db_dir`.
pub fn db_path(db_dir: &Path, channel: ReleaseChannel) -> PathBuf {
    db_dir
        .join(format!("0-{}", channel.dev_name()))
        .join(DB_FILE_NAME)
}

/// Opens or creates the database of the given release channel.
///
/// If `replace_unreadable` is set, a database that this version can't read is kept as a backup,
/// and a new one replaces it. If the database can't be opened otherwise, an in-memory one stands
/// in for it.
async fn open_db<M: Migrator + 'static>(
    db_dir: &Path,
    channel: ReleaseChannel,
    replace_unreadable: bool,
) -> (ThreadSafeConnection, Option<FileDbFailure>) {
    if *CODECRAFT_STATELESS {
        return (open_fallback_db::<M>().await, None);
    }

    let db_path = db_path(db_dir, channel);
    let error = match open_main_db::<M>(&db_path).await {
        Ok(connection) => return (connection, None),
        Err(error) => error,
    };
    log::error!("Failed to open database {}: {error:#}", db_path.display());

    if replace_unreadable && is_unreadable_database_error(&error) {
        let replaced = maybe!(async {
            let backup_dir = back_up_db(&db_path)?;
            log::warn!("Kept the database in {}", backup_dir.display());
            let connection = open_main_db::<M>(&db_path).await?;
            anyhow::Ok((connection, backup_dir))
        })
        .await
        .context("Failed to replace the database")
        .log_err();
        if let Some((connection, backup_dir)) = replaced {
            return (connection, Some(FileDbFailure::Replaced { backup_dir }));
        }
    }

    (
        open_fallback_db::<M>().await,
        Some(FileDbFailure::NotLoaded),
    )
}

/// Moves the directory of the database, because SQLite keeps parts of the database in other
/// files next to it.
fn back_up_db(db_path: &Path) -> anyhow::Result<PathBuf> {
    let db_dir = db_path.parent().context("database has no directory")?;
    let name = db_dir
        .file_name()
        .context("database directory has no name")?
        .to_string_lossy();
    let mut index = 1;
    let backup_dir = loop {
        let backup_dir = db_dir.with_file_name(format!("{name}-backup-{index}"));
        if !backup_dir.try_exists()? {
            break backup_dir;
        }
        index += 1;
    };
    std::fs::rename(db_dir, &backup_dir)?;
    Ok(backup_dir)
}

async fn open_main_db<M: Migrator>(db_path: &Path) -> anyhow::Result<ThreadSafeConnection> {
    log::trace!("Opening database {}", db_path.display());
    if let Some(parent) = db_path.parent() {
        create_dir_all(parent).context("Could not create db directory")?;
    }
    ThreadSafeConnection::builder::<M>(db_path.to_string_lossy().as_ref(), true)
        .with_db_initialization_query(DB_INITIALIZE_QUERY)
        .with_connection_initialize_query(CONNECTION_INITIALIZE_QUERY)
        .build()
        .await
}

async fn open_fallback_db<M: Migrator>() -> ThreadSafeConnection {
    log::warn!("Opening fallback in-memory database");
    ThreadSafeConnection::builder::<M>(FALLBACK_DB_NAME, false)
        .with_db_initialization_query(DB_INITIALIZE_QUERY)
        .with_connection_initialize_query(CONNECTION_INITIALIZE_QUERY)
        .build()
        .await
        .expect(
            "Fallback in memory database failed. Likely initialization queries or migrations have fundamental errors",
        )
}

#[cfg(any(test, feature = "test-support"))]
pub async fn open_test_db<M: Migrator>(db_name: &str) -> ThreadSafeConnection {
    use sqlez::thread_safe_connection::locking_queue;

    ThreadSafeConnection::builder::<M>(db_name, false)
        .with_db_initialization_query(DB_INITIALIZE_QUERY)
        .with_connection_initialize_query(CONNECTION_INITIALIZE_QUERY)
        // Serialize queued writes via a mutex and run them synchronously
        .with_write_queue_constructor(locking_queue())
        .build()
        .await
        .unwrap()
}

/// Implements a basic DB wrapper for a given domain
///
/// Arguments:
/// - type of connection wrapper
/// - dependencies, whose migrations should be run prior to this domain's migrations
#[macro_export]
macro_rules! static_connection {
    ($t:ident, [ $($d:ty),* ]) => {
        impl ::std::ops::Deref for $t {
            type Target = $crate::sqlez::thread_safe_connection::ThreadSafeConnection;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl ::std::clone::Clone for $t {
            fn clone(&self) -> Self {
                $t(self.0.clone())
            }
        }

        impl $t {
            /// Returns an instance backed by the per-App database if set,
            /// or the shared fallback connection otherwise.
            pub fn global(cx: &$crate::gpui::App) -> Self {
                $t($crate::AppDatabase::global(cx).clone())
            }

            #[cfg(any(test, feature = "test-support"))]
            pub async fn open_test_db(name: &'static str) -> Self {
                $t($crate::open_test_db::<$t>(name).await)
            }
        }

        $crate::inventory::submit! {
            $crate::DomainMigration {
                name: <$t as $crate::sqlez::domain::Domain>::NAME,
                migrations: <$t as $crate::sqlez::domain::Domain>::MIGRATIONS,
                dependencies: &[$(<$d as $crate::sqlez::domain::Domain>::NAME),*],
            }
        }
    }
}

pub fn write_and_log<F>(cx: &App, db_write: impl FnOnce() -> F + Send + 'static)
where
    F: Future<Output = anyhow::Result<()>> + Send,
{
    cx.background_spawn(async move { db_write().await.log_err() })
        .detach()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, thread};

    use release_channel::ReleaseChannel;
    use sqlez::{connection::Connection, domain::Domain};
    use sqlez_macros::sql;

    use crate::{DB_FILE_NAME, FileDbFailure, db_path, open_db};

    // Test bad migration panics
    #[gpui::test]
    #[should_panic]
    async fn test_bad_migration_panics() {
        enum BadDB {}

        impl Domain for BadDB {
            const NAME: &str = "db_tests";
            const MIGRATIONS: &[&str] = &[
                sql!(CREATE TABLE test(value);),
                // failure because test already exists
                sql!(CREATE TABLE test(value);),
            ];
        }

        let tempdir = tempfile::Builder::new()
            .prefix("DbTests")
            .tempdir()
            .unwrap();
        let _bad_db = open_db::<BadDB>(tempdir.path(), ReleaseChannel::Dev, true).await;
    }

    #[gpui::test]
    async fn test_unreadable_db_is_replaced(cx: &mut gpui::TestAppContext) {
        cx.executor().allow_parking();

        enum OldDB {}

        impl Domain for OldDB {
            const NAME: &str = "unreadable_db_tests";
            const MIGRATIONS: &[&str] = &[sql!(CREATE TABLE old(value);)];
        }

        enum NewDB {}

        impl Domain for NewDB {
            const NAME: &str = "unreadable_db_tests"; //Notice same name
            const MIGRATIONS: &[&str] = &[sql!(CREATE TABLE new(value);)];
        }

        let tempdir = tempfile::Builder::new()
            .prefix("DbTests")
            .tempdir()
            .unwrap();
        let db_dir = tempdir.path();
        let old_values = |db_file: &Path| {
            Connection::open_file(&db_file.to_string_lossy())
                .select::<usize>("SELECT value FROM old")
                .unwrap()()
            .unwrap()
        };

        let (old_db, failure) = open_db::<OldDB>(db_dir, ReleaseChannel::Dev, true).await;
        assert!(old_db.persistent());
        assert_eq!(failure, None);
        old_db
            .write(|connection| {
                connection
                    .exec("INSERT INTO old(value) VALUES (7)")
                    .unwrap()()
            })
            .await
            .unwrap();
        drop(old_db);

        // Another instance may be using the database.
        let (new_db, failure) = open_db::<NewDB>(db_dir, ReleaseChannel::Dev, false).await;
        assert!(!new_db.persistent());
        assert_eq!(failure, Some(FileDbFailure::NotLoaded));
        assert_eq!(old_values(&db_path(db_dir, ReleaseChannel::Dev)), [7]);

        let (new_db, failure) = open_db::<NewDB>(db_dir, ReleaseChannel::Dev, true).await;
        assert!(new_db.persistent());
        let backup_dir = db_dir.join("0-dev-backup-1");
        assert_eq!(
            failure,
            Some(FileDbFailure::Replaced {
                backup_dir: backup_dir.clone()
            })
        );
        assert_eq!(old_values(&backup_dir.join(DB_FILE_NAME)), [7]);
        new_db
            .write(|connection| {
                connection
                    .exec("INSERT INTO new(value) VALUES (8)")
                    .unwrap()()
            })
            .await
            .unwrap();
        drop(new_db);

        let (new_db, failure) = open_db::<NewDB>(db_dir, ReleaseChannel::Dev, true).await;
        assert_eq!(failure, None);
        assert_eq!(
            new_db.select_row::<usize>("SELECT value FROM new").unwrap()().unwrap(),
            Some(8)
        );
        drop(new_db);

        let (_, failure) = open_db::<OldDB>(db_dir, ReleaseChannel::Dev, true).await;
        assert_eq!(
            failure,
            Some(FileDbFailure::Replaced {
                backup_dir: db_dir.join("0-dev-backup-2")
            })
        );
        assert_eq!(old_values(&backup_dir.join(DB_FILE_NAME)), [7]);
    }

    #[gpui::test]
    async fn test_corrupt_db_is_replaced(cx: &mut gpui::TestAppContext) {
        cx.executor().allow_parking();

        enum TestDB {}

        impl Domain for TestDB {
            const NAME: &str = "corrupt_db_tests";
            const MIGRATIONS: &[&str] = &[sql!(CREATE TABLE corrupt(value);)];
        }

        let tempdir = tempfile::Builder::new()
            .prefix("DbTests")
            .tempdir()
            .unwrap();
        let db_path = db_path(tempdir.path(), ReleaseChannel::Dev);
        let contents = "not a database".repeat(1000);
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        fs::write(&db_path, &contents).unwrap();

        let (db, failure) = open_db::<TestDB>(tempdir.path(), ReleaseChannel::Dev, true).await;
        assert!(db.persistent());
        let backup_dir = tempdir.path().join("0-dev-backup-1");
        assert_eq!(
            fs::read_to_string(backup_dir.join(DB_FILE_NAME)).unwrap(),
            contents
        );
        assert_eq!(failure, Some(FileDbFailure::Replaced { backup_dir }));
    }

    #[gpui::test]
    async fn test_db_stays_when_it_cannot_be_opened(cx: &mut gpui::TestAppContext) {
        cx.executor().allow_parking();

        enum TestDB {}

        impl Domain for TestDB {
            const NAME: &str = "blocked_db_tests";
            const MIGRATIONS: &[&str] = &[sql!(CREATE TABLE blocked(value);)];
        }

        let tempdir = tempfile::Builder::new()
            .prefix("DbTests")
            .tempdir()
            .unwrap();
        let blocked_dir = tempdir.path().join("0-dev");
        fs::write(&blocked_dir, "").unwrap();

        let (db, failure) = open_db::<TestDB>(tempdir.path(), ReleaseChannel::Dev, true).await;
        assert!(!db.persistent());
        assert_eq!(failure, Some(FileDbFailure::NotLoaded));
        assert!(blocked_dir.is_file());
    }

    /// Test that DB exists but can't be read, and that several instances fall back to memory
    #[gpui::test(iterations = 30)]
    async fn test_simultaneous_db_corruption(cx: &mut gpui::TestAppContext) {
        cx.executor().allow_parking();

        enum CorruptedDB {}

        impl Domain for CorruptedDB {
            const NAME: &str = "db_tests";

            const MIGRATIONS: &[&str] = &[sql!(CREATE TABLE test(value);)];
        }

        enum GoodDB {}

        impl Domain for GoodDB {
            const NAME: &str = "db_tests"; //Notice same name
            const MIGRATIONS: &[&str] = &[sql!(CREATE TABLE test2(value);)]; // But different migration
        }

        let tempdir = tempfile::Builder::new()
            .prefix("DbTests")
            .tempdir()
            .unwrap();
        {
            // Setup the bad database
            let (corrupt_db, _) =
                open_db::<CorruptedDB>(tempdir.path(), ReleaseChannel::Dev, false).await;
            assert!(corrupt_db.persistent());
        }

        // Try to connect to it a bunch of times at once
        let mut guards = vec![];
        for _ in 0..10 {
            let tmp_path = tempdir.path().to_path_buf();
            let guard = thread::spawn(move || {
                let (good_db, _) = gpui::block_on(open_db::<GoodDB>(
                    tmp_path.as_path(),
                    ReleaseChannel::Dev,
                    false,
                ));
                assert!(
                    good_db.select_row::<usize>("SELECT * FROM test2").unwrap()()
                        .unwrap()
                        .is_none()
                );
            });

            guards.push(guard);
        }

        for guard in guards.into_iter() {
            assert!(guard.join().is_ok());
        }
    }
}
