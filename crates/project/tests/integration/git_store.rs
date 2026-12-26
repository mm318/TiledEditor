mod git_traversal {
    use std::{path::Path, time::Duration};

    use collections::HashMap;
    use project::{
        Project,
        git_store::{RepositoryId, RepositorySnapshot},
    };

    use fs::FakeFs;
    use git::status::{
        FileStatus, GitSummary, StatusCode, TrackedSummary, UnmergedStatus, UnmergedStatusCode,
    };
    use gpui::TestAppContext;
    use project::GitTraversal;

    use serde_json::json;
    use settings::SettingsStore;
    use util::{
        path,
        rel_path::{RelPath, rel_path},
    };

    const CONFLICT: FileStatus = FileStatus::Unmerged(UnmergedStatus {
        first_head: UnmergedStatusCode::Updated,
        second_head: UnmergedStatusCode::Updated,
    });
    const ADDED: GitSummary = GitSummary {
        index: TrackedSummary::ADDED,
        count: 1,
        ..GitSummary::UNCHANGED
    };
    const MODIFIED: GitSummary = GitSummary {
        index: TrackedSummary::MODIFIED,
        count: 1,
        ..GitSummary::UNCHANGED
    };

    #[gpui::test]
    async fn test_git_traversal_with_one_repo(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                "x": {
                    ".git": {},
                    "x1.txt": "foo",
                    "x2.txt": "bar",
                    "y": {
                        ".git": {},
                        "y1.txt": "baz",
                        "y2.txt": "qux"
                    },
                    "z.txt": "sneaky..."
                },
                "z": {
                    ".git": {},
                    "z1.txt": "quux",
                    "z2.txt": "quuux"
                }
            }),
        )
        .await;

        fs.set_status_for_repo(
            Path::new(path!("/root/x/.git")),
            &[
                ("x2.txt", StatusCode::Modified.index()),
                ("z.txt", StatusCode::Added.index()),
            ],
        );
        fs.set_status_for_repo(Path::new(path!("/root/x/y/.git")), &[("y1.txt", CONFLICT)]);
        fs.set_status_for_repo(
            Path::new(path!("/root/z/.git")),
            &[("z2.txt", StatusCode::Added.index())],
        );

        let project = Project::test(fs, [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let (repo_snapshots, worktree_snapshot) = project.read_with(cx, |project, cx| {
            (
                project.git_store().read(cx).repo_snapshots(cx),
                project.worktrees(cx).next().unwrap().read(cx).snapshot(),
            )
        });

        let traversal = GitTraversal::new(
            &repo_snapshots,
            worktree_snapshot.traverse_from_path(
                true,
                false,
                true,
                RelPath::from_unix_str("x").unwrap(),
            ),
        );
        let entries = traversal
            .map(|entry| (entry.path.clone(), entry.git_summary))
            .collect::<Vec<_>>();
        pretty_assertions::assert_eq!(
            entries,
            [
                (rel_path("x/x1.txt").into(), GitSummary::UNCHANGED),
                (rel_path("x/x2.txt").into(), MODIFIED),
                (rel_path("x/y/y1.txt").into(), GitSummary::CONFLICT),
                (rel_path("x/y/y2.txt").into(), GitSummary::UNCHANGED),
                (rel_path("x/z.txt").into(), ADDED),
                (rel_path("z/z1.txt").into(), GitSummary::UNCHANGED),
                (rel_path("z/z2.txt").into(), ADDED),
            ]
        )
    }

    #[gpui::test]
    async fn test_git_traversal_with_nested_repos(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                "x": {
                    ".git": {},
                    "x1.txt": "foo",
                    "x2.txt": "bar",
                    "y": {
                        ".git": {},
                        "y1.txt": "baz",
                        "y2.txt": "qux"
                    },
                    "z.txt": "sneaky..."
                },
                "z": {
                    ".git": {},
                    "z1.txt": "quux",
                    "z2.txt": "quuux"
                }
            }),
        )
        .await;

        fs.set_status_for_repo(
            Path::new(path!("/root/x/.git")),
            &[
                ("x2.txt", StatusCode::Modified.index()),
                ("z.txt", StatusCode::Added.index()),
            ],
        );
        fs.set_status_for_repo(Path::new(path!("/root/x/y/.git")), &[("y1.txt", CONFLICT)]);

        fs.set_status_for_repo(
            Path::new(path!("/root/z/.git")),
            &[("z2.txt", StatusCode::Added.index())],
        );

        let project = Project::test(fs, [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let (repo_snapshots, worktree_snapshot) = project.read_with(cx, |project, cx| {
            (
                project.git_store().read(cx).repo_snapshots(cx),
                project.worktrees(cx).next().unwrap().read(cx).snapshot(),
            )
        });

        // Sanity check the propagation for x/y and z
        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("x/y", GitSummary::CONFLICT),
                ("x/y/y1.txt", GitSummary::CONFLICT),
                ("x/y/y2.txt", GitSummary::UNCHANGED),
            ],
        );
        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("z", ADDED),
                ("z/z1.txt", GitSummary::UNCHANGED),
                ("z/z2.txt", ADDED),
            ],
        );

        // Test one of the fundamental cases of propagation blocking, the transition from one git repository to another
        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("x", MODIFIED + ADDED),
                ("x/y", GitSummary::CONFLICT),
                ("x/y/y1.txt", GitSummary::CONFLICT),
            ],
        );

        // Sanity check everything around it
        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("x", MODIFIED + ADDED),
                ("x/x1.txt", GitSummary::UNCHANGED),
                ("x/x2.txt", MODIFIED),
                ("x/y", GitSummary::CONFLICT),
                ("x/y/y1.txt", GitSummary::CONFLICT),
                ("x/y/y2.txt", GitSummary::UNCHANGED),
                ("x/z.txt", ADDED),
            ],
        );

        // Test the other fundamental case, transitioning from git repository to non-git repository
        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("", GitSummary::UNCHANGED),
                ("x", MODIFIED + ADDED),
                ("x/x1.txt", GitSummary::UNCHANGED),
            ],
        );

        // And all together now
        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("", GitSummary::UNCHANGED),
                ("x", MODIFIED + ADDED),
                ("x/x1.txt", GitSummary::UNCHANGED),
                ("x/x2.txt", MODIFIED),
                ("x/y", GitSummary::CONFLICT),
                ("x/y/y1.txt", GitSummary::CONFLICT),
                ("x/y/y2.txt", GitSummary::UNCHANGED),
                ("x/z.txt", ADDED),
                ("z", ADDED),
                ("z/z1.txt", GitSummary::UNCHANGED),
                ("z/z2.txt", ADDED),
            ],
        );
    }

    #[gpui::test]
    async fn test_git_traversal_simple(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                ".git": {},
                "a": {
                    "b": {
                        "c1.txt": "",
                        "c2.txt": "",
                    },
                    "d": {
                        "e1.txt": "",
                        "e2.txt": "",
                        "e3.txt": "",
                    }
                },
                "f": {
                    "no-status.txt": ""
                },
                "g": {
                    "h1.txt": "",
                    "h2.txt": ""
                },
            }),
        )
        .await;

        fs.set_status_for_repo(
            Path::new(path!("/root/.git")),
            &[
                ("a/b/c1.txt", StatusCode::Added.index()),
                ("a/d/e2.txt", StatusCode::Modified.index()),
                ("g/h2.txt", CONFLICT),
            ],
        );

        let project = Project::test(fs, [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let (repo_snapshots, worktree_snapshot) = project.read_with(cx, |project, cx| {
            (
                project.git_store().read(cx).repo_snapshots(cx),
                project.worktrees(cx).next().unwrap().read(cx).snapshot(),
            )
        });

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("", GitSummary::CONFLICT + MODIFIED + ADDED),
                ("g", GitSummary::CONFLICT),
                ("g/h2.txt", GitSummary::CONFLICT),
            ],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("", GitSummary::CONFLICT + ADDED + MODIFIED),
                ("a", ADDED + MODIFIED),
                ("a/b", ADDED),
                ("a/b/c1.txt", ADDED),
                ("a/b/c2.txt", GitSummary::UNCHANGED),
                ("a/d", MODIFIED),
                ("a/d/e2.txt", MODIFIED),
                ("f", GitSummary::UNCHANGED),
                ("f/no-status.txt", GitSummary::UNCHANGED),
                ("g", GitSummary::CONFLICT),
                ("g/h2.txt", GitSummary::CONFLICT),
            ],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("a/b", ADDED),
                ("a/b/c1.txt", ADDED),
                ("a/b/c2.txt", GitSummary::UNCHANGED),
                ("a/d", MODIFIED),
                ("a/d/e1.txt", GitSummary::UNCHANGED),
                ("a/d/e2.txt", MODIFIED),
                ("f", GitSummary::UNCHANGED),
                ("f/no-status.txt", GitSummary::UNCHANGED),
                ("g", GitSummary::CONFLICT),
            ],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("a/b/c1.txt", ADDED),
                ("a/b/c2.txt", GitSummary::UNCHANGED),
                ("a/d/e1.txt", GitSummary::UNCHANGED),
                ("a/d/e2.txt", MODIFIED),
                ("f/no-status.txt", GitSummary::UNCHANGED),
            ],
        );
    }

    #[gpui::test]
    async fn test_git_traversal_with_repos_under_project(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                "x": {
                    ".git": {},
                    "x1.txt": "foo",
                    "x2.txt": "bar"
                },
                "y": {
                    ".git": {},
                    "y1.txt": "baz",
                    "y2.txt": "qux"
                },
                "z": {
                    ".git": {},
                    "z1.txt": "quux",
                    "z2.txt": "quuux"
                }
            }),
        )
        .await;

        fs.set_status_for_repo(
            Path::new(path!("/root/x/.git")),
            &[("x1.txt", StatusCode::Added.index())],
        );
        fs.set_status_for_repo(
            Path::new(path!("/root/y/.git")),
            &[
                ("y1.txt", CONFLICT),
                ("y2.txt", StatusCode::Modified.index()),
            ],
        );
        fs.set_status_for_repo(
            Path::new(path!("/root/z/.git")),
            &[("z2.txt", StatusCode::Modified.index())],
        );

        let project = Project::test(fs, [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let (repo_snapshots, worktree_snapshot) = project.read_with(cx, |project, cx| {
            (
                project.git_store().read(cx).repo_snapshots(cx),
                project.worktrees(cx).next().unwrap().read(cx).snapshot(),
            )
        });

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[("x", ADDED), ("x/x1.txt", ADDED)],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("y", GitSummary::CONFLICT + MODIFIED),
                ("y/y1.txt", GitSummary::CONFLICT),
                ("y/y2.txt", MODIFIED),
            ],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[("z", MODIFIED), ("z/z2.txt", MODIFIED)],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[("x", ADDED), ("x/x1.txt", ADDED)],
        );

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("x", ADDED),
                ("x/x1.txt", ADDED),
                ("x/x2.txt", GitSummary::UNCHANGED),
                ("y", GitSummary::CONFLICT + MODIFIED),
                ("y/y1.txt", GitSummary::CONFLICT),
                ("y/y2.txt", MODIFIED),
                ("z", MODIFIED),
                ("z/z1.txt", GitSummary::UNCHANGED),
                ("z/z2.txt", MODIFIED),
            ],
        );
    }

    fn init_test(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
        });
    }

    #[gpui::test]
    async fn test_bump_mtime_of_git_repo_workdir(cx: &mut TestAppContext) {
        init_test(cx);

        // Create a worktree with a git directory.
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                ".git": {},
                "a.txt": "",
                "b": {
                    "c.txt": "",
                },
            }),
        )
        .await;
        fs.set_head_and_index_for_repo(
            path!("/root/.git").as_ref(),
            &[("a.txt", "".into()), ("b/c.txt", "".into())],
        );
        cx.run_until_parked();

        let project = Project::test(fs.clone(), [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let (old_entry_ids, old_mtimes) = project.read_with(cx, |project, cx| {
            let tree = project.worktrees(cx).next().unwrap().read(cx);
            (
                tree.entries(true, 0).map(|e| e.id).collect::<Vec<_>>(),
                tree.entries(true, 0).map(|e| e.mtime).collect::<Vec<_>>(),
            )
        });

        // Regression test: after the directory is scanned, touch the git repo's
        // working directory, bumping its mtime. That directory keeps its project
        // entry id after the directories are re-scanned.
        fs.touch_path(path!("/root")).await;
        cx.executor().run_until_parked();

        let (new_entry_ids, new_mtimes) = project.read_with(cx, |project, cx| {
            let tree = project.worktrees(cx).next().unwrap().read(cx);
            (
                tree.entries(true, 0).map(|e| e.id).collect::<Vec<_>>(),
                tree.entries(true, 0).map(|e| e.mtime).collect::<Vec<_>>(),
            )
        });
        assert_eq!(new_entry_ids, old_entry_ids);
        assert_ne!(new_mtimes, old_mtimes);

        // Regression test: changes to the git repository should still be
        // detected.
        fs.set_head_for_repo(
            path!("/root/.git").as_ref(),
            &[("a.txt", "".into()), ("b/c.txt", "something-else".into())],
            "deadbeef",
        );
        cx.executor().run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(1));

        let (repo_snapshots, worktree_snapshot) = project.read_with(cx, |project, cx| {
            (
                project.git_store().read(cx).repo_snapshots(cx),
                project.worktrees(cx).next().unwrap().read(cx).snapshot(),
            )
        });

        check_git_statuses(
            &repo_snapshots,
            &worktree_snapshot,
            &[
                ("", MODIFIED),
                ("a.txt", GitSummary::UNCHANGED),
                ("b/c.txt", MODIFIED),
            ],
        );
    }

    #[track_caller]
    fn check_git_statuses(
        repo_snapshots: &HashMap<RepositoryId, RepositorySnapshot>,
        worktree_snapshot: &worktree::Snapshot,
        expected_statuses: &[(&str, GitSummary)],
    ) {
        let mut traversal = GitTraversal::new(
            repo_snapshots,
            worktree_snapshot.traverse_from_path(true, true, false, RelPath::empty()),
        );
        let found_statuses = expected_statuses
            .iter()
            .map(|&(path, _)| {
                let git_entry = traversal
                    .find(|git_entry| git_entry.path.as_ref() == rel_path(path))
                    .unwrap_or_else(|| panic!("Traversal has no entry for {path:?}"));
                (path, git_entry.git_summary)
            })
            .collect::<Vec<_>>();
        pretty_assertions::assert_eq!(found_statuses, expected_statuses);
    }
}

