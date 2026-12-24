use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let dir = env::temp_dir().join(format!("open-notes-test-{pid}-{tag}-{n}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn apply_ops_creates_edits_moves_and_deletes() {
    let t = TempDir::new("ops");
    let root = t.path();
    let ops = vec![
        Op::CreateFolder {
            path: "Ideas".into(),
        },
        Op::SaveNote {
            old_path: None,
            new_path: "Ideas/First.md".into(),
            content: "hello".into(),
        },
        Op::SaveNote {
            old_path: Some("Ideas/First.md".into()),
            new_path: "Ideas/Second.md".into(),
            content: "renamed".into(),
        },
        Op::SaveNote {
            old_path: None,
            new_path: "Root.md".into(),
            content: "root".into(),
        },
        Op::DeleteNote {
            path: "Root.md".into(),
        },
        Op::CreateFolder {
            path: "Empty".into(),
        },
        Op::RenameFolder {
            old: "Ideas".into(),
            new: "Projects".into(),
        },
        Op::SaveNote {
            old_path: Some("Ideas/Second.md".into()),
            new_path: "Projects/Second.md".into(),
            content: "edited after folder rename".into(),
        },
    ];
    apply_ops(root, &ops).unwrap();

    assert!(!root.join("Root.md").exists());
    assert!(root.join("Empty").join(".gitkeep").is_file());
    assert!(!root.join("Ideas").exists());
    let content = fs::read_to_string(root.join("Projects").join("Second.md")).unwrap();
    assert_eq!(content, "edited after folder rename\n");

    let (files, folders) = load_tree(root).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "Projects/Second.md");
    assert!(folders.contains(&"Projects".to_string()));
    assert!(folders.contains(&"Empty".to_string()));
    assert!(!folders.contains(&"Root".to_string()));
}

#[test]
fn saving_a_note_into_a_new_folder_removes_the_emptied_parent() {
    let t = TempDir::new("move");
    let root = t.path();
    let ops = vec![
        Op::SaveNote {
            old_path: None,
            new_path: "Work/Deep/Plan.md".into(),
            content: "plan".into(),
        },
        Op::SaveNote {
            old_path: Some("Work/Deep/Plan.md".into()),
            new_path: "Plans/Plan.md".into(),
            content: "plan".into(),
        },
    ];
    apply_ops(root, &ops).unwrap();
    assert!(root.join("Plans").join("Plan.md").is_file());
    assert!(!root.join("Work").exists());
}

#[test]
fn load_tree_skips_hidden_files_and_non_markdown() {
    let t = TempDir::new("load");
    let root = t.path();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git").join("config"), "x").unwrap();
    fs::write(root.join(".secret.md"), "hidden").unwrap();
    fs::write(root.join(".hidden.secret"), "hidden").unwrap();
    fs::create_dir_all(root.join("Notes")).unwrap();
    fs::write(root.join("Notes").join("a.md"), "alpha").unwrap();
    fs::write(root.join("Notes").join("b.txt"), "text").unwrap();
    fs::write(root.join("README.MD"), "caps").unwrap();
    fs::create_dir_all(root.join("Secrets")).unwrap();
    fs::write(root.join("Secrets").join("abc123.secret"), "envelope").unwrap();
    let (files, folders) = load_tree(root).unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["Notes/a.md", "README.MD", "Secrets/abc123.secret"]
    );
    assert_eq!(folders, vec!["Notes".to_string(), "Secrets".to_string()]);
    assert!(!folders.iter().any(|f| f.starts_with(".git")));
}

