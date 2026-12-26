//! Focus-trapped modal dialogs: new/rename folder, delete confirmation, move note, and links.

use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, row, text, text_input};

use crate::state::{AfterUnsaved, Dialog, State};
use crate::theme::Palette;
use crate::theme::{
    ALERT, CHECK, FOLDER, LOCK, NOTE, PALETTE, PENCIL, TRASH, Theme, icon_path, palette_for, type_,
};
use crate::view::widgets::{danger_button, dialog_input_style, ghost_button, primary_button};

const INPUT: TextStyle = TextStyle::new(13.0, 400.0).lh(20.0);

pub fn dialog(s: &State, p: Palette, dark: bool) -> El {
    let Some(d) = &s.dialog else {
        return el();
    };
    let card = match d {
        Dialog::NewFolder {
            parent,
            name,
            error,
        } => new_folder(parent, name, error.as_deref(), p),
        Dialog::RenameFolder {
            folder,
            name,
            error,
        } => rename_folder(folder, name, error.as_deref(), p),
        Dialog::DeleteFolder { folder, count } => delete_folder(folder, *count, p),
        Dialog::DeleteNote { title, .. } => delete_note(title, p),
        Dialog::MoveNote { note_id } => move_note(s, *note_id, p),
        Dialog::Link { url, error } => link(s, url, error.as_deref(), p),
        Dialog::Unsaved {
            after,
            saving,
            error,
        } => unsaved(after, *saving, error.as_deref(), p),
        Dialog::UnlockSecret {
            passphrase, error, ..
        } => unlock_secret(passphrase, error.as_deref(), p),
        Dialog::CreateSecretPassphrase {
            passphrase,
            confirm,
            error,
            ..
        } => create_secret_passphrase(passphrase, confirm, error.as_deref(), p),
        Dialog::Appearance => appearance(s, p),
    };
    el().key("dialog-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: if dark { 0.55 } else { 0.32 },
        })
        .child(card)
}

fn card(key: &'static str, p: Palette) -> El {
    card_sized(key, 440.0, p)
}

fn card_sized(key: &'static str, width: f32, p: Palette) -> El {
    col()
        .key(key)
        .role("dialog")
        .w(width)
        .padding(24.0)
        .gap(14.0)
        .radius(18.0)
        .fill(p.sheet)
        .border(1.0, p.line)
        .shadow(16.0, 44.0, p.shadow)
        .modal_tx(true, |s: &mut State, tx: &mut rune::Tx| s.close_dialog(tx))
        .on_escape(|s: &mut State, tx: &mut rune::Tx| s.close_dialog(tx))
}

fn header(
    icon: &'static str,
    title: &str,
    subtitle: Option<String>,
    danger: bool,
    p: Palette,
) -> El {
    let icon_bg = if danger { p.danger_soft } else { p.accent_soft };
    let icon_fg = if danger { p.danger } else { p.accent };
    let text_col = col().grow(1.0).shrink().gap(3.0).child(
        text(title.to_string())
            .font(type_::DIALOG_TITLE)
            .color(p.ink),
    );
    let text_col = if let Some(sub) = subtitle {
        text_col.child(
            text(sub)
                .font(type_::SMALL)
                .color(p.ink_soft)
                .w_full()
                .wrap(),
        )
    } else {
        text_col
    };
    row()
        .w_full()
        .gap(12.0)
        .items_start()
        .child(
            el().size(36.0, 36.0)
                .radius(10.0)
                .fill(icon_bg)
                .center()
                .child(icon_path(icon, 17.0, icon_fg)),
        )
        .child(text_col)
}

fn error_line(error: Option<&str>, p: Palette) -> Option<El> {
    error.map(|err| {
        text(err.to_string())
            .key("dialog-error")
            .role("alert")
            .font(type_::SMALL)
            .color(p.danger)
            .w_full()
            .wrap()
    })
}

