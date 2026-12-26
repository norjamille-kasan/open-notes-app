use super::*;

#[test]
fn titles_become_safe_filenames_without_breaking_display() {
    assert_eq!(sanitize_title("  Reading list  "), "Reading list");
    assert_eq!(sanitize_title("Q4 / Planning: draft?"), "Q4 Planning draft");
    assert_eq!(sanitize_title("..."), "Untitled");
    assert_eq!(sanitize_title("   "), "Untitled");
    assert_eq!(sanitize_title("Café notes 🚀"), "Café notes 🚀");
    assert_eq!(sanitize_title("a".repeat(120).as_str()).chars().count(), 80);
}

#[test]
fn folder_names_are_trimmed_and_single_line() {
    assert_eq!(sanitize_folder_name("  Work   Notes "), "Work Notes");
    assert_eq!(sanitize_folder_name("a/b\\c"), "a b c");
    assert_eq!(sanitize_folder_name("   "), "");
    assert_eq!(sanitize_folder_name("...hidden"), "hidden");
}

#[test]
fn path_helpers_split_folder_title_and_name() {
    assert_eq!(folder_of("Ideas/Projects/Open Notes.md"), "Ideas/Projects");
    assert_eq!(folder_of("Welcome.md"), "");
    assert_eq!(file_name_of("Ideas/Reading list.md"), "Reading list.md");
    assert_eq!(title_from_path("Ideas/Reading list.md"), "Reading list");
    assert_eq!(title_from_path("README.MD"), "README");
    assert_eq!(join_folder("", "Welcome"), "Welcome");
    assert_eq!(join_folder("Ideas", "Welcome"), "Ideas/Welcome");
}

#[test]
fn snippets_flatten_whitespace_and_truncate() {
    assert_eq!(snippet_of("  hello\n\n world\tagain "), "hello world again");
    let long = "word ".repeat(60);
    let out = snippet_of(&long);
    assert!(out.ends_with('…'));
    assert_eq!(out.chars().count(), 141);
    assert_eq!(snippet_of("   "), "");
    assert_eq!(word_count("one two\nthree"), 3);
}

#[test]
fn visible_notes_filter_by_folder_subtree_and_search() {
    let mut s = State::demo();
    let total = s.notes.len();
    assert_eq!(s.visible_notes().len(), total);

    // Selecting a folder includes notes in nested folders.
    s.folders.insert("Ideas/Reading".into());
    s.notes
        .iter_mut()
        .find(|n| n.display_title() == "Reading list")
        .unwrap()
        .folder = "Ideas/Reading".into();
    s.selected_folder = Some("Ideas".into());
    let ideas = s.visible_notes();
    assert_eq!(ideas.len(), 1);
    assert_eq!(ideas[0].display_title(), "Reading list");

    // Search is case-insensitive across title and body.
    s.selected_folder = None;
    s.search.replace_text("ON TRACK");
    let hits = s.visible_notes();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].display_title(), "Launch checklist");

    s.search.replace_text("no-such-phrase");
    assert!(s.visible_notes().is_empty());
    assert!(s.has_search());
}

#[test]
fn folder_counts_include_nested_notes() {
    let s = State::demo();
    assert_eq!(s.folder_count("Ideas"), 1);
    assert_eq!(s.folder_count("Work"), 1);
    assert_eq!(s.folder_count("Archive"), 0);
    assert_eq!(s.total_count(), 4);
}

#[test]
fn creating_a_folder_validates_and_queues_a_repository_operation() {
    let mut s = State::demo();
    s.selected_folder = Some("Ideas".into());
    s.open_new_folder_dialog();
    match &mut s.dialog {
        Some(Dialog::NewFolder { name, .. }) => name.replace_text("Reading"),
        _ => panic!("new folder dialog should be open"),
    }
    s.submit_new_folder();
    assert!(s.folders.contains("Ideas/Reading"));
    assert_eq!(s.selected_folder.as_deref(), Some("Ideas/Reading"));
    assert!(s.dialog.is_none());
    assert!(
        s.pending_ops
            .iter()
            .any(|op| matches!(op, Op::CreateFolder { path } if path == "Ideas/Reading"))
    );

    // Duplicate name keeps the dialog open with an error.
    s.open_new_folder_dialog();
    if let Some(Dialog::NewFolder { parent, name, .. }) = &mut s.dialog {
        parent.clear();
        name.replace_text("Work");
    }
    s.submit_new_folder();
    match &s.dialog {
        Some(Dialog::NewFolder { error, .. }) => assert!(error.is_some()),
        _ => panic!("duplicate folder should keep the dialog open"),
    }
}