#[test]
fn apply_ops_and_load_tree_roundtrip_secret_files() {
    let t = TempDir::new("secret-ops");
    let root = t.path();
    let envelope = "open-notes-secret-v1\nkdf=argon2id\nm=19456,t=2,p=1\nsalt=AAAA\nnonce=BBBB\nciphertext=CCCC";
    apply_ops(
        root,
        &[
            Op::CreateFolder {
                path: "Secrets".into(),
            },
            Op::SaveNote {
                old_path: None,
                new_path: "Secrets/0123456789abcdef.secret".into(),
                content: envelope.into(),
            },
        ],
    )
    .unwrap();
    let path = root.join("Secrets").join("0123456789abcdef.secret");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{envelope}\n"),
        "envelope text is written unchanged with a trailing newline"
    );
    let (files, folders) = load_tree(root).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "Secrets/0123456789abcdef.secret");
    assert!(files[0].content.starts_with("open-notes-secret-v1\n"));
    assert!(folders.contains(&"Secrets".to_string()));

    // Moving between folders keeps the opaque filename and updates the file.
    apply_ops(
        root,
        &[Op::SaveNote {
            old_path: Some("Secrets/0123456789abcdef.secret".into()),
            new_path: "Archive/0123456789abcdef.secret".into(),
            content: format!("{envelope}\n"),
        }],
    )
    .unwrap();
    assert!(!path.exists());
    assert!(root.join("Archive/0123456789abcdef.secret").is_file());
    let (files, folders) = load_tree(root).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "Archive/0123456789abcdef.secret");
    assert!(folders.contains(&"Archive".to_string()));
    assert!(folders.contains(&"Secrets".to_string()));

    apply_ops(
        root,
        &[Op::DeleteNote {
            path: "Archive/0123456789abcdef.secret".into(),
        }],
    )
    .unwrap();
    assert!(!root.join("Archive/0123456789abcdef.secret").exists());
    assert!(load_tree(root).unwrap().0.is_empty());
}

#[test]
fn secret_note_commit_messages_never_leak_titles() {
    let save = |old: Option<&str>, new: &str| Op::SaveNote {
        old_path: old.map(str::to_string),
        new_path: new.into(),
        content: "open-notes-secret-v1\ntitle=Payroll password\n".into(),
    };
    assert_eq!(
        commit_message(&[save(None, "Secrets/0123.secret")]),
        "Add secret note"
    );
    assert_eq!(
        commit_message(&[save(Some("Secrets/0123.secret"), "Secrets/0123.secret")]),
        "Update secret note"
    );
    assert_eq!(
        commit_message(&[Op::DeleteNote {
            path: "Secrets/0123.secret".into()
        }]),
        "Delete secret note"
    );
    assert_eq!(
        commit_message(&[save(Some("Secrets/0123.secret"), "Archive/0123.secret")]),
        "Move secret note to Archive"
    );
    assert_eq!(
        commit_message(&[save(Some("Secrets/0123.secret"), "Secrets/4567.secret")]),
        "Update secret note"
    );
    let msg = commit_message(&[save(None, "Secrets/9999.secret")]);
    assert!(!msg.contains("Payroll"));
}

#[test]
fn commit_message_reads_naturally() {
    let save = |old: Option<&str>, new: &str| Op::SaveNote {
        old_path: old.map(str::to_string),
        new_path: new.into(),
        content: String::new(),
    };
    assert_eq!(commit_message(&[save(None, "Ideas/Plan.md")]), "Add Plan");
    assert_eq!(
        commit_message(&[save(Some("Ideas/Plan.md"), "Ideas/Plan.md")]),
        "Update Plan"
    );
    assert_eq!(
        commit_message(&[save(Some("Ideas/Plan.md"), "Ideas/Roadmap.md")]),
        "Rename Plan to Roadmap"
    );
    assert_eq!(
        commit_message(&[save(Some("Ideas/Plan.md"), "Work/Plan.md")]),
        "Move Plan to Work"
    );
    assert_eq!(
        commit_message(&[save(None, "A.md"), save(None, "B.md")]),
        "Update 2 notes"
    );
}