fn footer(cancel: El, actions: Vec<El>, p: Palette) -> El {
    let mut right = row().gap(8.0);
    for a in actions {
        right = right.child(a);
    }
    row()
        .w_full()
        .pt(4.0)
        .justify_between()
        .center_y()
        .child(cancel)
        .child(right)
        .focus_ring(0.0, 0.0, p.accent)
}

fn cancel_button(p: Palette) -> El {
    ghost_button("dialog-cancel", "Cancel", p, |s, tx| s.close_dialog(tx))
}

fn new_folder(parent: &str, name: &rune::TextEdit, error: Option<&str>, p: Palette) -> El {
    let mut c = card("dialog-new-folder", p).child(header(
        FOLDER,
        "New folder",
        Some(format!(
            "It will be created inside {}.",
            if parent.is_empty() {
                "Notes".to_string()
            } else {
                parent.to_string()
            }
        )),
        false,
        p,
    ));
    c = c.child(dialog_input_style(
        text_input(name, INPUT)
            .key("dialog-input")
            .label("Folder name")
            .placeholder("e.g. Reading, Projects, Journal", p.ink_faint)
            .autofocus()
            .select_all_on_focus(true)
            .w_full()
            .on_edit_opt(|s: &mut State| match s.dialog.as_mut() {
                Some(Dialog::NewFolder { name, .. }) => Some(name),
                _ => None,
            })
            .on_submit(|s: &mut State, tx: &mut rune::Tx| {
                s.submit_new_folder();
                if s.dialog.is_none() {
                    tx.focus("note-editor", false);
                }
            }),
        p,
    ));
    if let Some(err) = error_line(error, p) {
        c = c.child(err);
    }
    c.child(footer(
        cancel_button(p),
        vec![primary_button(
            "dialog-submit",
            "Create folder",
            p,
            |s: &mut State, tx: &mut rune::Tx| {
                s.submit_new_folder();
                if s.dialog.is_none() {
                    tx.focus("note-editor", false);
                }
            },
        )],
        p,
    ))
}

fn rename_folder(folder: &str, name: &rune::TextEdit, error: Option<&str>, p: Palette) -> El {
    let mut c = card("dialog-rename-folder", p).child(header(
        PENCIL,
        "Rename folder",
        Some(format!("Notes inside {} move with it.", folder)),
        false,
        p,
    ));
    c = c.child(dialog_input_style(
        text_input(name, INPUT)
            .key("dialog-input")
            .label("Folder name")
            .placeholder("Folder name", p.ink_faint)
            .autofocus()
            .select_all_on_focus(true)
            .w_full()
            .on_edit_opt(|s: &mut State| match s.dialog.as_mut() {
                Some(Dialog::RenameFolder { name, .. }) => Some(name),
                _ => None,
            })
            .on_submit(|s: &mut State, tx: &mut rune::Tx| {
                s.submit_rename_folder();
                if s.dialog.is_none() {
                    tx.focus("note-editor", false);
                }
            }),
        p,
    ));
    if let Some(err) = error_line(error, p) {
        c = c.child(err);
    }
    c.child(footer(
        cancel_button(p),
        vec![primary_button(
            "dialog-submit",
            "Rename",
            p,
            |s: &mut State, tx: &mut rune::Tx| {
                s.submit_rename_folder();
                if s.dialog.is_none() {
                    tx.focus("note-editor", false);
                }
            },
        )],
        p,
    ))
}

fn delete_folder(folder: &str, count: usize, p: Palette) -> El {
    let name = folder.rsplit('/').next().unwrap_or(folder);
    let body = if count == 0 {
        format!("The empty folder “{name}” will be removed from open-notes on your next save.")
    } else {
        format!(
            "“{name}” and its {} note{} will be removed from open-notes on your next save. Git history keeps a copy if you change your mind.",
            count,
            if count == 1 { "" } else { "s" }
        )
    };
    card("dialog-delete-folder", p)
        .child(header(TRASH, "Delete folder?", Some(body), true, p))
        .child(footer(
            cancel_button(p).autofocus(),
            vec![danger_button(
                "dialog-submit",
                "Delete folder",
                p,
                |s: &mut State, tx: &mut rune::Tx| {
                    s.delete_folder_now(tx);
                    tx.focus("note-editor", false);
                },
            )],
            p,
        ))
}