#[test]
fn renaming_a_folder_moves_notes_and_queue_entries_with_it() {
    let mut s = State::demo();
    s.folders.insert("Work/Planning".into());
    s.selected_folder = Some("Work".into());
    s.open_rename_folder_dialog();
    match &mut s.dialog {
        Some(Dialog::RenameFolder { name, .. }) => name.replace_text("Studio"),
        _ => panic!("rename dialog should be open"),
    }
    s.submit_rename_folder();
    assert!(s.folders.contains("Studio"));
    assert!(s.folders.contains("Studio/Planning"));
    assert!(
        !s.folders
            .iter()
            .any(|f| f == "Work" || f.starts_with("Work/"))
    );
    let note = s
        .notes
        .iter()
        .find(|n| n.display_title() == "Launch checklist")
        .unwrap();
    assert_eq!(note.folder, "Studio");
    assert_eq!(note.path, "Studio/Launch checklist.md");
    assert!(note.dirty);
    assert_eq!(s.selected_folder.as_deref(), Some("Studio"));
    assert!(
        s.pending_ops.iter().any(
            |op| matches!(op, Op::RenameFolder { old, new } if old == "Work" && new == "Studio")
        )
    );
}

#[test]
fn moving_a_note_changes_its_folder_and_desired_path() {
    let mut s = State::demo();
    let id = s
        .notes
        .iter()
        .find(|n| n.display_title() == "Reading list")
        .unwrap()
        .id;
    s.move_note_to(id, "Archive".into());
    let note = s.note(id).unwrap();
    assert_eq!(note.folder, "Archive");
    assert_eq!(note.path, "Archive/Reading list.md");
    assert!(note.dirty);
    // Moving to a folder that does not exist is ignored.
    s.dialog = Some(Dialog::MoveNote { note_id: id });
    s.move_note_to(id, "Nowhere".into());
    assert_eq!(s.note(id).unwrap().folder, "Archive");
    assert!(s.dialog.is_some());
}

#[test]
fn unique_paths_append_a_counter_on_collision() {
    let mut s = State::demo();
    s.notes.clear();
    s.next_id = 1;
    let mut mk = |title: &str, folder: &str| {
        let id = s.next_id;
        s.next_id += 1;
        let note = Note {
            id,
            folder: folder.into(),
            path: unique_path_in(&s.notes, folder, title, None),
            remote_path: None,
            title: TextEdit::new(title),
            edit: markdown::from_markdown(""),
            snippet: String::new(),
            words: 0,
            updated_ms: 0,
            dirty: true,
            rev: 1,
            secret: false,
            locked: false,
            secret_raw: String::new(),
        };
        s.notes.push(note);
    };
    mk("Untitled", "");
    mk("Untitled", "");
    mk("Untitled", "Ideas");
    let paths: Vec<&str> = s.notes.iter().map(|n| n.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["Untitled.md", "Untitled 2.md", "Ideas/Untitled.md"]
    );
}

#[test]
fn link_submission_normalizes_addresses_and_errors_on_empty_input() {
    let mut s = State::demo();
    s.selected_note = s
        .notes
        .iter()
        .find(|n| n.display_title() == "Reading list")
        .map(|n| n.id);
    let id = s.selected_note.unwrap();
    // Select the word "Books".
    let pos = s.note(id).unwrap().edit.text.find("Books").unwrap();
    s.notes
        .iter_mut()
        .find(|n| n.id == id)
        .unwrap()
        .edit
        .set_selection(pos, pos + 5);
    s.open_link_dialog();
    match &mut s.dialog {
        Some(Dialog::Link { url, .. }) => url.replace_text("example.com/reading"),
        _ => panic!("link dialog should be open"),
    }
    s.submit_link();
    assert!(s.dialog.is_none());
    let note = s.note(id).unwrap();
    assert!(
        note.edit
            .marks()
            .iter()
            .any(|m| matches!(&m.mark, Mark::Link(u) if u == "https://example.com/reading"))
    );
    assert!(note.dirty);
}

#[test]
fn a_new_note_is_created_in_the_selected_folder_with_an_untaken_name() {
    let mut s = State::demo();
    s.selected_folder = Some("Ideas".into());
    let path = unique_path_in(&s.notes, "Ideas", "Untitled", None);
    assert_eq!(path, "Ideas/Untitled.md");
    s.notes.push(Note {
        id: 99,
        folder: "Ideas".into(),
        path: path.clone(),
        remote_path: None,
        title: TextEdit::new("Untitled"),
        edit: markdown::from_markdown(""),
        snippet: String::new(),
        words: 0,
        updated_ms: 0,
        dirty: true,
        rev: 1,
        secret: false,
        locked: false,
        secret_raw: String::new(),
    });
    assert_eq!(
        unique_path_in(&s.notes, "Ideas", "Untitled", None),
        "Ideas/Untitled 2.md"
    );
    assert_eq!(
        unique_path_in(&s.notes, "Ideas", "Untitled", Some(99)),
        path
    );
}