mod git_worktrees {
    use fs::{FakeFs, Fs};
    use gpui::TestAppContext;
    use project::worktrees_directory_for_repo;
    use serde_json::json;
    use settings::SettingsStore;
    use std::path::{Path, PathBuf};
    use util::{path, paths::PathStyle};

    fn init_test(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
        });
    }

    #[test]
    fn test_validate_worktree_directory() {
        let work_dir = Path::new("/code/my-project");

        // Valid: sibling
        assert!(worktrees_directory_for_repo(work_dir, "../worktrees", PathStyle::Unix).is_ok());

        // Valid: subdirectory
        assert!(
            worktrees_directory_for_repo(work_dir, ".git/codecraft-worktrees", PathStyle::Unix)
                .is_ok()
        );
        assert!(worktrees_directory_for_repo(work_dir, "my-worktrees", PathStyle::Unix).is_ok());

        // Invalid: just ".." would resolve back to the working directory itself
        let err = worktrees_directory_for_repo(work_dir, "..", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("must not be \"..\""));

        // Invalid: ".." with trailing separators
        let err = worktrees_directory_for_repo(work_dir, "..\\", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("must not be \"..\""));
        let err = worktrees_directory_for_repo(work_dir, "../", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("must not be \"..\""));

        // Invalid: empty string would resolve to the working directory itself
        let err = worktrees_directory_for_repo(work_dir, "", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("must not be empty"));

        // Invalid: absolute path
        let err =
            worktrees_directory_for_repo(work_dir, "/tmp/worktrees", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("relative path"));

        // Invalid: "/" is absolute on Unix
        let err = worktrees_directory_for_repo(work_dir, "/", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("relative path"));

        // Invalid: "///" is absolute
        let err = worktrees_directory_for_repo(work_dir, "///", PathStyle::Unix).unwrap_err();
        assert!(err.to_string().contains("relative path"));

        // Invalid: escapes too far up
        let err = worktrees_directory_for_repo(work_dir, "../../other-project/wt", PathStyle::Unix)
            .unwrap_err();
        assert!(err.to_string().contains("outside"));
    }

    #[test]
    fn test_worktree_directory_uses_remote_path_style() {
        // Unix remote
        let anchor = Path::new("/home/user/dev/lsp-tests");

        assert_eq!(
            worktrees_directory_for_repo(anchor, "../worktrees", PathStyle::Unix).unwrap(),
            PathBuf::from("/home/user/dev/worktrees/lsp-tests")
        );

        // Windows remote: the anchor intentionally mixes `/` and `\` separators.
        let anchor = Path::new(r"C:\Users/user/dev\lsp-tests");

        assert_eq!(
            worktrees_directory_for_repo(anchor, "../worktrees", PathStyle::Windows).unwrap(),
            PathBuf::from(r"C:\Users\user\dev\worktrees\lsp-tests")
        );

        assert_eq!(
            worktrees_directory_for_repo(anchor, ".git\\codecraft-worktrees", PathStyle::Windows)
                .unwrap(),
            PathBuf::from(r"C:\Users\user\dev\lsp-tests\.git\codecraft-worktrees")
        );
    }

    #[gpui::test]
    async fn test_new_worktree_paths_use_bare_repository_identity(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/codecraft"),
            json!({
                ".bare": {
                    "worktrees": {
                        "main": {
                            "commondir": "../..",
                        },
                    },
                },
                "main": {
                    ".git": "gitdir: /codecraft/.bare/worktrees/main",
                    "file.txt": "content",
                },
            }),
        )
        .await;

        let project = Project::test(fs, [path!("/codecraft/main").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let repository = project.read_with(cx, |project, cx| {
            project.repositories(cx).values().next().unwrap().clone()
        });
        let default_path = repository.read_with(cx, |repository, _| {
            repository
                .path_for_new_linked_worktree("plum-warbler", "../worktrees")
                .unwrap()
        });
        let repository_relative_path = repository.read_with(cx, |repository, _| {
            repository
                .path_for_new_linked_worktree("plum-warbler", "worktrees")
                .unwrap()
        });

        assert_eq!(
            default_path,
            PathBuf::from(path!("/worktrees/codecraft/plum-warbler/codecraft"))
        );
        assert_eq!(
            repository_relative_path,
            PathBuf::from(path!("/codecraft/worktrees/plum-warbler/codecraft"))
        );
    }

    #[gpui::test]
    async fn test_git_worktrees_list_and_create(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                ".git": {},
                "file.txt": "content",
            }),
        )
        .await;

        let project = Project::test(fs.clone(), [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let repository = project.read_with(cx, |project, cx| {
            project.repositories(cx).values().next().unwrap().clone()
        });

        let worktrees = cx
            .update(|cx| repository.update(cx, |repository, _| repository.worktrees()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(worktrees.len(), 1);
        assert_eq!(worktrees[0].path, PathBuf::from(path!("/root")));

        let worktrees_directory = PathBuf::from(path!("/root"));
        let worktree_1_directory = worktrees_directory.join("feature-branch");
        cx.update(|cx| {
            repository.update(cx, |repository, _| {
                repository.create_worktree(
                    git::repository::CreateWorktreeTarget::NewBranch {
                        branch_name: "feature-branch".to_string(),
                        base_sha: Some("abc123".to_string()),
                    },
                    worktree_1_directory.clone(),
                )
            })
        })
        .await
        .unwrap()
        .unwrap();

        cx.executor().run_until_parked();

        let worktrees = cx
            .update(|cx| repository.update(cx, |repository, _| repository.worktrees()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(worktrees.len(), 2);
        assert_eq!(worktrees[0].path, PathBuf::from(path!("/root")));
        assert_eq!(worktrees[1].path, worktree_1_directory);
        assert_eq!(
            worktrees[1].ref_name,
            Some("refs/heads/feature-branch".into())
        );
        assert_eq!(worktrees[1].sha.as_ref(), "abc123");

        let worktree_2_directory = worktrees_directory.join("bugfix-branch");
        cx.update(|cx| {
            repository.update(cx, |repository, _| {
                repository.create_worktree(
                    git::repository::CreateWorktreeTarget::NewBranch {
                        branch_name: "bugfix-branch".to_string(),
                        base_sha: None,
                    },
                    worktree_2_directory.clone(),
                )
            })
        })
        .await
        .unwrap()
        .unwrap();

        cx.executor().run_until_parked();

        // List worktrees — should now have main + two created
        let worktrees = cx
            .update(|cx| repository.update(cx, |repository, _| repository.worktrees()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(worktrees.len(), 3);

        let worktree_1 = worktrees
            .iter()
            .find(|worktree| worktree.ref_name == Some("refs/heads/feature-branch".into()))
            .expect("should find feature-branch worktree");
        assert_eq!(worktree_1.path, worktree_1_directory);

        let worktree_2 = worktrees
            .iter()
            .find(|worktree| worktree.ref_name == Some("refs/heads/bugfix-branch".into()))
            .expect("should find bugfix-branch worktree");
        assert_eq!(worktree_2.path, worktree_2_directory);
        assert_eq!(worktree_2.sha.as_ref(), "fake-sha");
    }

    #[gpui::test]
    async fn test_remove_worktree_removes_managed_parent_directories(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                ".git": {},
                "file.txt": "content",
            }),
        )
        .await;

        let project = Project::test(fs.clone(), [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let repository = project.read_with(cx, |project, cx| {
            project.repositories(cx).values().next().unwrap().clone()
        });

        let worktree_path = PathBuf::from(path!("/worktrees/root/feature/nested/root"));
        let worktree_parent = PathBuf::from(path!("/worktrees/root/feature/nested"));
        let worktree_intermediate_parent = PathBuf::from(path!("/worktrees/root/feature"));
        let worktree_base = PathBuf::from(path!("/worktrees/root"));

        cx.update(|cx| {
            repository.update(cx, |repository, _| {
                repository.create_worktree(
                    git::repository::CreateWorktreeTarget::NewBranch {
                        branch_name: "feature/nested".to_string(),
                        base_sha: Some("abc123".to_string()),
                    },
                    worktree_path.clone(),
                )
            })
        })
        .await
        .unwrap()
        .unwrap();

        assert!(Fs::is_dir(fs.as_ref(), &worktree_path).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_parent).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_intermediate_parent).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_base).await);

        cx.update(|cx| {
            repository.update(cx, |repository, _| {
                repository.remove_worktree(worktree_path.clone(), false)
            })
        })
        .await
        .unwrap()
        .unwrap();

        cx.executor().run_until_parked();

        assert!(!Fs::is_dir(fs.as_ref(), &worktree_path).await);
        assert!(!Fs::is_dir(fs.as_ref(), &worktree_parent).await);
        assert!(!Fs::is_dir(fs.as_ref(), &worktree_intermediate_parent).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_base).await);
    }

    #[gpui::test]
    async fn test_remove_worktree_uses_bare_repository_identity_for_managed_parent_directories(
        cx: &mut TestAppContext,
    ) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/codecraft"),
            json!({
                ".bare": {
                    "worktrees": {
                        "main": {
                            "commondir": "../..",
                        },
                    },
                },
                "main": {
                    ".git": "gitdir: /codecraft/.bare/worktrees/main",
                    "file.txt": "content",
                },
            }),
        )
        .await;

        let project = Project::test(fs.clone(), [path!("/codecraft/main").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let repository = project.read_with(cx, |project, cx| {
            project.repositories(cx).values().next().unwrap().clone()
        });
        let worktree_path = repository.read_with(cx, |repository, _| {
            repository
                .path_for_new_linked_worktree("feature/nested", "../worktrees")
                .unwrap()
        });
        let worktree_parent = PathBuf::from(path!("/worktrees/codecraft/feature/nested"));
        let worktree_intermediate_parent = PathBuf::from(path!("/worktrees/codecraft/feature"));
        let worktree_base = PathBuf::from(path!("/worktrees/codecraft"));

        assert_eq!(
            worktree_path,
            PathBuf::from(path!("/worktrees/codecraft/feature/nested/codecraft"))
        );

        cx.update(|cx| {
            repository.update(cx, |repository, _| {
                repository.create_worktree(
                    git::repository::CreateWorktreeTarget::NewBranch {
                        branch_name: "feature/nested".to_string(),
                        base_sha: Some("abc123".to_string()),
                    },
                    worktree_path.clone(),
                )
            })
        })
        .await
        .unwrap()
        .unwrap();

        assert!(Fs::is_dir(fs.as_ref(), &worktree_path).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_parent).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_intermediate_parent).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_base).await);

        cx.update(|cx| {
            repository.update(cx, |repository, _| {
                repository.remove_worktree(worktree_path.clone(), false)
            })
        })
        .await
        .unwrap()
        .unwrap();

        cx.executor().run_until_parked();

        assert!(!Fs::is_dir(fs.as_ref(), &worktree_path).await);
        assert!(!Fs::is_dir(fs.as_ref(), &worktree_parent).await);
        assert!(!Fs::is_dir(fs.as_ref(), &worktree_intermediate_parent).await);
        assert!(Fs::is_dir(fs.as_ref(), &worktree_base).await);
    }

    use crate::Project;
}