fn delete_note(title: &str, p: Palette) -> El {
    let body = format!(
        "“{title}” will be removed from open-notes on your next save. Git history keeps a copy if you change your mind."
    );
    card("dialog-delete-note", p)
        .child(header(TRASH, "Delete note?", Some(body), true, p))
        .child(footer(
            cancel_button(p).autofocus(),
            vec![danger_button(
                "dialog-submit",
                "Delete note",
                p,
                |s: &mut State, tx: &mut rune::Tx| {
                    s.delete_note_now(tx);
                    tx.focus("note-editor", false);
                },
            )],
            p,
        ))
}

fn move_note(s: &State, note_id: u64, p: Palette) -> El {
    let note = s.note(note_id);
    let current = note.map(|n| n.folder.clone()).unwrap_or_default();
    let title = note
        .map(|n| n.display_title())
        .unwrap_or_else(|| "Note".into());
    let rows = 1 + s.folders.len();
    let list_h = (rows as f32 * 36.0 + 4.0).min(280.0);

    let mut list = col().key("move-list").w_full().gap(2.0).child(move_row(
        String::new(),
        "Notes (top level)".into(),
        0,
        current.is_empty(),
        note_id,
        p,
    ));
    for folder in &s.folders {
        let depth = folder.matches('/').count();
        let label = folder.rsplit('/').next().unwrap_or(folder).to_string();
        list = list.child(move_row(
            folder.clone(),
            label,
            depth,
            current == *folder,
            note_id,
            p,
        ));
    }
    let scroll = col()
        .key("move-scroll")
        .w_full()
        .h(list_h)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(list);

    card("dialog-move-note", p)
        .child(header(
            FOLDER,
            "Move note",
            Some(format!("Choose a folder for “{title}”.")),
            false,
            p,
        ))
        .child(scroll)
        .child(footer(cancel_button(p), Vec::new(), p))
}