#[test]
fn commit_two_notes_and_read_them_back_with_history() {
    let t = TempDir::new("git");
    let root = t.path();
    let account = Account {
        login: "tester".into(),
        name: "Test Er".into(),
    };
    let ops = vec![Op::SaveNote {
        old_path: None,
        new_path: "Journal/Day one.md".into(),
        content: "Hello **world**.".into(),
    }];
    apply_ops(root, &ops).unwrap();
    git(root, &["init", "-b", "main"]).unwrap();
    assert!(commit_all(root, &account, "Add Day one").unwrap());
    assert!(!commit_all(root, &account, "No changes").unwrap());
    let log = git(root, &["log", "-1", "--pretty=%s%n%an <%ae>"]).unwrap();
    assert!(log.contains("Add Day one"));
    assert!(log.contains("Test Er <tester@users.noreply.github.com>"));

    let (files, _) = load_tree(root).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(
        files[0].content, "Hello **world**.\n",
        "content stays raw markdown"
    );
    assert!(
        files[0].modified_ms > 0,
        "commit timestamp came from git log"
    );
}

#[test]
fn safe_join_rejects_traversal() {
    assert!(safe_join(Path::new("/tmp/x"), "../etc").is_err());
    assert!(safe_join(Path::new("/tmp/x"), "a/../../b").is_err());
    assert_eq!(
        safe_join(Path::new("/tmp/x"), "/abs").unwrap(),
        Path::new("/tmp/x").join("abs")
    );
    assert!(safe_join(Path::new("/tmp/x"), "a b/c.md").is_ok());
}

fn git_ok(dir: &Path, args: &[&str]) -> String {
    git(dir, args).unwrap_or_else(|e| panic!("git {args:?} in {} failed: {e}", dir.display()))
}

fn remote_file(bare: &Path, path: &str) -> String {
    git_ok(bare, &["show", &format!("main:{path}")])
}

#[test]
fn persist_pushes_new_notes_and_reconciles_remote_edits() {
    let bare = TempDir::new("bare");
    let bare_str = bare.path().to_string_lossy().into_owned();
    git_ok(bare.path(), &["init", "--bare", "-b", "main"]);

    let work = TempDir::new("work");
    git_ok(work.path(), &["init", "-b", "main"]);
    git_ok(work.path(), &["remote", "add", "origin", &bare_str]);
    fs::write(work.path().join("Welcome.md"), "Hello from Open Notes.\n").unwrap();
    let account = Account {
        login: "tester".into(),
        name: "Test Er".into(),
    };
    assert!(commit_all(work.path(), &account, "Open Notes: create notebook").unwrap());
    push_with_recovery(work.path(), "main", &account).unwrap();

    // A save batch creates a folder, adds a note, and renames an existing note into the folder.
    let job = PersistJob {
        author: account.clone(),
        ops: vec![
            Op::CreateFolder {
                path: "Journal".into(),
            },
            Op::SaveNote {
                old_path: None,
                new_path: "Journal/Day one.md".into(),
                content: "A **fresh** note.\n".into(),
            },
            Op::SaveNote {
                old_path: Some("Welcome.md".into()),
                new_path: "Journal/Welcome.md".into(),
                content: "Hello from Open Notes, moved.\n".into(),
            },
        ],
    };
    persist_in(work.path(), &job).unwrap();

    assert_eq!(
        remote_file(bare.path(), "Journal/Day one.md"),
        "A **fresh** note.\n"
    );
    assert_eq!(
        remote_file(bare.path(), "Journal/Welcome.md"),
        "Hello from Open Notes, moved.\n"
    );
    let tree = git_ok(bare.path(), &["ls-tree", "-r", "--name-only", "main"]);
    assert!(
        !tree.lines().any(|l| l == "Welcome.md"),
        "old path removed on rename:\n{tree}"
    );
    let log = git_ok(work.path(), &["log", "-1", "--pretty=%s"]);
    assert_eq!(log.trim(), "Organize notes");
    assert!(
        git_ok(work.path(), &["status", "--porcelain"])
            .trim()
            .is_empty()
    );

    // Another machine edits a different note and pushes. Our next save must rebase onto it.
    let cloner = TempDir::new("cloner");
    let other = cloner.path().join("other");
    git_ok(
        cloner.path(),
        &["clone", "--quiet", &bare_str, &other.to_string_lossy()],
    );
    fs::write(
        other.join("Journal/Day one.md"),
        "A **fresh** note.\n\nEdited elsewhere.\n",
    )
    .unwrap();
    let other_account = Account {
        login: "other".into(),
        name: "Other Machine".into(),
    };
    assert!(commit_all(&other, &other_account, "Edit from another machine").unwrap());
    push_with_recovery(&other, "main", &other_account).unwrap();

    let job2 = PersistJob {
        author: account.clone(),
        ops: vec![
            Op::SaveNote {
                old_path: None,
                new_path: "Ideas/Plan.md".into(),
                content: "## Plan\n\n- [x] Sync from this machine\n".into(),
            },
            Op::SaveNote {
                old_path: Some("Journal/Welcome.md".into()),
                new_path: "Journal/Welcome.md".into(),
                content: "Hello from Open Notes, edited locally.\n".into(),
            },
            Op::SaveSettings {
                content: settings_json(&Settings {
                    auto_save: false,
                    ..Settings::default()
                }),
            },
        ],
    };
    persist_in(work.path(), &job2).unwrap();
    assert_eq!(
        remote_file(bare.path(), SETTINGS_FILE),
        settings_json(&Settings {
            auto_save: false,
            ..Settings::default()
        })
    );

    assert_eq!(
        remote_file(bare.path(), "Journal/Day one.md"),
        "A **fresh** note.\n\nEdited elsewhere.\n",
        "remote edit survived the rebase and push"
    );
    assert_eq!(
        remote_file(bare.path(), "Ideas/Plan.md"),
        "## Plan\n\n- [x] Sync from this machine\n"
    );
    assert_eq!(
        remote_file(bare.path(), "Journal/Welcome.md"),
        "Hello from Open Notes, edited locally.\n"
    );
    let log = git_ok(work.path(), &["log", "--pretty=%s", "-3"]);
    assert!(log.contains("Edit from another machine"));
    assert!(
        log.contains("Update 2 notes")
            || log.contains("Add Plan")
            || log.contains("Organize notes"),
        "log:\n{log}"
    );
    assert!(
        git_ok(work.path(), &["status", "--porcelain"])
            .trim()
            .is_empty()
    );

    // Deleting a note and a folder removes them from the remote too.
    let job3 = PersistJob {
        author: account,
        ops: vec![
            Op::DeleteNote {
                path: "Ideas/Plan.md".into(),
            },
            Op::DeleteFolder {
                path: "Journal".into(),
            },
        ],
    };
    persist_in(work.path(), &job3).unwrap();
    let tree = git_ok(bare.path(), &["ls-tree", "-r", "--name-only", "main"]);
    assert_eq!(
        tree.trim(),
        SETTINGS_FILE,
        "notes deleted, settings kept:\n{tree}"
    );
}