mod trust_tests {
    use collections::HashSet;
    use fs::FakeFs;
    use gpui::TestAppContext;
    use project::trusted_worktrees::*;

    use serde_json::json;
    use settings::SettingsStore;
    use util::path;

    use crate::Project;

    fn init_test(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
        });
    }

    #[gpui::test]
    async fn test_repository_defaults_to_untrusted_without_trust_system(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "a.txt": "hello",
            }),
        )
        .await;

        // Create project without trust system — repos should default to untrusted.
        let project = Project::test(fs, [path!("/project").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let repository = project.read_with(cx, |project, cx| {
            project.repositories(cx).values().next().unwrap().clone()
        });

        repository.read_with(cx, |repo, _| {
            assert!(
                !repo.is_trusted(),
                "repository should default to untrusted when no trust system is initialized"
            );
        });
    }

    #[gpui::test]
    async fn test_multiple_repos_trust_with_single_worktree(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "a.txt": "hello",
                "sub": {
                    ".git": {},
                    "b.txt": "world",
                },
            }),
        )
        .await;

        cx.update(|cx| {
            init(DbTrustedPaths::default(), cx);
        });

        let project =
            Project::test_with_worktree_trust(fs.clone(), [path!("/project").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let worktree_store = project.read_with(cx, |project, _| project.worktree_store());
        let worktree_id = worktree_store.read_with(cx, |store, cx| {
            store.worktrees().next().unwrap().read(cx).id()
        });

        let repos = project.read_with(cx, |project, cx| {
            project
                .repositories(cx)
                .values()
                .cloned()
                .collect::<Vec<_>>()
        });
        assert_eq!(repos.len(), 2, "should have two repositories");
        for repo in &repos {
            repo.read_with(cx, |repo, _| {
                assert!(
                    !repo.is_trusted(),
                    "all repos should be untrusted initially"
                );
            });
        }

        let trusted_worktrees = cx
            .update(|cx| TrustedWorktrees::try_get_global(cx).expect("trust global should be set"));
        trusted_worktrees.update(cx, |store, cx| {
            store.trust(
                &worktree_store,
                HashSet::from_iter([PathTrust::Worktree(worktree_id)]),
                cx,
            );
        });
        cx.executor().run_until_parked();

        for repo in &repos {
            repo.read_with(cx, |repo, _| {
                assert!(
                    repo.is_trusted(),
                    "all repos should be trusted after worktree is trusted"
                );
            });
        }
    }

    #[gpui::test]
    async fn test_repository_trust_restrict_trust_cycle(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "a.txt": "hello",
            }),
        )
        .await;

        cx.update(|cx| {
            project::trusted_worktrees::init(DbTrustedPaths::default(), cx);
        });

        let project =
            Project::test_with_worktree_trust(fs.clone(), [path!("/project").as_ref()], cx).await;
        cx.executor().run_until_parked();

        let worktree_store = project.read_with(cx, |project, _| project.worktree_store());
        let worktree_id = worktree_store.read_with(cx, |store, cx| {
            store.worktrees().next().unwrap().read(cx).id()
        });

        let repository = project.read_with(cx, |project, cx| {
            project.repositories(cx).values().next().unwrap().clone()
        });

        repository.read_with(cx, |repo, _| {
            assert!(!repo.is_trusted(), "repository should start untrusted");
        });

        let trusted_worktrees = cx
            .update(|cx| TrustedWorktrees::try_get_global(cx).expect("trust global should be set"));

        trusted_worktrees.update(cx, |store, cx| {
            store.trust(
                &worktree_store,
                HashSet::from_iter([PathTrust::Worktree(worktree_id)]),
                cx,
            );
        });
        cx.executor().run_until_parked();

        repository.read_with(cx, |repo, _| {
            assert!(
                repo.is_trusted(),
                "repository should be trusted after worktree is trusted"
            );
        });

        trusted_worktrees.update(cx, |store, cx| {
            store.restrict(
                worktree_store.downgrade(),
                HashSet::from_iter([PathTrust::Worktree(worktree_id)]),
                cx,
            );
        });
        cx.executor().run_until_parked();

        repository.read_with(cx, |repo, _| {
            assert!(
                !repo.is_trusted(),
                "repository should be untrusted after worktree is restricted"
            );
        });

        trusted_worktrees.update(cx, |store, cx| {
            store.trust(
                &worktree_store,
                HashSet::from_iter([PathTrust::Worktree(worktree_id)]),
                cx,
            );
        });
        cx.executor().run_until_parked();

        repository.read_with(cx, |repo, _| {
            assert!(
                repo.is_trusted(),
                "repository should be trusted again after second trust"
            );
        });
    }
}