fn move_row(
    folder: String,
    label: String,
    depth: usize,
    selected: bool,
    note_id: u64,
    p: Palette,
) -> El {
    let target = folder.clone();
    row()
        .key(format!("move-to-{folder}"))
        .role("button")
        .label(format!("Move to {label}"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
        .h(34.0)
        .pl(10.0 + depth as f32 * 14.0)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(if selected {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if selected {
            p.accent_soft
        } else {
            p.ink.alpha(0.05)
        })
        .press_fill(p.ink.alpha(0.09))
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            let was = s.dialog.is_some();
            s.move_note_to(note_id, target.clone());
            if was && s.dialog.is_none() {
                tx.focus("note-editor", false);
            }
        })
        .child(icon_path(
            if folder.is_empty() { NOTE } else { FOLDER },
            15.0,
            if selected { p.accent } else { p.ink_soft },
        ))
        .child(
            text(label)
                .font(if selected {
                    type_::LABEL_STRONG
                } else {
                    type_::LABEL
                })
                .color(if selected { p.accent } else { p.ink })
                .grow(1.0)
                .shrink()
                .truncate(),
        )
        .child(if selected {
            icon_path(CHECK, 14.0, p.accent)
        } else {
            el().size(14.0, 14.0)
        })
}

fn link(s: &State, url: &rune::TextEdit, error: Option<&str>, p: Palette) -> El {
    let has_link = s.selected().and_then(|n| n.edit.active_link()).is_some();
    let mut c = card("dialog-link", p).child(header(
        crate::theme::LINK,
        if has_link { "Edit link" } else { "Add link" },
        Some("The link applies to the selected text. Leave the address without https:// and it will be added.".into()),
        false,
        p,
    ));
    c = c.child(dialog_input_style(
        text_input(url, INPUT)
            .key("dialog-input")
            .label("Link address")
            .placeholder("https://example.com", p.ink_faint)
            .autofocus()
            .select_all_on_focus(true)
            .w_full()
            .on_edit_opt(|s: &mut State| match s.dialog.as_mut() {
                Some(Dialog::Link { url, .. }) => Some(url),
                _ => None,
            })
            .on_submit(|s: &mut State, tx: &mut rune::Tx| {
                s.submit_link();
                if s.dialog.is_none() {
                    tx.focus("note-editor", false);
                }
            }),
        p,
    ));
    if let Some(err) = error_line(error, p) {
        c = c.child(err);
    }
    let left: El = if has_link {
        ghost_button(
            "dialog-remove-link",
            "Remove link",
            p,
            |s: &mut State, tx: &mut rune::Tx| {
                s.remove_link();
                tx.focus("note-editor", false);
            },
        )
    } else {
        el().w(1.0)
    };
    c.child(footer(
        left,
        vec![
            cancel_button(p),
            primary_button(
                "dialog-submit",
                if has_link { "Update link" } else { "Add link" },
                p,
                |s: &mut State, tx: &mut rune::Tx| {
                    s.submit_link();
                    if s.dialog.is_none() {
                        tx.focus("note-editor", false);
                    }
                },
            ),
        ],
        p,
    ))
}

fn unlock_secret(passphrase: &rune::TextEdit, error: Option<&str>, p: Palette) -> El {
    let mut c = card("dialog-unlock-secret", p).child(header(
        LOCK,
        "Unlock secret notes",
        Some(
            "Enter your passphrase to decrypt your secret notes for this session. It stays encrypted on disk and GitHub."
                .into(),
        ),
        false,
        p,
    ));
    c = c.child(dialog_input_style(
        text_input(passphrase, INPUT)
            .key("secret-passphrase")
            .label("Passphrase")
            .placeholder("Passphrase", p.ink_faint)
            .secure()
            .single_line()
            .autofocus()
            .w_full()
            .on_edit_opt(|s: &mut State| match s.dialog.as_mut() {
                Some(Dialog::UnlockSecret { passphrase, .. }) => Some(passphrase),
                _ => None,
            })
            .on_submit(|s: &mut State, tx: &mut rune::Tx| s.submit_unlock_secret(tx)),
        p,
    ));
    if let Some(err) = error_line(error, p) {
        c = c.child(err);
    }
    c.child(footer(
        cancel_button(p),
        vec![primary_button(
            "dialog-submit",
            "Unlock",
            p,
            |s: &mut State, tx: &mut rune::Tx| s.submit_unlock_secret(tx),
        )],
        p,
    ))
}

fn create_secret_passphrase(
    passphrase: &rune::TextEdit,
    confirm: &rune::TextEdit,
    error: Option<&str>,
    p: Palette,
) -> El {
    let mut c = card("dialog-create-secret-passphrase", p).child(header(
        LOCK,
        "Create passphrase",
        Some(
            "AES-256 encryption protects your secret notes with this passphrase. It is never saved to disk or GitHub, and there is no recovery if you forget it."
                .into(),
        ),
        false,
        p,
    ));
    c = c
        .child(dialog_input_style(
            text_input(passphrase, INPUT)
                .key("secret-passphrase")
                .label("Passphrase")
                .placeholder("At least 8 characters", p.ink_faint)
                .secure()
                .single_line()
                .autofocus()
                .select_all_on_focus(true)
                .w_full()
                .on_edit_opt(|s: &mut State| match s.dialog.as_mut() {
                    Some(Dialog::CreateSecretPassphrase { passphrase, .. }) => Some(passphrase),
                    _ => None,
                })
                .on_submit(|s: &mut State, tx: &mut rune::Tx| {
                    s.submit_create_secret_passphrase(tx)
                }),
            p,
        ))
        .child(dialog_input_style(
            text_input(confirm, INPUT)
                .key("secret-confirm")
                .label("Confirm passphrase")
                .placeholder("Repeat passphrase", p.ink_faint)
                .secure()
                .single_line()
                .select_all_on_focus(true)
                .w_full()
                .on_edit_opt(|s: &mut State| match s.dialog.as_mut() {
                    Some(Dialog::CreateSecretPassphrase { confirm, .. }) => Some(confirm),
                    _ => None,
                })
                .on_submit(|s: &mut State, tx: &mut rune::Tx| {
                    s.submit_create_secret_passphrase(tx)
                }),
            p,
        ));
    if let Some(err) = error_line(error, p) {
        c = c.child(err);
    }
    c.child(footer(
        cancel_button(p),
        vec![primary_button(
            "dialog-submit",
            "Create passphrase",
            p,
            |s: &mut State, tx: &mut rune::Tx| s.submit_create_secret_passphrase(tx),
        )],
        p,
    ))
}

fn appearance(s: &State, p: Palette) -> El {
    let mut grid = col().w_full().gap(10.0);
    for chunk in Theme::ALL.chunks(3) {
        let mut grid_row = row().w_full().gap(10.0).items_start();
        for &theme in chunk {
            grid_row = grid_row.child(theme_card(theme, s.theme == theme, p));
        }
        grid = grid.child(grid_row);
    }
    card_sized("dialog-appearance", 720.0, p)
        .child(header(
            PALETTE,
            "Appearance",
            Some(
                "Choose the colours for every surface. Your pick is saved with your notes.".into(),
            ),
            false,
            p,
        ))
        .child(grid)
        .child(footer(
            el(),
            vec![primary_button("dialog-submit", "Done", p, |s, tx| {
                s.close_dialog(tx)
            })],
            p,
        ))
}

fn theme_card(theme: Theme, selected: bool, p: Palette) -> El {
    let name = theme.name();
    let description = theme.description();
    let mut name_row = row().w_full().gap(6.0).center_y().child(
        text(name)
            .font(type_::LABEL_STRONG)
            .color(p.ink)
            .grow(1.0)
            .truncate(),
    );
    if selected {
        name_row = name_row.child(
            el().size(18.0, 18.0)
                .radius(9.0)
                .fill(p.accent)
                .center()
                .child(icon_path(CHECK, 11.0, p.accent_ink)),
        );
    }
    col()
        .key(format!("theme-{}", theme.as_str()))
        .role("button")
        .label(format!("{name} theme"))
        .help(description)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(7.0)
        .padding(10.0)
        .radius(12.0)
        .fill(p.sheet)
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected { p.accent } else { p.line },
        )
        .hover_fill(p.ink.alpha(0.035))
        .press_fill(p.ink.alpha(0.08))
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            s.set_theme(theme);
            tx.set_color_scheme(theme.color_scheme());
        })
        .child(theme_preview(theme))
        .child(name_row)
        .child(
            text(description)
                .font(type_::TINY)
                .color(p.ink_soft)
                .w_full()
                .wrap(),
        )
}