#[test]
fn settings_json_round_trips_and_ignores_bad_input() {
    let off = settings_json(&Settings {
        auto_save: false,
        ..Settings::default()
    });
    assert!(off.contains("\"auto_save\": false"));
    assert!(!parse_settings(&off).auto_save);
    let on = settings_json(&Settings {
        auto_save: true,
        ..Settings::default()
    });
    assert!(parse_settings(&on).auto_save);
    assert!(Settings::default().auto_save);
    assert!(parse_settings("not json").auto_save);
    assert!(parse_settings("{}").auto_save);
    let dark = settings_json(&Settings {
        auto_save: true,
        theme: crate::theme::Theme::Dark,
    });
    assert!(dark.contains("\"theme\": \"dark\""));
    assert_eq!(parse_settings(&dark).theme, crate::theme::Theme::Dark);
    assert_eq!(
        parse_settings("{\"theme\": \"light\"}").theme,
        crate::theme::Theme::Light
    );
    assert_eq!(parse_settings("{}").theme, crate::theme::Theme::System);
    assert_eq!(
        commit_message(&[Op::SaveSettings {
            content: off.clone()
        }]),
        "Update settings"
    );
    let save = Op::SaveNote {
        old_path: None,
        new_path: "Ideas/Plan.md".into(),
        content: String::new(),
    };
    assert_eq!(
        commit_message(&[save, Op::SaveSettings { content: off }]),
        "Update 1 note and settings"
    );
}