mod resolve_worktree_tests {
    use fs::FakeFs;
    use gpui::TestAppContext;
    use path::PathStyle;
    use project::{
        git_store::resolve_git_worktree_to_main_repo, linked_worktree_short_name,
        repo_identity_path,
    };
    use serde_json::json;
    use std::path::{Path, PathBuf};

    #[gpui::test]
    async fn test_resolve_git_worktree_to_main_repo(cx: &mut TestAppContext) {
        let fs = FakeFs::new(cx.executor());
        // Set up a main repo with a worktree entry
        fs.insert_tree(
            "/main-repo",
            json!({
                ".git": {
                    "worktrees": {
                        "feature": {
                            "commondir": "../../",
                            "HEAD": "ref: refs/heads/feature"
                        }
                    }
                },
                "src": { "main.rs": "" }
            }),
        )
        .await;
        // Set up a worktree checkout pointing back to the main repo
        fs.insert_tree(
            "/worktree-checkout",
            json!({
                ".git": "gitdir: /main-repo/.git/worktrees/feature",
                "src": { "main.rs": "" }
            }),
        )
        .await;

        let result =
            resolve_git_worktree_to_main_repo(fs.as_ref(), Path::new("/worktree-checkout")).await;
        assert_eq!(result, Some(PathBuf::from("/main-repo")));
    }