fn theme_preview(theme: Theme) -> El {
    if theme == Theme::System {
        row()
            .w_full()
            .h(66.0)
            .radius(8.0)
            .clip_rounded(8.0)
            .child(theme_pane(Theme::Light))
            .child(theme_pane(Theme::Dark))
    } else {
        col()
            .w_full()
            .h(66.0)
            .radius(8.0)
            .clip_rounded(8.0)
            .child(theme_pane(theme))
    }
}

fn theme_pane(theme: Theme) -> El {
    let tp = palette_for(theme, false);
    row()
        .grow(1.0)
        .h_full()
        .fill(tp.bg)
        .child(
            col()
                .w(27.0)
                .h_full()
                .fill(tp.sidebar)
                .padding(5.0)
                .gap(4.0)
                .child(
                    el().w_full()
                        .h(4.0)
                        .radius(2.0)
                        .fill(tp.ink_faint.alpha(0.45)),
                )
                .child(
                    el().w(15.0)
                        .h(4.0)
                        .radius(2.0)
                        .fill(tp.ink_faint.alpha(0.30)),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .h_full()
                .fill(tp.sheet)
                .padding(7.0)
                .gap(4.0)
                .child(el().w(44.0).h(5.0).radius(2.5).fill(tp.ink))
                .child(
                    el().w(52.0)
                        .h(4.0)
                        .radius(2.0)
                        .fill(tp.ink_faint.alpha(0.65)),
                )
                .child(
                    el().w(36.0)
                        .h(4.0)
                        .radius(2.0)
                        .fill(tp.ink_faint.alpha(0.45)),
                )
                .child(el().w(26.0).h(8.0).radius(4.0).fill(tp.accent)),
        )
}

fn action_verb(after: &AfterUnsaved) -> &'static str {
    match after {
        AfterUnsaved::SelectNote(_) => "opening another note",
        AfterUnsaved::SelectFolder(_) => "switching folders",
        AfterUnsaved::NewNote => "creating a new note",
        AfterUnsaved::NewSecretNote => "creating a new secret note",
        AfterUnsaved::CloseWindow => "closing the window",
        AfterUnsaved::Quit => "quitting",
    }
}