#[test]
fn apply_ops_writes_the_settings_file() {
    let t = TempDir::new("settings-ops");
    let body = settings_json(&Settings {
        auto_save: false,
        ..Settings::default()
    });
    apply_ops(
        t.path(),
        &[Op::SaveSettings {
            content: body.clone(),
        }],
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(t.path().join(SETTINGS_FILE)).unwrap(),
        body
    );
    assert!(!read_settings(t.path()).auto_save);
    assert_eq!(
        fs::read_to_string(t.path().join(SETTINGS_FILE)).unwrap(),
        body
    );
}

#[test]
fn ensure_settings_file_seeds_and_pushes_older_notebooks() {
    let bare = TempDir::new("settings-bare");
    let bare_str = bare.path().to_string_lossy().into_owned();
    git_ok(bare.path(), &["init", "--bare", "-b", "main"]);
    let work = TempDir::new("settings-work");
    git_ok(work.path(), &["init", "-b", "main"]);
    git_ok(work.path(), &["remote", "add", "origin", &bare_str]);
    fs::write(work.path().join("Welcome.md"), "Hi\n").unwrap();
    let account = Account {
        login: "tester".into(),
        name: "Test Er".into(),
    };
    commit_all(work.path(), &account, "Initial").unwrap();
    push_with_recovery(work.path(), "main", &account).unwrap();

    ensure_settings_file(&account, work.path()).unwrap();
    assert!(work.path().join(SETTINGS_FILE).is_file());
    assert_eq!(
        remote_file(bare.path(), SETTINGS_FILE),
        settings_json(&Settings::default())
    );
    // Calling it again when the file exists is a no-op.
    ensure_settings_file(&account, work.path()).unwrap();
    assert_eq!(
        git_ok(bare.path(), &["log", "--oneline"]).lines().count(),
        2
    );
}

#[test]
fn local_snapshot_reads_checkout_without_network_or_git_processes() {
    let t = TempDir::new("snapshot");
    let root = t.path();
    // No checkout yet.
    assert!(local_snapshot_in(root).is_none());

    let git_dir = root.join(".git");
    fs::create_dir_all(&git_dir).unwrap();
    fs::write(
        git_dir.join("config"),
        "[core]\n\trepositoryformatversion = 0\n[remote \"origin\"]\n\turl = git@github.com:octocat/open-notes.git\n",
    )
    .unwrap();
    fs::write(git_dir.join("HEAD"), "ref: refs/heads/trunk\n").unwrap();
    assert!(local_snapshot_in(root).is_none(), "needs the settings file");

    fs::write(
        root.join(SETTINGS_FILE),
        settings_json(&Settings {
            auto_save: false,
            ..Settings::default()
        }),
    )
    .unwrap();
    fs::create_dir_all(root.join("Ideas")).unwrap();
    fs::write(root.join("Welcome.md"), "Hello\n").unwrap();
    fs::write(root.join("Ideas").join("Plan.md"), "Plan\n").unwrap();

    let snap = local_snapshot_in(root).unwrap();
    assert_eq!(snap.account.login, "octocat");
    assert_eq!(snap.branch, "trunk");
    assert!(!snap.settings.auto_save);
    let paths: Vec<&str> = snap.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["Ideas/Plan.md", "Welcome.md"]);
    assert_eq!(snap.folders, vec!["Ideas".to_string()]);
}

#[test]
fn github_login_is_parsed_from_https_and_ssh_remotes() {
    assert_eq!(
        login_from_git_config(
            "[remote \"origin\"]\n\turl = https://github.com/norjamille-kasan/open-notes\n"
        ),
        Some("norjamille-kasan".into())
    );
    assert_eq!(
        login_from_git_config(
            "[remote \"origin\"]\n\turl = git@github.com:octocat/open-notes.git\n"
        ),
        Some("octocat".into())
    );
    assert_eq!(
        login_from_git_config("[remote \"origin\"]\n\turl = https://example.com/other/repo.git\n"),
        None
    );
    assert_eq!(
        login_from_git_config("[remote \"origin\"]\n\turl = https://github.com/open-notes\n"),
        None
    );
}