#[test]
fn collect_save_ops_snapshots_content_paths_and_folders() {
    let mut s = State::demo();
    let reading = s
        .notes
        .iter()
        .find(|n| n.display_title() == "Reading list")
        .unwrap()
        .id;
    let welcome = s
        .notes
        .iter()
        .find(|n| n.display_title() == "Welcome")
        .unwrap()
        .id;

    // Rename a note's title, move another note, add a folder and a pending delete.
    s.notes
        .iter_mut()
        .find(|n| n.id == reading)
        .unwrap()
        .title
        .replace_text("Books I love");
    s.title_changed(reading);
    s.move_note_to(reading, "Archive".into());
    s.folders.insert("Letters".into());
    s.pending_ops.push(Op::CreateFolder {
        path: "Letters".into(),
    });
    s.pending_deletes.push("Old/Dead.md".into());
    if let Some(welcome_note) = s.notes.iter_mut().find(|n| n.id == welcome) {
        welcome_note.edit = markdown::from_markdown("Hello world.\n");
        welcome_note.edit.insert("Extra ");
    }
    s.content_changed(welcome);

    let (ops, sent) = s.collect_save_ops();
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::CreateFolder { path } if path == "Letters"))
    );
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::DeleteNote { path } if path == "Old/Dead.md"))
    );

    let reading_op = ops
        .iter()
        .find_map(|op| match op {
            Op::SaveNote {
                old_path,
                new_path,
                content,
            } if new_path.contains("Books I love") => Some((old_path, new_path, content)),
            _ => None,
        })
        .expect("renamed and moved note is saved");
    assert_eq!(reading_op.0.as_deref(), Some("Ideas/Reading list.md"));
    assert_eq!(reading_op.1, "Archive/Books I love.md");
    assert!(
        reading_op.2.contains("_The Creative Act_"),
        "rich italic survives as markdown:\n{}",
        reading_op.2
    );

    let welcome_op = ops
        .iter()
        .find_map(|op| match op {
            Op::SaveNote {
                new_path, content, ..
            } if new_path == "Welcome.md" => Some(content),
            _ => None,
        })
        .expect("edited welcome note is saved");
    assert_eq!(welcome_op, "Extra Hello world.\n");

    let untouched = s
        .notes
        .iter()
        .find(|n| n.display_title() == "Morning pages")
        .unwrap();
    assert!(
        !ops.iter()
            .any(|op| matches!(op, Op::SaveNote { new_path, .. } if new_path == &untouched.path))
    );
    assert_eq!(sent.len(), 2);
    // Note paths on the state reflect the new location for rendering.
    let reading_note = s.note(reading).unwrap();
    assert_eq!(reading_note.path, "Archive/Books I love.md");
    assert_eq!(reading_note.folder, "Archive");
}

#[test]
fn manual_save_mode_prompts_before_switching_notes_folders_or_creating() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    s.auto_save = false;
    let selected = s.selected_note.unwrap();
    let target = s.notes.iter().find(|n| n.id != selected).unwrap().id;
    let notes_before = s.notes.len();

    s.notes
        .iter_mut()
        .find(|n| n.id == selected)
        .unwrap()
        .edit
        .insert("Draft ");
    s.content_changed(selected);
    assert!(s.dirty);

    s.select_note(target, &mut tx);
    assert_eq!(s.selected_note, Some(selected), "note did not switch");
    match &s.dialog {
        Some(Dialog::Unsaved { after, saving, .. }) => {
            assert_eq!(*after, AfterUnsaved::SelectNote(target));
            assert!(!saving);
        }
        _ => panic!("expected unsaved prompt for switching notes"),
    }
    s.close_dialog(&mut tx);
    assert!(s.dialog.is_none());

    s.select_folder(Some("Ideas".into()), &mut tx);
    assert_eq!(s.selected_folder, None);
    match &s.dialog {
        Some(Dialog::Unsaved {
            after: AfterUnsaved::SelectFolder(folder),
            ..
        }) => assert_eq!(folder.as_deref(), Some("Ideas")),
        _ => panic!("expected unsaved prompt for switching folders"),
    }
    s.close_dialog(&mut tx);

    s.new_note(&mut tx);
    assert_eq!(s.notes.len(), notes_before);
    match &s.dialog {
        Some(Dialog::Unsaved {
            after: AfterUnsaved::NewNote,
            ..
        }) => {}
        _ => panic!("expected unsaved prompt for a new note"),
    }
}

