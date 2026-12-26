//! Left navigation: brand, repository sync control, search, the folder tree, and account footer.

use rune::{Align, Color, Cursor, El, ScrollSpec, Spring, Tx, col, el, row, text, text_input};

use crate::state::{Note, State};
use crate::theme::{
    CHECK, CHEVRON_DOWN, CHEVRON_RIGHT, FOLDER, FOLDER_OPEN, LOCK, NOTE, PENCIL, PLUS, REFRESH,
    SEARCH, TRASH, Theme, X, icon_path, palette, type_,
};
use crate::view::widgets::{
    brand_mark, folder_display, icon_button, icon_button_tinted, initials, shortcut, status_dot,
};

pub fn sidebar(s: &State, dark: bool) -> El {
    let p = palette(dark);
    let total = s.total_count();
    let account_name = s
        .account
        .as_ref()
        .map(|a| a.display_name().to_string())
        .unwrap_or_else(|| "GitHub".into());
    let login = s
        .account
        .as_ref()
        .map(|a| a.login.clone())
        .unwrap_or_default();

    let brand = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(brand_mark(p, 34.0))
        .child(
            col()
                .gap(1.0)
                .grow(1.0)
                .shrink()
                .child(
                    text("Open Notes")
                        .font(type_::BRAND)
                        .color(p.ink)
                        .truncate(),
                )
                .child(
                    text("MARKDOWN NOTEBOOK")
                        .font(type_::SECTION)
                        .color(p.ink_faint)
                        .truncate(),
                ),
        );

    let status_color = sync_color(s, &p);
    let status_text = s.sync_label();
    let repo_pill = row()
        .key("repo-pill")
        .role("button")
        .label("Sync with GitHub")
        .help(format!("Sync {}", s.repo_slug()))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
        .h(48.0)
        .px(11.0)
        .gap(10.0)
        .center_y()
        .radius(12.0)
        .fill(p.card)
        .border(1.0, p.line_soft)
        .hover_fill(p.ink.alpha(0.06))
        .press_fill(p.ink.alpha(0.10))
        .press_scale(0.99)
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(|s: &mut State, _tx: &mut Tx| s.sync_now())
        .child(status_dot(status_color, 8.0))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(2.0)
                .child(
                    text(crate::storage::REPO_NAME)
                        .font(type_::MONO)
                        .color(p.ink)
                        .truncate(),
                )
                .child(
                    text(status_text)
                        .font(type_::SMALL)
                        .color(p.ink_soft)
                        .truncate(),
                ),
        )
        .child(icon_path(REFRESH, 15.0, p.ink_faint));

    let search_inner = text_input(&s.search, type_::LABEL)
        .key("search-input")
        .label("Search notes")
        .placeholder("Search notes", p.ink_faint)
        .color(p.ink)
        .grow(1.0)
        .shrink()
        .h(32.0)
        .px(0.0)
        .align_y(Align::Center)
        .fill(Color::TRANSPARENT)
        .focus_ring(0.0, 0.0, Color::TRANSPARENT)
        .on_edit(|s: &mut State| &mut s.search)
        .on_input_change(|s: &mut State, _tx| s.selection_changed());
    let mut search_box = row()
        .key("search-box")
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(7.0)
        .center_y()
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line_soft)
        .child(icon_path(SEARCH, 15.0, p.ink_faint))
        .child(search_inner);
    if s.has_search() {
        search_box = search_box.child(
            el().key("search-clear")
                .role("button")
                .label("Clear search")
                .help("Clear search")
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .size(22.0, 22.0)
                .center()
                .radius(6.0)
                .hover_fill(p.ink.alpha(0.08))
                .focus_ring(2.0, 1.0, p.accent)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.search.replace_text("");
                    s.selection_changed();
                    tx.focus("search-input", true);
                })
                .child(icon_path(X, 13.0, p.ink_faint)),
        );
    }

    let new_button = row()
        .key("new-note")
        .role("button")
        .label("New note")
        .help(format!("New note ({})", shortcut("N")))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(38.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .radius(10.0)
        .fill(p.accent)
        .hover_fill(p.accent_hover)
        .press_fill(p.accent_press)
        .press_scale(0.985)
        .shadow(1.0, 6.0, p.accent.alpha(0.22))
        .focus_ring(2.0, 2.0, p.accent)
        .on_press(|s: &mut State, tx: &mut Tx| s.new_note(tx))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon_path(PLUS, 16.0, p.accent_ink))
                .child(
                    text("New note")
                        .font(type_::LABEL_STRONG)
                        .color(p.accent_ink),
                ),
        )
        .child(
            text(shortcut("N"))
                .font(type_::TINY)
                .color(p.accent_ink.alpha(0.72)),
        );
    let new_secret_button = row()
        .key("new-secret")
        .role("button")
        .label("New secret note")
        .help("New encrypted note")
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(38.0, 38.0)
        .center()
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.accent_soft)
        .press_fill(p.accent.alpha(0.22))
        .press_scale(0.985)
        .focus_ring(2.0, 2.0, p.accent)
        .on_press(|s: &mut State, tx: &mut Tx| s.new_secret_note(tx))
        .child(icon_path(LOCK, 16.0, p.accent));
    let compose_row = row()
        .key("compose-row")
        .w_full()
        .gap(7.0)
        .center_y()
        .child(new_button)
        .child(new_secret_button);

    let mut folder_actions = row().gap(2.0).center_y();
    if s.selected_folder.is_some() {
        folder_actions = folder_actions
            .child(icon_button(
                "rename-folder",
                PENCIL,
                "Rename folder",
                p,
                false,
                |s, _tx| s.open_rename_folder_dialog(),
            ))
            .child(icon_button_tinted(
                "delete-folder",
                TRASH,
                "Delete folder",
                p,
                p.ink_soft,
                p.danger_soft,
                |s, _tx| s.open_delete_folder_dialog(),
            ));
    }
    folder_actions = folder_actions.child(icon_button(
        "new-folder",
        PLUS,
        "New folder",
        p,
        false,
        |s, _tx| s.open_new_folder_dialog(),
    ));
    let folder_header = row()
        .w_full()
        .px(20.0)
        .pt(14.0)
        .pb(4.0)
        .center_y()
        .justify_between()
        .child(text("FOLDERS").font(type_::SECTION).color(p.ink_faint))
        .child(folder_actions);

    let mut tree = col().key("folder-tree").w_full().gap(1.0);
    let all_selected = s.selected_folder.is_none();
    let all_row = row()
        .key("folder-all")
        .role("button")
        .label(format!("All notes, {total} notes"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(if all_selected {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if all_selected {
            p.accent_soft
        } else {
            p.ink.alpha(0.05)
        })
        .press_fill(p.ink.alpha(0.09))
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(|s: &mut State, tx: &mut Tx| s.select_folder(None, tx))
        .child(icon_path(
            NOTE,
            15.0,
            if all_selected { p.accent } else { p.ink_soft },
        ))
        .child(
            text("All notes")
                .font(if all_selected {
                    type_::LABEL_STRONG
                } else {
                    type_::LABEL
                })
                .color(if all_selected { p.accent } else { p.ink_soft })
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(total.to_string())
                .font(type_::TINY)
                .color(if all_selected { p.accent } else { p.ink_faint }),
        );
    tree = tree.child(all_row);

    for (folder, depth, has_children) in s.visible_folders() {
        let folder_owned = folder.to_string();
        let selected = s.selected_folder.as_deref() == Some(folder);
        let collapsed = s.collapsed.contains(folder);
        let name = folder.rsplit('/').next().unwrap_or(folder).to_string();
        let count = s.folder_count(folder);
        let indent = 8.0 + depth as f32 * 14.0;
        let fg = if selected { p.accent } else { p.ink_soft };
        let row_fill = if selected {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        };

        let chevron: El = if has_children {
            let f = folder_owned.clone();
            let glyph = if collapsed {
                CHEVRON_RIGHT
            } else {
                CHEVRON_DOWN
            };
            el().key(format!("collapse-{folder}"))
                .role("button")
                .label(if collapsed {
                    format!("Expand {name}")
                } else {
                    format!("Collapse {name}")
                })
                .cursor(Cursor::Pointer)
                .size(18.0, 18.0)
                .center()
                .radius(5.0)
                .hover_fill(p.ink.alpha(0.08))
                .on_press(move |s: &mut State| s.toggle_collapsed(&f))
                .child(icon_path(glyph, 12.0, p.ink_faint))
        } else {
            el().size(18.0, 18.0)
        };

        let f = folder_owned.clone();
        let folder_row = row()
            .key(format!("folder-{folder}"))
            .role("button")
            .label(format!("{name}, {count} notes"))
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .w_full()
            .h(32.0)
            .pl(indent)
            .pr(8.0)
            .gap(5.0)
            .center_y()
            .radius(8.0)
            .fill(row_fill)
            .hover_fill(if selected {
                p.accent_soft
            } else {
                p.ink.alpha(0.05)
            })
            .press_fill(p.ink.alpha(0.09))
            .focus_ring(2.0, 1.0, p.accent)
            .on_press(move |s: &mut State, tx: &mut Tx| s.select_folder(Some(f.clone()), tx))
            .child(chevron)
            .child(icon_path(
                if selected || (has_children && !collapsed) {
                    FOLDER_OPEN
                } else {
                    FOLDER
                },
                15.0,
                fg,
            ))
            .child(
                text(name)
                    .font(if selected {
                        type_::LABEL_STRONG
                    } else {
                        type_::LABEL
                    })
                    .color(fg)
                    .grow(1.0)
                    .shrink()
                    .truncate(),
            )
            .child(
                text(if count == 0 {
                    String::new()
                } else {
                    count.to_string()
                })
                .font(type_::TINY)
                .color(if selected { p.accent } else { p.ink_faint }),
            );
        tree = tree.child(folder_row);
    }

    let visible = s.visible_notes();
    let query = s.search.text.trim().to_string();
    let searching = !query.is_empty();
    let mut notes_section = col().w_full().pt(12.0).gap(2.0).child(
        row()
            .w_full()
            .px(10.0)
            .pb(4.0)
            .gap(8.0)
            .center_y()
            .child(text("NOTES").font(type_::SECTION).color(p.ink_faint))
            .child(el().grow(1.0))
            .child(
                text(visible.len().to_string())
                    .font(type_::TINY)
                    .color(p.ink_faint),
            ),
    );
    if visible.is_empty() {
        let message = if searching {
            format!("No notes match “{query}”.")
        } else if s.notes.is_empty() {
            "No notes yet. Press New note to start writing.".to_string()
        } else {
            "No notes in this folder.".to_string()
        };
        notes_section = notes_section.child(
            text(message)
                .font(type_::SMALL)
                .color(p.ink_faint)
                .w_full()
                .px(10.0)
                .py(8.0)
                .wrap(),
        );
    } else {
        for note in &visible {
            let selected = s.selected_note == Some(note.id);
            let show_folder = s.selected_folder.is_none() && !note.folder.is_empty();
            notes_section = notes_section.child(sidebar_note_row(note, selected, show_folder, &p));
        }
    }

    let scroll = col()
        .key("sidebar-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .px(10.0)
        .pt(2.0)
        .pb(8.0)
        .child(tree)
        .child(notes_section);

    let knob = el()
        .key("auto-save-knob")
        .absolute(if s.auto_save { 16.0 } else { 2.0 }, 2.0)
        .size(16.0, 16.0)
        .radius(8.0)
        .fill(Color::WHITE)
        .shadow(1.0, 2.0, p.shadow);
    let switch = el()
        .key("auto-save-switch")
        .role("switch")
        .label("Auto-save")
        .help("Save changes to GitHub automatically after edits")
        .checked(s.auto_save)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(34.0, 20.0)
        .radius(10.0)
        .fill(if s.auto_save {
            p.accent
        } else {
            p.ink.alpha(0.22)
        })
        .motion(Spring::new(0.32, 0.72))
        .press_scale(0.95)
        .focus_ring(2.0, 2.0, p.accent)
        .on_press(|s: &mut State, _tx: &mut Tx| s.toggle_auto_save())
        .child(knob);
    let auto_row = row()
        .key("auto-save-row")
        .w_full()
        .px(16.0)
        .py(9.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line_soft)
        .child(
            col()
                .gap(1.0)
                .child(text("Auto-save").font(type_::LABEL_STRONG).color(p.ink))
                .child(
                    text(if s.auto_save {
                        "Save after edits"
                    } else {
                        "Manual save"
                    })
                    .font(type_::TINY)
                    .color(p.ink_faint),
                ),
        )
        .child(switch);

    let theme_knob = el()
        .key("theme-knob")
        .absolute(if dark { 16.0 } else { 2.0 }, 2.0)
        .size(16.0, 16.0)
        .radius(8.0)
        .fill(Color::WHITE)
        .shadow(1.0, 2.0, p.shadow);
    let theme_switch = el()
        .key("theme-switch")
        .role("switch")
        .label("Dark mode")
        .help("Switch between light and dark mode")
        .checked(dark)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(34.0, 20.0)
        .radius(10.0)
        .fill(if dark { p.accent } else { p.ink.alpha(0.22) })
        .motion(Spring::new(0.32, 0.72))
        .press_scale(0.95)
        .focus_ring(2.0, 2.0, p.accent)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let next = if dark { Theme::Light } else { Theme::Dark };
            s.set_theme(next);
            tx.set_color_scheme(next.color_scheme());
        })
        .child(theme_knob);
    let theme_status = match s.theme {
        Theme::System => {
            if dark {
                "System · Dark"
            } else {
                "System · Light"
            }
        }
        Theme::Dark => "Dark theme",
        Theme::Light => "Light theme",
    };
    let theme_row = row()
        .key("theme-row")
        .w_full()
        .px(16.0)
        .py(9.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line_soft)
        .child(
            col()
                .gap(1.0)
                .child(text("Dark mode").font(type_::LABEL_STRONG).color(p.ink))
                .child(text(theme_status).font(type_::TINY).color(p.ink_faint)),
        )
        .child(theme_switch);

    let footer = row()
        .key("account-footer")
        .w_full()
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .center_y()
        .child(
            el().size(32.0, 32.0)
                .radius(16.0)
                .fill(p.ink)
                .center()
                .child(
                    text(initials(&account_name))
                        .font(type_::TINY)
                        .color(p.sheet),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(1.0)
                .child(
                    text(account_name)
                        .font(type_::LABEL_STRONG)
                        .color(p.ink)
                        .truncate(),
                )
                .child(
                    text(if login.is_empty() {
                        "Not connected".to_string()
                    } else {
                        format!("@{login}")
                    })
                    .font(type_::SMALL)
                    .color(p.ink_faint)
                    .truncate(),
                ),
        )
        .child(
            el().size(24.0, 24.0)
                .radius(12.0)
                .fill(p.ok.alpha(0.14))
                .center()
                .help("Connected to GitHub")
                .child(icon_path(CHECK, 13.0, p.ok)),
        );

    col()
        .key("sidebar")
        .w(300.0)
        .h_full()
        .min_h(0.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .child(
            col()
                .w_full()
                .px(16.0)
                .pt(18.0)
                .gap(12.0)
                .child(brand)
                .child(repo_pill)
                .child(search_box)
                .child(compose_row),
        )
        .child(folder_header)
        .child(scroll)
        .child(theme_row)
        .child(auto_row)
        .child(footer)
}

fn sidebar_note_row(
    note: &Note,
    selected: bool,
    show_folder: bool,
    p: &crate::theme::Palette,
) -> El {
    let id = note.id;
    let title = note.display_title();
    let icon = if note.secret { LOCK } else { NOTE };
    let icon_color = if note.secret {
        if selected { p.accent } else { p.ink_soft }
    } else {
        p.ink_faint
    };
    let mut card = col()
        .key(format!("note-{id}"))
        .role("button")
        .label(format!("{title}, note"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(3.0)
        .radius(9.0)
        .fill(if selected { p.card } else { Color::TRANSPARENT })
        .hover_fill(if selected { p.card } else { p.ink.alpha(0.05) })
        .press_fill(p.ink.alpha(0.09))
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(move |s: &mut State, tx: &mut Tx| s.select_note(id, tx))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(icon_path(icon, 13.0, icon_color))
                .child(
                    text(title)
                        .font(type_::LABEL_STRONG)
                        .color(p.ink)
                        .grow(1.0)
                        .shrink()
                        .truncate(),
                ),
        );
    if selected {
        card = card.border_sides([0.0, 0.0, 0.0, 2.5], p.accent);
    }
    if show_folder {
        card = card.child(
            row()
                .w_full()
                .gap(5.0)
                .center_y()
                .child(icon_path(FOLDER, 11.0, p.ink_faint))
                .child(
                    text(folder_display(&note.folder))
                        .font(type_::TINY)
                        .color(p.ink_faint)
                        .truncate(),
                ),
        );
    }
    card
}

fn sync_color(s: &State, p: &crate::theme::Palette) -> Color {
    if s.save_error.is_some() || s.sync_error.is_some() {
        p.danger
    } else if s.syncing || s.saving {
        p.accent
    } else if s.dirty {
        p.warn
    } else {
        p.ok
    }
}

/// Hash everything the sidebar renders so typing or moving the caret in the editor can reuse
/// the cached folder tree, search box, sync pill, and footer without rebuilding them.
pub fn sidebar_version(s: &State, dark: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dark.hash(&mut h);
    s.account
        .as_ref()
        .map(|a| (a.login.as_str(), a.name.as_str()))
        .hash(&mut h);
    s.syncing.hash(&mut h);
    s.saving.hash(&mut h);
    s.save_error.is_some().hash(&mut h);
    s.sync_error.is_some().hash(&mut h);
    s.dirty.hash(&mut h);
    s.settings_dirty().hash(&mut h);
    s.auto_save.hash(&mut h);
    s.theme.hash(&mut h);
    s.search.text.hash(&mut h);
    let searching = s.has_search();
    searching.hash(&mut h);
    s.selected_folder.hash(&mut h);
    s.selected_note.hash(&mut h);
    s.collapsed.hash(&mut h);
    s.folders.hash(&mut h);
    s.notes.len().hash(&mut h);
    for note in &s.notes {
        note.id.hash(&mut h);
        note.folder.hash(&mut h);
        note.secret.hash(&mut h);
        note.locked.hash(&mut h);
        note.title.text.hash(&mut h);
        note.updated_ms.hash(&mut h);
        if searching {
            note.rev.hash(&mut h);
        }
    }
    h.finish()
}