    #[gpui::test]
    async fn test_resolve_git_worktree_normal_repo_returns_none(cx: &mut TestAppContext) {
        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            "/repo",
            json!({
                ".git": {},
                "src": { "main.rs": "" }
            }),
        )
        .await;

        let result = resolve_git_worktree_to_main_repo(fs.as_ref(), Path::new("/repo")).await;
        assert_eq!(result, None);
    }

    #[gpui::test]
    async fn test_resolve_git_worktree_bare_repo_identity_path(cx: &mut TestAppContext) {
        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            "/monty/.bare",
            json!({
                "worktrees": {
                    "feature-a": {
                        "commondir": "../../",
                        "HEAD": "ref: refs/heads/feature-a"
                    }
                }
            }),
        )
        .await;
        fs.insert_tree(
            "/monty/feature-a",
            json!({
                ".git": "gitdir: /monty/.bare/worktrees/feature-a",
                "src": { "main.rs": "" }
            }),
        )
        .await;

        let result =
            resolve_git_worktree_to_main_repo(fs.as_ref(), Path::new("/monty/feature-a")).await;
        assert_eq!(result, Some(PathBuf::from("/monty")));
    }

    #[gpui::test]
    async fn test_resolve_git_worktree_no_git_returns_none(cx: &mut TestAppContext) {
        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            "/plain",
            json!({
                "src": { "main.rs": "" }
            }),
        )
        .await;

        let result = resolve_git_worktree_to_main_repo(fs.as_ref(), Path::new("/plain")).await;
        assert_eq!(result, None);
    }

    #[gpui::test]
    async fn test_resolve_git_worktree_nonexistent_returns_none(cx: &mut TestAppContext) {
        let fs = FakeFs::new(cx.executor());

        let result =
            resolve_git_worktree_to_main_repo(fs.as_ref(), Path::new("/does-not-exist")).await;
        assert_eq!(result, None);
    }

    #[test]
    fn test_repo_identity_path() {
        let examples = [
            // Normal checkout: `.git` starts with `.`, so parent is the worktree
            ("/home/bob/codecraft/.git", "/home/bob/codecraft"),
            // Bare clone named `.bare`: starts with `.`, so parent is the project dir
            ("/repos/project/.bare", "/repos/project"),
            // Bare clone with `.git` extension: does not start with `.`, kept as-is
            ("/repos/codecraft.git", "/repos/codecraft.git"),
            // Bare clone with arbitrary plain name: kept as-is
            ("/repos/project", "/repos/project"),
        ];
        for (common_dir, expected) in examples {
            assert_eq!(
                repo_identity_path(Path::new(common_dir), PathStyle::local()),
                Path::new(expected),
                "identity path for common_dir {common_dir:?} should be {expected:?}"
            );
        }
    }

    #[test]
    fn test_windows_remote_identity_path() {
        let examples = [
            (r"C:\Users\codecraft\.git", r"C:\Users\codecraft"),
            (r"C:\Users\project\.bare", r"C:\Users\project"),
            (r"C:\Users\codecraft.git", r"C:\Users\codecraft.git"),
            (r"C:\Users\codecraft", r"C:\Users\codecraft"),
        ];
        for (common_dir, expected) in examples {
            assert_eq!(
                repo_identity_path(Path::new(common_dir), PathStyle::Windows),
                Path::new(expected),
                "identity path for common_dir {common_dir:?} should be {expected:?}"
            );
        }
    }

    #[test]
    fn test_linked_worktree_short_name() {
        let examples = [
            (
                "/home/bob/codecraft",
                "/home/bob/worktrees/olivetti/codecraft",
                PathStyle::Unix,
                Some("olivetti".into()),
            ),
            (
                "/home/bob/codecraft",
                "/home/bob/codecraft2",
                PathStyle::Unix,
                Some("codecraft2".into()),
            ),
            (
                "/home/bob/codecraft",
                "/home/bob/worktrees/codecraft/selectric",
                PathStyle::Unix,
                Some("selectric".into()),
            ),
            (
                "/home/bob/codecraft",
                "/home/bob/codecraft",
                PathStyle::Unix,
                None,
            ),
            (
                r"C:\Users\bob\dev\codecraft",
                r"C:\Users\bob\dev\worktrees\codecraft\olivetti\codecraft",
                PathStyle::Windows,
                Some("olivetti".into()),
            ),
            (
                r"C:\Users\bob\dev\codecraft",
                r"C:\Users\bob\dev\codecraft2",
                PathStyle::Windows,
                Some("codecraft2".into()),
            ),
        ];
        for (main_worktree_path, linked_worktree_path, path_style, expected) in examples {
            let short_name = linked_worktree_short_name(
                Path::new(main_worktree_path),
                Path::new(linked_worktree_path),
                path_style,
            );
            assert_eq!(
                short_name, expected,
                "short name for {linked_worktree_path:?}, linked worktree of {main_worktree_path:?}, should be {expected:?}"
            );
        }
    }

    #[test]
    fn test_delta_checkout_short_name() {
        let examples = [
            (
                "/home/bob/codecraft/.delta/clones/olivetti/codecraft.git",
                false,
                "/home/bob/codecraft/.delta/worktrees/olivetti/codecraft",
                "olivetti",
            ),
            (
                "/data/repositories/1/clones/olivetti/codecraft.git",
                false,
                "/data/repositories/1/worktrees/olivetti/codecraft",
                "olivetti",
            ),
            (
                "/storage/clones/olivetti/My_Project.git",
                false,
                "/storage/worktrees/olivetti/My_Project",
                "olivetti",
            ),
            (
                "/home/runner/.delta/clones/codecraft.git",
                false,
                "/home/runner/codecraft",
                "clones/codecraft",
            ),
            (
                "/home/runner/.delta/clones/codecraft-2.git",
                false,
                "/home/runner/codecraft-2",
                "clones/codecraft-2",
            ),
            (
                "/mounts/olivetti/codecraft.git",
                false,
                "/mounts/olivetti/codecraft",
                "olivetti",
            ),
            (
                "/storage/clones/olivetti/codecraft.git",
                false,
                "/storage/worktrees/olivetti/codecraft/crates/gpui",
                "olivetti",
            ),
            (
                "/home/bob/codecraft/.delta/clones/olivetti/codecraft.git",
                false,
                "/home/bob/codecraft/.delta/worktrees/review-olivetti/codecraft",
                "olivetti/codecraft",
            ),
            (
                "/home/bob/codecraft/.delta/clones/lettera/codecraft.git",
                false,
                "/home/bob/codecraft/.delta/worktrees/review-lettera/codecraft",
                "lettera/codecraft",
            ),
            (
                "/home/bob/codecraft/.delta/clones/olivetti/codecraft.git",
                true,
                "/tmp/review/codecraft",
                "olivetti/codecraft/review/codecraft",
            ),
            (
                "/home/bob/codecraft/.delta/clones/olivetti/codecraft.git",
                true,
                "/tmp/other/codecraft",
                "olivetti/codecraft/other/codecraft",
            ),
            (
                "/home/bob/codecraft/.delta/clones/olivetti/codecraft.git",
                true,
                "/tmp/feature",
                "olivetti/codecraft/feature",
            ),
            (
                "/home/bob/codecraft/.delta/clones/lettera/codecraft.git",
                true,
                "/tmp/review/codecraft",
                "lettera/codecraft/review/codecraft",
            ),
            (
                "/home/bob/codecraft/.delta/clones/olivetti/codecraft.git",
                true,
                "/checkouts/olivetti/codecraft.git",
                "olivetti/codecraft/olivetti/codecraft.git",
            ),
            (
                "/storage/clones/olivetti/repo.git",
                false,
                "/storage/worktrees/olivetti/repo",
                "olivetti",
            ),
            (
                "/storage/clones/olivetti/repo-2.git",
                false,
                "/storage/worktrees/olivetti/repo-2",
                "olivetti/repo-2",
            ),
        ];
        let short_names = examples.map(|(clone_path, is_linked_worktree, folder_path, _)| {
            project::delta_checkout_short_name(
                &project::DeltaClone {
                    path: PathBuf::from(clone_path),
                    is_linked_worktree,
                    checkout_path: Some(PathBuf::from(folder_path)),
                },
                Path::new(folder_path),
                PathStyle::Unix,
            )
        });

        assert_eq!(
            short_names,
            examples.map(|(_, _, _, short_name)| Some(short_name.into()))
        );
    }
}