#[test]
fn manual_mode_prompts_on_close_and_quit_and_can_discard() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    s.auto_save = false;
    let selected = s.selected_note.unwrap();
    s.content_changed(selected);

    assert!(matches!(
        on_close_request(&mut s, &mut tx),
        CloseResponse::Defer
    ));
    match &s.dialog {
        Some(Dialog::Unsaved {
            after: AfterUnsaved::CloseWindow,
            ..
        }) => {}
        _ => panic!("expected unsaved prompt on close"),
    }
    s.unsaved_discard(&mut tx);
    assert!(s.dialog.is_none());
    assert!(!s.dirty);
    assert!(matches!(
        on_close_request(&mut s, &mut tx),
        CloseResponse::Close
    ));

    s.content_changed(selected);
    assert!(matches!(
        on_quit_request(&mut s, &mut tx),
        QuitResponse::Defer
    ));
    match &s.dialog {
        Some(Dialog::Unsaved {
            after: AfterUnsaved::Quit,
            ..
        }) => {}
        _ => panic!("expected unsaved prompt on quit"),
    }
    s.close_dialog(&mut tx);

    // With nothing unsaved, closing and quitting are immediate.
    s.dirty = false;
    assert!(matches!(
        on_quit_request(&mut s, &mut tx),
        QuitResponse::Quit
    ));
}

#[test]
fn autosave_mode_switches_notes_without_a_prompt() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    assert!(s.auto_save);
    let selected = s.selected_note.unwrap();
    let target = s.notes.iter().find(|n| n.id != selected).unwrap().id;
    s.content_changed(selected);
    s.select_note(target, &mut tx);
    assert_eq!(s.selected_note, Some(target));
    assert!(s.dialog.is_none());

    // Turning auto-save off keeps clean navigation immediate.
    s.auto_save = false;
    s.dirty = false;
    let third = s.notes.iter().find(|n| n.id != target).unwrap().id;
    s.select_note(third, &mut tx);
    assert_eq!(s.selected_note, Some(third));
    assert!(s.dialog.is_none());
}

#[test]
fn auto_save_toggle_flips_the_preference() {
    let mut s = State::demo();
    assert!(s.auto_save);
    s.toggle_auto_save();
    assert!(!s.auto_save);
    s.toggle_auto_save();
    assert!(s.auto_save);
}

#[test]
fn autosave_off_does_not_arm_the_save_timer() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    s.auto_save = false;
    let id = s.selected_note.unwrap();
    s.content_changed(id);
    assert!(!poll(&mut s, 0.0, &mut tx));
    assert!(s.save_due.is_none());
    assert!(!s.save_in_flight);

    // Turning auto-save back on marks settings dirty; ignore that here to isolate note autosave.
    s.toggle_auto_save();
    assert!(s.auto_save);
    assert!(s.settings_dirty);
    s.settings_dirty = false;
    assert!(!poll(&mut s, 0.0, &mut tx));
    assert!(s.save_due.is_some());
    assert!(!s.save_in_flight);
    assert!(!poll(&mut s, 0.2, &mut tx));
    assert!(!s.save_in_flight);
}

#[test]
fn toggling_auto_save_marks_the_repo_settings_dirty() {
    let mut s = State::demo();
    s.settings_dirty = false;
    let rev = s.settings_rev;
    s.toggle_auto_save();
    assert!(!s.auto_save);
    assert!(s.settings_dirty);
    assert_eq!(s.settings_rev, rev + 1);
}