fn unsaved(after: &AfterUnsaved, saving: bool, error: Option<&str>, p: Palette) -> El {
    let subtitle = if saving {
        "Saving your changes to GitHub…".to_string()
    } else {
        format!(
            "You have unsaved changes. Save them before {}.",
            action_verb(after)
        )
    };
    let mut c =
        card("dialog-unsaved", p).child(header(ALERT, "Unsaved changes", Some(subtitle), false, p));
    if let Some(err) = error_line(error, p) {
        c = c.child(err);
    }
    if saving {
        return c.child(
            row().w_full().pt(4.0).justify_end().child(
                row()
                    .key("unsaved-saving")
                    .h(36.0)
                    .px(14.0)
                    .center_y()
                    .radius(10.0)
                    .fill(p.accent.alpha(0.55))
                    .child(
                        text("Saving…")
                            .font(type_::LABEL_STRONG)
                            .color(p.accent_ink),
                    ),
            ),
        );
    }
    let cancel = ghost_button(
        "unsaved-cancel",
        "Cancel",
        p,
        |s: &mut State, tx: &mut rune::Tx| s.close_dialog(tx),
    );
    let save_label = match after {
        AfterUnsaved::SelectNote(_) => "Save & open",
        AfterUnsaved::SelectFolder(_) => "Save & switch",
        AfterUnsaved::NewNote => "Save & create",
        AfterUnsaved::NewSecretNote => "Save & create",
        AfterUnsaved::CloseWindow => "Save & close",
        AfterUnsaved::Quit => "Save & quit",
    };
    let save = primary_button(
        "unsaved-save",
        save_label,
        p,
        |s: &mut State, tx: &mut rune::Tx| s.unsaved_save(tx),
    );
    let mut right = row().gap(8.0).center_y();
    if matches!(after, AfterUnsaved::CloseWindow | AfterUnsaved::Quit) {
        let label = if matches!(after, AfterUnsaved::Quit) {
            "Discard & quit"
        } else {
            "Discard & close"
        };
        right = right.child(discard_button(label, p));
    }
    right = right.child(save);
    c.child(
        row()
            .w_full()
            .pt(4.0)
            .justify_between()
            .center_y()
            .child(cancel)
            .child(right),
    )
}

fn discard_button(label: &'static str, p: Palette) -> El {
    row()
        .key("unsaved-discard")
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(36.0)
        .px(14.0)
        .center_y()
        .radius(10.0)
        .fill(Color::TRANSPARENT)
        .border(1.0, p.danger.alpha(0.35))
        .hover_fill(p.danger_soft)
        .press_fill(p.danger.alpha(0.18))
        .press_scale(0.975)
        .focus_ring(2.0, 2.0, p.accent)
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.unsaved_discard(tx))
        .child(text(label).font(type_::LABEL_STRONG).color(p.danger))
}