mod repository_activation_tests {
    use std::{
        cell::RefCell,
        path::{Path, PathBuf},
        rc::Rc,
        sync::Arc,
    };

    use fs::{FakeFs, Fs, RemoveOptions};
    use gpui::{BorrowAppContext, Entity, TestAppContext};
    use project::git_store::GitStoreEvent;
    use serde_json::json;
    use settings::{LocalSettingsKind, LocalSettingsPath, SettingsStore};
    use util::{
        path,
        rel_path::{RelPath, rel_path},
    };

    use crate::{Project, ProjectPath};

    #[gpui::test]
    async fn test_deep_repositories_park_in_unmanaged_root(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "repo1": {
                    ".git": {},
                    "a.txt": ""
                },
                "nested": {
                    "deep": {
                        "repo2": {
                            ".git": {},
                            "src": {
                                "b.txt": ""
                            }
                        }
                    }
                }
            }),
        )
        .await;

        assert_repositories(
            &project,
            cx,
            &[path!("/root/repo1")],
            &[path!("/root/nested/deep/repo2")],
        );
        project.read_with(cx, |project, cx| {
            let worktree = project.worktrees(cx).next().unwrap().read(cx);
            assert_eq!(
                worktree
                    .entry_for_path(rel_path("nested/deep/repo2/src/b.txt"))
                    .map(|entry| entry.path.as_ref()),
                Some(rel_path("nested/deep/repo2/src/b.txt"))
            );
        });
    }

    #[gpui::test]
    async fn test_managed_root_never_parks(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                ".git": {},
                "vendor": {
                    "x": {
                        ".git": {},
                        "a.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(
            &project,
            cx,
            &[path!("/root"), path!("/root/vendor/x")],
            &[],
        );
    }

    #[gpui::test]
    async fn test_parked_repository_activates_on_buffer_open(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "nested": {
                    "outer": {
                        ".git": {},
                        "inner": {
                            ".git": {},
                            "a.txt": ""
                        },
                        "b.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(
            &project,
            cx,
            &[],
            &[
                path!("/root/nested/outer"),
                path!("/root/nested/outer/inner"),
            ],
        );

        let _buffer = project
            .update(cx, |project, cx| {
                project.open_local_buffer(path!("/root/nested/outer/inner/a.txt"), cx)
            })
            .await
            .unwrap();
        cx.executor().run_until_parked();

        assert_repositories(
            &project,
            cx,
            &[
                path!("/root/nested/outer"),
                path!("/root/nested/outer/inner"),
            ],
            &[],
        );
    }

    #[gpui::test]
    async fn test_parked_repository_activates_on_save_as(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "a": {
                    "repo": {
                        ".git": {},
                        "x.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[], &[path!("/root/a/repo")]);

        let buffer = project
            .update(cx, |project, cx| project.create_buffer(None, false, cx))
            .await
            .unwrap();
        let worktree_id = project.read_with(cx, |project, cx| {
            project.worktrees(cx).next().unwrap().read(cx).id()
        });
        project
            .update(cx, |project, cx| {
                project.save_buffer_as(
                    buffer,
                    ProjectPath {
                        worktree_id,
                        path: rel_path("a/repo/new.txt").into(),
                    },
                    cx,
                )
            })
            .await
            .unwrap();
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/a/repo")], &[]);
    }

    #[gpui::test]
    async fn test_buffer_open_beyond_scan_horizon_activates_repository(cx: &mut TestAppContext) {
        init_test(cx);
        set_file_scan_depth(cx, 2);
        let (_fs, project) = build_project(
            cx,
            json!({
                "a": {
                    "b": {
                        "repo": {
                            ".git": {},
                            "src": {
                                "deep": {
                                    "f.txt": ""
                                },
                                "g.txt": ""
                            },
                            "docs": {
                                "h.txt": ""
                            }
                        }
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[], &[]);
        project.read_with(cx, |project, cx| {
            let worktree = project.worktrees(cx).next().unwrap().read(cx);
            assert_eq!(worktree.entry_for_path(rel_path("a/b/repo")), None);
        });

        let _buffer = project
            .update(cx, |project, cx| {
                project.open_local_buffer(path!("/root/a/b/repo/src/deep/f.txt"), cx)
            })
            .await
            .unwrap();
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/a/b/repo")], &[]);
        project.read_with(cx, |project, cx| {
            let worktree = project.worktrees(cx).next().unwrap().read(cx);
            for path in [
                "a/b/repo/src/deep/f.txt",
                "a/b/repo/src/g.txt",
                "a/b/repo/docs/h.txt",
            ] {
                assert_eq!(
                    worktree
                        .entry_for_path(rel_path(path))
                        .map(|entry| entry.path.as_ref()),
                    Some(rel_path(path))
                );
            }
        });
    }

    #[gpui::test]
    async fn test_project_settings_disable_parking(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "a": {
                    "repo": {
                        ".git": {},
                        "x.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[], &[path!("/root/a/repo")]);

        let worktree_id = project.read_with(cx, |project, cx| {
            project.worktrees(cx).next().unwrap().read(cx).id()
        });
        cx.update(|cx| {
            cx.update_global::<SettingsStore, _>(|store, cx| {
                store
                    .set_local_settings(
                        worktree_id,
                        LocalSettingsPath::InWorktree(Arc::from(RelPath::empty())),
                        LocalSettingsKind::Settings,
                        Some(r#"{ "file_scan_depth": 0 }"#),
                        cx,
                    )
                    .unwrap();
            });
        });
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/a/repo")], &[]);
    }

    #[gpui::test]
    async fn test_open_buffer_prevents_parking_late_discovered_repository(cx: &mut TestAppContext) {
        init_test(cx);
        let (fs, project) = build_project(
            cx,
            json!({
                "nested": {
                    "repo": {
                        "a.txt": ""
                    }
                }
            }),
        )
        .await;

        let _buffer = project
            .update(cx, |project, cx| {
                project.open_local_buffer(path!("/root/nested/repo/a.txt"), cx)
            })
            .await
            .unwrap();
        cx.executor().run_until_parked();

        fs.create_dir(Path::new(path!("/root/nested/repo/.git")))
            .await
            .unwrap();
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/nested/repo")], &[]);
    }

    #[gpui::test]
    async fn test_parked_repository_dropped_when_dot_git_removed(cx: &mut TestAppContext) {
        init_test(cx);
        let (fs, project) = build_project(
            cx,
            json!({
                "nested": {
                    "repo": {
                        ".git": {},
                        "a.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[], &[path!("/root/nested/repo")]);

        fs.remove_dir(
            Path::new(path!("/root/nested/repo/.git")),
            RemoveOptions {
                recursive: true,
                ignore_if_not_exists: false,
            },
        )
        .await
        .unwrap();
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[], &[]);
    }

    #[gpui::test]
    async fn test_repository_shared_between_two_worktrees(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "nested": {
                    "repo": {
                        ".git": {},
                        "a.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[], &[path!("/root/nested/repo")]);

        let worktree = project
            .update(cx, |project, cx| {
                project.worktree_store().update(cx, |worktree_store, cx| {
                    worktree_store.create_worktree(path!("/root/nested/repo"), true, cx)
                })
            })
            .await
            .unwrap();
        worktree
            .read_with(cx, |worktree, _| {
                worktree.as_local().unwrap().scan_complete()
            })
            .await;
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/nested/repo")], &[]);

        project.update(cx, |project, cx| {
            project.git_store().update(cx, |git_store, cx| {
                git_store.activate_all_parked_repositories(cx);
            });
        });
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/nested/repo")], &[]);

        let second_worktree_id = worktree.read_with(cx, |worktree, _| worktree.id());
        project.update(cx, |project, cx| {
            project.worktree_store().update(cx, |worktree_store, cx| {
                worktree_store.remove_worktree(second_worktree_id, cx);
            })
        });
        drop(worktree);
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/nested/repo")], &[]);
    }

    #[gpui::test]
    async fn test_removing_worktree_emits_repository_removed(cx: &mut TestAppContext) {
        init_test(cx);
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(
            path!("/root"),
            json!({
                "first": { ".git": {}, "a.txt": "" },
                "second": { ".git": {}, "b.txt": "" },
            }),
        )
        .await;
        let project = Project::test(
            fs.clone(),
            [
                path!("/root/first").as_ref(),
                path!("/root/second").as_ref(),
            ],
            cx,
        )
        .await;
        cx.executor().run_until_parked();
        assert_repositories(
            &project,
            cx,
            &[path!("/root/first"), path!("/root/second")],
            &[],
        );

        let (second_worktree_id, second_repository_id) = project.read_with(cx, |project, cx| {
            let worktree_id = project
                .worktrees(cx)
                .find(|worktree| {
                    worktree.read(cx).abs_path().as_ref() == Path::new(path!("/root/second"))
                })
                .map(|worktree| worktree.read(cx).id())
                .expect("second worktree should exist");
            let repository_id = project
                .repositories(cx)
                .values()
                .find(|repository| {
                    repository.read(cx).work_directory_abs_path.as_ref()
                        == Path::new(path!("/root/second"))
                })
                .map(|repository| repository.read(cx).id)
                .expect("second repository should exist");
            (worktree_id, repository_id)
        });

        let removed_repository_ids = Rc::new(RefCell::new(Vec::new()));
        let git_store = project.read_with(cx, |project, _| project.git_store().clone());
        let _subscription = cx.update({
            let removed_repository_ids = removed_repository_ids.clone();
            |cx| {
                cx.subscribe(&git_store, move |_, event, _| {
                    if let GitStoreEvent::RepositoryRemoved(id) = event {
                        removed_repository_ids.borrow_mut().push(*id);
                    }
                })
            }
        });

        project.update(cx, |project, cx| {
            project.remove_worktree(second_worktree_id, cx);
        });
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/first")], &[]);
        assert_eq!(*removed_repository_ids.borrow(), vec![second_repository_id]);
    }

    #[gpui::test]
    async fn test_nested_repository_inside_active_repository_not_parked(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "x": {
                    ".git": {},
                    "vendor": {
                        "sub": {
                            ".git": {},
                            "f.txt": ""
                        }
                    }
                }
            }),
        )
        .await;

        assert_repositories(
            &project,
            cx,
            &[path!("/root/x"), path!("/root/x/vendor/sub")],
            &[],
        );
    }

    #[gpui::test]
    async fn test_active_repository_survives_file_scan_depth_tightening(cx: &mut TestAppContext) {
        init_test(cx);
        set_file_scan_depth(cx, 0);
        let (_fs, project) = build_project(
            cx,
            json!({
                "a": {
                    "repo": {
                        ".git": {},
                        "x.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[path!("/root/a/repo")], &[]);

        set_file_scan_depth(cx, 1);
        cx.executor().run_until_parked();

        assert_repositories(&project, cx, &[path!("/root/a/repo")], &[]);
        project.read_with(cx, |project, cx| {
            let worktree = project.worktrees(cx).next().unwrap().read(cx);
            assert_eq!(worktree.entry_for_path(rel_path("a/repo/x.txt")), None);
        });
    }

    #[gpui::test]
    async fn test_open_buffer_survives_file_scan_depth_tightening(cx: &mut TestAppContext) {
        init_test(cx);
        let (_fs, project) = build_project(
            cx,
            json!({
                "junk": {
                    "a": {
                        "b": {
                            "deep.txt": "content",
                            "sibling.txt": ""
                        }
                    }
                }
            }),
        )
        .await;

        let buffer = project
            .update(cx, |project, cx| {
                project.open_local_buffer(path!("/root/junk/a/b/deep.txt"), cx)
            })
            .await
            .unwrap();
        cx.executor().run_until_parked();

        let disk_state_before =
            buffer.read_with(cx, |buffer, _| buffer.file().unwrap().disk_state());

        set_file_scan_depth(cx, 1);
        cx.executor().run_until_parked();

        buffer.read_with(cx, |buffer, _| {
            assert_eq!(buffer.file().unwrap().disk_state(), disk_state_before);
        });
        project.read_with(cx, |project, cx| {
            let worktree = project.worktrees(cx).next().unwrap().read(cx);
            assert_eq!(
                worktree
                    .entry_for_path(rel_path("junk/a/b/deep.txt"))
                    .map(|entry| entry.path.as_ref()),
                Some(rel_path("junk/a/b/deep.txt"))
            );
        });
    }

    #[gpui::test]
    async fn test_git_init_at_root_activates_parked_repositories(cx: &mut TestAppContext) {
        init_test(cx);
        let (fs, project) = build_project(
            cx,
            json!({
                "nested": {
                    "repo": {
                        ".git": {},
                        "a.txt": ""
                    }
                }
            }),
        )
        .await;

        assert_repositories(&project, cx, &[], &[path!("/root/nested/repo")]);

        fs.create_dir(Path::new(path!("/root/.git"))).await.unwrap();
        cx.executor().run_until_parked();

        assert_repositories(
            &project,
            cx,
            &[path!("/root"), path!("/root/nested/repo")],
            &[],
        );
    }

    fn init_test(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
        });
    }

    async fn build_project(
        cx: &mut TestAppContext,
        tree: serde_json::Value,
    ) -> (Arc<FakeFs>, Entity<Project>) {
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(path!("/root"), tree).await;
        let project = Project::test(fs.clone(), [path!("/root").as_ref()], cx).await;
        cx.executor().run_until_parked();
        (fs, project)
    }

    #[track_caller]
    fn assert_repositories(
        project: &Entity<Project>,
        cx: &mut TestAppContext,
        expected_active: &[&str],
        expected_parked: &[&str],
    ) {
        let (mut active, mut parked) = project.read_with(cx, |project, cx| {
            (
                project
                    .repositories(cx)
                    .values()
                    .map(|repository| repository.read(cx).work_directory_abs_path.to_path_buf())
                    .collect::<Vec<_>>(),
                project
                    .git_store()
                    .read(cx)
                    .parked_repositories()
                    .iter()
                    .map(|parked| parked.work_directory_abs_path().to_path_buf())
                    .collect::<Vec<_>>(),
            )
        });
        active.sort();
        parked.sort();
        assert_eq!(
            active,
            expected_active
                .iter()
                .map(PathBuf::from)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            parked,
            expected_parked
                .iter()
                .map(PathBuf::from)
                .collect::<Vec<_>>()
        );
    }

    fn set_file_scan_depth(cx: &mut TestAppContext, depth: u32) {
        cx.update(|cx| {
            cx.update_global::<SettingsStore, _>(|store, cx| {
                store.update_user_settings(cx, |settings| {
                    settings.project.worktree.file_scan_depth = Some(depth);
                });
            });
        });
    }
}