#[test]
#[ignore]
fn bench_typing_frame_cost() {
    use rune::{Env, Runtime};
    let mut state = State::demo();
    state.auto_save = false;
    let mut rt = Runtime::new(
        state,
        crate::view::view,
        (1280.0, 820.0),
        Env {
            system_dark: false,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    let id = rt.state.selected_note.unwrap();
    let n = 120usize;
    let start = std::time::Instant::now();
    for i in 0..n {
        if let Some(note) = rt.state.notes.iter_mut().find(|n| n.id == id) {
            note.edit.set_caret(0);
            note.edit.insert("word ");
        }
        rt.state.content_changed(id);
        rt.frame(1.0 / 60.0);
        let _ = i;
    }
    let per = start.elapsed() / n as u32;
    eprintln!(
        "typing frame cost over {n} frames: {:.3} ms/frame",
        per.as_secs_f64() * 1000.0
    );
}

#[test]
fn boot_install_adopts_settings_from_the_repository() {
    use crate::storage::{Account, BootData, Settings};
    let mut s = State::default();
    let data = BootData {
        account: Account {
            login: "tester".into(),
            name: "Test Er".into(),
        },
        files: Vec::new(),
        folders: Vec::new(),
        branch: "main".into(),
        repo_dir: std::path::PathBuf::from("/tmp/open-notes-test"),
        settings: Settings {
            auto_save: false,
            theme: crate::theme::Theme::Dark,
        },
    };
    s.install_boot(data, false);
    assert!(!s.auto_save);
    assert_eq!(s.theme, crate::theme::Theme::Dark);
    assert!(!s.settings_dirty);
}

fn persist_clean(s: &mut State) {
    let (_ops, sent) = s.collect_save_ops();
    for saved in sent {
        if let Some(note) = s.notes.iter_mut().find(|n| n.id == saved.id) {
            note.remote_path = Some(saved.path);
            note.dirty = false;
            note.snippet = snippet_of(&note.edit.text);
            note.words = word_count(&note.edit.text);
        }
    }
    s.dirty = false;
    s.pending_ops.clear();
    s.pending_deletes.clear();
}

fn create_secret_state(passphrase: &str) -> (State, u64) {
    let mut s = State::demo();
    let mut tx = Tx::default();
    s.new_secret_note(&mut tx);
    match &mut s.dialog {
        Some(Dialog::CreateSecretPassphrase {
            passphrase: first,
            confirm,
            ..
        }) => {
            first.replace_text(passphrase);
            confirm.replace_text(passphrase);
        }
        _ => panic!("expected create passphrase dialog"),
    }
    s.submit_create_secret_passphrase(&mut tx);
    let id = s.selected_note.expect("new secret note selected");
    (s, id)
}

fn edit_secret(s: &mut State, id: u64, title: &str, body: &str) {
    if let Some(note) = s.notes.iter_mut().find(|n| n.id == id) {
        note.title.replace_text(title);
        note.edit = markdown::from_markdown(body);
    }
    s.title_changed(id);
    s.content_changed(id);
}

fn fill_unlock(s: &mut State, passphrase: &str) {
    match &mut s.dialog {
        Some(Dialog::UnlockSecret {
            passphrase: field, ..
        }) => {
            field.replace_text(passphrase);
        }
        _ => panic!("expected unlock dialog"),
    }
}

#[test]
fn creating_secret_notes_validates_passphrase_and_uses_opaque_paths() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    let before = s.notes.len();

    s.new_secret_note(&mut tx);
    assert_eq!(s.notes.len(), before);
    match &s.dialog {
        Some(Dialog::CreateSecretPassphrase {
            action: SecretAction::NewSecretNote,
            ..
        }) => {}
        _ => panic!("expected create passphrase dialog"),
    }

    // Too short.
    match &mut s.dialog {
        Some(Dialog::CreateSecretPassphrase {
            passphrase,
            confirm,
            ..
        }) => {
            passphrase.replace_text("short");
            confirm.replace_text("short");
        }
        _ => unreachable!(),
    }
    s.submit_create_secret_passphrase(&mut tx);
    match &s.dialog {
        Some(Dialog::CreateSecretPassphrase { error, .. }) => {
            assert!(error.as_deref().unwrap().contains("8"));
        }
        _ => panic!("short passphrase should keep dialog open"),
    }
    assert!(s.secret_key.is_none());
    assert_eq!(s.notes.len(), before);

    // Mismatch.
    match &mut s.dialog {
        Some(Dialog::CreateSecretPassphrase {
            passphrase,
            confirm,
            ..
        }) => {
            passphrase.replace_text("long enough");
            confirm.replace_text("different one");
        }
        _ => unreachable!(),
    }
    s.submit_create_secret_passphrase(&mut tx);
    match &s.dialog {
        Some(Dialog::CreateSecretPassphrase { error, .. }) => {
            assert!(error.is_some());
        }
        _ => panic!("mismatched passphrase should keep dialog open"),
    }
    assert!(s.secret_key.is_none());

    // Valid.
    match &mut s.dialog {
        Some(Dialog::CreateSecretPassphrase {
            passphrase,
            confirm,
            ..
        }) => {
            passphrase.replace_text("long enough");
            confirm.replace_text("long enough");
        }
        _ => unreachable!(),
    }
    s.submit_create_secret_passphrase(&mut tx);
    assert!(s.dialog.is_none());
    assert!(s.secret_key.is_some());
    assert_eq!(s.notes.len(), before + 1);
    let id = s.selected_note.unwrap();
    let note = s.note(id).unwrap();
    assert!(note.secret && !note.locked && note.dirty);
    assert_eq!(note.folder, "Secrets");
    assert!(s.folders.contains("Secrets"));
    assert_eq!(s.selected_folder.as_deref(), Some("Secrets"));
    assert!(s.search.text.is_empty());
    assert!(note.path.starts_with("Secrets/"));
    assert!(note.path.ends_with(".secret"));
    assert!(!note.path.contains("Untitled"));
    assert!(!note.path.contains("secret note"));
    assert_eq!(note.display_title(), "Untitled");
    assert!(note.secret_raw.is_empty());

    // With the vault unlocked, a second secret note is created directly.
    s.new_secret_note(&mut tx);
    assert!(s.dialog.is_none());
    assert_eq!(s.notes.len(), before + 2);
    let id2 = s.selected_note.unwrap();
    assert_ne!(s.note(id).unwrap().path, s.note(id2).unwrap().path);
    assert!(s.note(id2).unwrap().secret);
}

#[test]
fn saving_a_secret_note_encrypts_content_and_never_renames_it_by_title() {
    let (mut s, id) = create_secret_state("correct horse battery");
    edit_secret(&mut s, id, "Database password", "hunter2 **secret** body");
    let path = s.note(id).unwrap().path.clone();

    let (ops, _sent) = s.collect_save_ops();
    let save = ops
        .iter()
        .find_map(|op| match op {
            Op::SaveNote {
                old_path,
                new_path,
                content,
            } if new_path == &path => Some((old_path.clone(), content.clone())),
            _ => None,
        })
        .expect("secret note saved");
    assert_eq!(save.0, None);
    assert!(save.1.starts_with("open-notes-secret-v1\n"));
    assert!(!save.1.contains("Database password"));
    assert!(!save.1.contains("hunter2"));
    assert_eq!(s.note(id).unwrap().secret_raw, save.1);
    let key = s.secret_key.as_ref().unwrap();
    let (title, body) = crate::secret::open(key, &save.1).unwrap();
    assert_eq!(title, "Database password");
    assert!(body.contains("hunter2 **secret** body"));
    assert_eq!(crate::storage::commit_message(&ops), "Add secret note");

    persist_clean(&mut s);
    edit_secret(
        &mut s,
        id,
        "Renamed secret title",
        "hunter2 **secret** body",
    );
    let (ops, _) = s.collect_save_ops();
    let (old_path, new_path, content) = ops
        .iter()
        .find_map(|op| match op {
            Op::SaveNote {
                old_path,
                new_path,
                content,
            } if new_path == &path => Some((old_path.clone(), new_path.clone(), content.clone())),
            _ => None,
        })
        .expect("renamed secret note saved in place");
    assert_eq!(old_path.as_deref(), Some(path.as_str()));
    assert_eq!(new_path, path);
    assert!(!new_path.contains("Renamed"));
    assert_eq!(s.note(id).unwrap().path, path);
    assert!(!content.contains("Renamed secret title"));
    let msg = crate::storage::commit_message(&ops);
    assert_eq!(msg, "Update secret note");
    assert!(!msg.contains("Renamed"));
    assert!(!msg.contains("Database"));
}

#[test]
fn locking_clears_plaintext_and_guards_dirty_secrets() {
    // A dirty secret note refuses to lock so edits are never silently lost.
    let (mut s, id) = create_secret_state("correct horse battery");
    edit_secret(&mut s, id, "Unsaved private title", "Unsaved private body");
    assert!(!s.lock_secrets());
    assert!(s.secret_key.is_some());
    let note = s.note(id).unwrap();
    assert!(!note.locked);
    assert_eq!(note.title.text, "Unsaved private title");
    assert!(note.edit.text.contains("Unsaved private body"));

    // Once saved, locking drops the key and clears every decrypted field.
    persist_clean(&mut s);
    assert!(s.lock_secrets());
    assert!(s.secret_key.is_none());
    let note = s.note(id).unwrap();
    assert!(note.secret && note.locked);
    assert!(note.title.text.is_empty());
    assert!(note.edit.text.is_empty());
    assert!(note.snippet.is_empty());
    assert_eq!(note.words, 0);
    assert_eq!(note.display_title(), "Locked secret");
    assert!(!note.dirty);
    assert!(note.secret_raw.starts_with("open-notes-secret-v1\n"));
    assert!(!note.secret_raw.contains("Unsaved private title"));

    // Locked notes are hidden from search and displayed generically.
    s.selected_folder = None;
    s.search.replace_text("");
    assert!(s.visible_notes().iter().any(|n| n.id == id));
    s.search.replace_text("Unsaved private title");
    assert!(!s.visible_notes().iter().any(|n| n.id == id));
    s.search.replace_text("Unsaved private body");
    assert!(!s.visible_notes().iter().any(|n| n.id == id));
    s.search.replace_text("Locked");
    assert!(!s.visible_notes().iter().any(|n| n.id == id));

    // Locked notes are never saved or marked dirty.
    let (ops, sent) = s.collect_save_ops();
    assert!(
        !ops.iter()
            .any(|op| matches!(op, Op::SaveNote { new_path, .. } if new_path.ends_with(".secret")))
    );
    assert!(sent.is_empty());
    assert!(!s.note(id).unwrap().dirty);
}

#[test]
fn unlock_wrong_passphrase_keeps_vault_locked_and_right_one_decrypts_all() {
    let passphrase = "correct horse battery";
    let (mut s, id1) = create_secret_state(passphrase);
    edit_secret(&mut s, id1, "API keys", "TOKEN=abc\n\n- staging");
    persist_clean(&mut s);

    let mut tx = Tx::default();
    s.new_secret_note(&mut tx);
    let id2 = s.selected_note.unwrap();
    edit_secret(&mut s, id2, "Second secret", "DB_PASSWORD=xyz");
    persist_clean(&mut s);

    assert!(s.lock_secrets());
    assert!(s.secret_key.is_none());
    assert!(s.note(id1).unwrap().locked);
    assert!(s.note(id2).unwrap().locked);

    s.selected_note = Some(id1);
    s.open_unlock_secret_dialog(id1);
    match &s.dialog {
        Some(Dialog::UnlockSecret {
            action: SecretAction::OpenNote(id),
            ..
        }) => assert_eq!(*id, id1),
        _ => panic!("expected unlock dialog"),
    }

    fill_unlock(&mut s, "wrong passphrase");
    s.submit_unlock_secret(&mut tx);
    match &s.dialog {
        Some(Dialog::UnlockSecret {
            action: SecretAction::OpenNote(id),
            passphrase,
            error,
        }) => {
            assert_eq!(*id, id1);
            assert!(
                passphrase.text.is_empty(),
                "passphrase cleared after failure"
            );
            assert!(
                error
                    .as_deref()
                    .unwrap()
                    .to_lowercase()
                    .contains("passphrase")
            );
        }
        _ => panic!("wrong passphrase should keep the unlock dialog open"),
    }
    assert!(s.secret_key.is_none());
    assert!(s.note(id1).unwrap().locked);
    assert!(s.note(id1).unwrap().title.text.is_empty());

    // Correct passphrase decrypts every secret note and opens the target.
    fill_unlock(&mut s, passphrase);
    s.submit_unlock_secret(&mut tx);
    assert!(s.dialog.is_none());
    assert!(s.secret_key.is_some());
    let first = s.note(id1).unwrap();
    let second = s.note(id2).unwrap();
    assert!(!first.locked && !second.locked);
    assert_eq!(first.title.text, "API keys");
    assert!(first.edit.text.contains("TOKEN=abc"));
    assert!(!first.snippet.is_empty());
    assert!(first.words > 0);
    assert_eq!(second.title.text, "Second secret");
    assert!(second.edit.text.contains("DB_PASSWORD=xyz"));
    assert_eq!(s.selected_note, Some(id1));

    // Lock again; New secret note asks for the passphrase and creates on success.
    persist_clean(&mut s);
    assert!(s.lock_secrets());
    s.new_secret_note(&mut tx);
    match &s.dialog {
        Some(Dialog::UnlockSecret {
            action: SecretAction::NewSecretNote,
            ..
        }) => {}
        _ => panic!("expected unlock dialog for a new secret note"),
    }
    fill_unlock(&mut s, passphrase);
    s.submit_unlock_secret(&mut tx);
    assert!(s.dialog.is_none());
    assert!(s.secret_key.is_some());
    let id3 = s.selected_note.unwrap();
    assert_ne!(id3, id1);
    assert_ne!(id3, id2);
    assert!(s.note(id3).unwrap().secret && !s.note(id3).unwrap().locked);
}

#[test]
fn malformed_secret_note_reports_damage_and_stays_locked() {
    let (mut s, id) = create_secret_state("correct horse battery");
    persist_clean(&mut s);
    assert!(s.lock_secrets());
    s.notes.iter_mut().find(|n| n.id == id).unwrap().secret_raw = "not-a-valid-envelope\n".into();
    s.open_unlock_secret_dialog(id);
    fill_unlock(&mut s, "correct horse battery");
    let mut tx = Tx::default();
    s.submit_unlock_secret(&mut tx);
    match &s.dialog {
        Some(Dialog::UnlockSecret { error, .. }) => {
            assert!(error.as_deref().unwrap().to_lowercase().contains("damaged"));
        }
        _ => panic!("malformed envelope should keep dialog open"),
    }
    assert!(s.secret_key.is_none());
    assert!(s.note(id).unwrap().locked);
}

#[test]
fn manual_save_prompts_before_creating_a_secret_note() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    s.auto_save = false;
    let selected = s.selected_note.unwrap();
    s.content_changed(selected);
    let before = s.notes.len();
    s.new_secret_note(&mut tx);
    assert_eq!(s.notes.len(), before);
    match &s.dialog {
        Some(Dialog::Unsaved {
            after: AfterUnsaved::NewSecretNote,
            ..
        }) => {}
        _ => panic!("expected unsaved prompt for a new secret note"),
    }
}

#[test]
fn boot_install_decrypts_secret_notes_when_unlocked_and_locks_them_otherwise() {
    use crate::storage::{Account, BootData, Settings};
    let key = crate::secret::create_key("boot passphrase").unwrap();
    let envelope =
        crate::secret::seal(&key, "Recovered title", "Recovered body\n\n- item").unwrap();
    let data = BootData {
        account: Account {
            login: "tester".into(),
            name: "Test Er".into(),
        },
        files: vec![FileData {
            path: "Secrets/0123456789abcdef.secret".into(),
            content: envelope.clone(),
            modified_ms: 1234,
        }],
        folders: vec!["Secrets".into()],
        branch: "main".into(),
        repo_dir: std::path::PathBuf::from("/tmp/open-notes-test"),
        settings: Settings::default(),
    };

    let mut unlocked = State::demo();
    unlocked.secret_key = Some(key);
    unlocked.install_boot(data.clone(), false);
    let note = unlocked.notes.iter().find(|n| n.secret).unwrap();
    assert!(!note.locked);
    assert_eq!(note.display_title(), "Recovered title");
    assert!(note.title.text == "Recovered title");
    assert!(note.edit.text.contains("Recovered body"));
    assert!(note.snippet.contains("Recovered body"));
    assert!(note.words > 0);
    assert!(!note.dirty);
    assert_eq!(note.secret_raw, envelope);
    assert!(unlocked.preview);

    let mut locked = State::demo();
    locked.install_boot(data, false);
    let note = locked.notes.iter().find(|n| n.secret).unwrap();
    assert!(note.locked);
    assert_eq!(note.display_title(), "Locked secret");
    assert!(note.title.text.is_empty());
    assert!(note.edit.text.is_empty());
    assert!(note.snippet.is_empty());
    assert_eq!(note.words, 0);
    assert!(!note.dirty);
}

#[test]
fn settings_save_tracks_revisions_and_failures() {
    use crate::storage::StorageError;
    let mut s = State::demo();
    let mut tx = Tx::default();

    s.settings_dirty = true;
    s.settings_rev = 3;
    s.inflight_settings_rev = Some(3);
    s.save_in_flight = true;
    s.saving = true;
    s.finish_save(Ok(()), &mut tx);
    assert!(!s.settings_dirty);
    assert!(!s.saving && !s.save_in_flight);

    // A newer toggle during the save stays dirty.
    s.settings_dirty = true;
    s.settings_rev = 4;
    s.inflight_settings_rev = Some(3);
    s.save_in_flight = true;
    s.saving = true;
    s.finish_save(Ok(()), &mut tx);
    assert!(s.settings_dirty);

    // A failed save keeps the setting dirty and surfaces the error.
    s.settings_dirty = true;
    s.settings_rev = 5;
    s.inflight_settings_rev = Some(5);
    s.save_in_flight = true;
    s.saving = true;
    s.finish_save(Err(StorageError::Other("offline".into())), &mut tx);
    assert!(s.settings_dirty);
    assert_eq!(s.save_error.as_deref(), Some("offline"));
}

#[test]
fn opening_notes_defaults_to_preview_and_new_notes_start_in_write_mode() {
    let mut s = State::demo();
    let mut tx = Tx::default();
    let selected = s.selected_note.unwrap();
    let other = s.notes.iter().find(|n| n.id != selected).unwrap().id;

    s.apply_select_note(other, &mut tx);
    assert_eq!(s.selected_note, Some(other));
    assert!(s.preview);

    s.apply_select_note(selected, &mut tx);
    assert!(s.preview);

    s.new_note(&mut tx);
    assert!(!s.preview);
}

#[test]
fn theme_preference_changes_and_marks_settings_dirty() {
    let mut s = State::demo();
    assert_eq!(s.theme, Theme::System);
    assert!(!s.settings_dirty());
    s.set_theme(Theme::Dark);
    assert_eq!(s.theme, Theme::Dark);
    assert!(s.settings_dirty());
    let rev = s.settings_rev;
    s.set_theme(Theme::Dark);
    assert_eq!(s.settings_rev, rev, "setting the same theme is a no-op");
    s.set_theme(Theme::Light);
    assert_eq!(s.theme, Theme::Light);
    assert_ne!(s.settings_rev, rev);
}

#[test]
fn every_theme_round_trips_its_setting_name() {
    for theme in Theme::ALL {
        assert_eq!(Theme::parse(theme.as_str()), Some(theme));
        assert!(!theme.name().is_empty());
        assert!(!theme.description().is_empty());
    }
}
