//! Middle column: the note list for the current folder and search, with local folder actions.

use rune::{Align, Color, Cursor, El, ScrollSpec, Tx, col, el, row, text};

use crate::state::{Note, State};
use crate::theme::{FOLDER, LOCK, PENCIL, PLUS, SEARCH, TRASH, icon_path, palette, type_};
use crate::view::widgets::{
    centered_note_icon, folder_display, icon_button, icon_button_tinted, primary_button,
    relative_time, secondary_button, shortcut,
};

/// Version for the memoized notes column. While typing in the body (and not searching) the
/// note's title, snippet, folder and updated time stay the same, so the list is reused.
pub fn notes_column_version(s: &State, dark: bool, now: i64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dark.hash(&mut h);
    s.selected_folder.hash(&mut h);
    s.search.text.hash(&mut h);
    s.selected_note.hash(&mut h);
    let searching = s.has_search();
    searching.hash(&mut h);
    s.notes.len().hash(&mut h);
    for note in &s.notes {
        note.id.hash(&mut h);
        note.folder.hash(&mut h);
        note.secret.hash(&mut h);
        note.locked.hash(&mut h);
        note.title.text.hash(&mut h);
        note.snippet.hash(&mut h);
        note.updated_ms.hash(&mut h);
        relative_time(note.updated_ms, now).hash(&mut h);
        if searching {
            note.rev.hash(&mut h);
        }
    }
    h.finish()
}

pub fn notes_column(s: &State, dark: bool, now: i64) -> El {
    let p = palette(dark);
    let visible = s.visible_notes();
    let query = s.search.text.trim().to_string();
    let searching = !query.is_empty();
    let selected_folder = s.selected_folder.clone();
    let title = match &selected_folder {
        None => {
            if searching {
                "Search".to_string()
            } else {
                "All notes".to_string()
            }
        }
        Some(f) => f.rsplit('/').next().unwrap_or(f).to_string(),
    };
    let subtitle: Option<String> = if searching {
        Some(format!(
            "{} result{} for “{}”",
            visible.len(),
            if visible.len() == 1 { "" } else { "s" },
            query
        ))
    } else {
        match &selected_folder {
            Some(f) if f.contains('/') => Some(folder_display(f)),
            Some(_) => Some(format!(
                "Folder · {} note{}",
                visible.len(),
                if visible.len() == 1 { "" } else { "s" }
            )),
            None => Some(format!(
                "Everything in your notebook · {} note{}",
                visible.len(),
                if visible.len() == 1 { "" } else { "s" }
            )),
        }
    };

    let mut title_row = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(title)
                .font(crate::theme::type_::COLUMN_TITLE)
                .color(p.ink)
                .truncate(),
        )
        .child(
            text(visible.len().to_string())
                .font(type_::TINY)
                .color(p.ink_soft)
                .px(7.0)
                .py(2.0)
                .radius(999.0)
                .fill(p.chip),
        )
        .child(el().grow(1.0));
    if selected_folder.is_some() {
        title_row = title_row
            .child(icon_button(
                "rename-folder",
                PENCIL,
                "Rename folder",
                p,
                false,
                |s: &mut State, _tx| s.open_rename_folder_dialog(),
            ))
            .child(icon_button_tinted(
                "delete-folder",
                TRASH,
                "Delete folder",
                p,
                p.ink_soft,
                p.danger_soft,
                |s: &mut State, _tx| s.open_delete_folder_dialog(),
            ));
    }

    let mut header = col()
        .w_full()
        .px(18.0)
        .pt(20.0)
        .pb(10.0)
        .gap(6.0)
        .child(title_row);
    if let Some(sub) = subtitle {
        header = header.child(text(sub).font(type_::SMALL).color(p.ink_faint).truncate());
    }

    let new_button = row()
        .key("new-note")
        .role("button")
        .label("New note")
        .help(format!("New note ({})", shortcut("N")))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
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
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.line)
        .hover_fill(p.accent_soft)
        .press_fill(p.accent.alpha(0.22))
        .press_scale(0.985)
        .focus_ring(2.0, 2.0, p.accent)
        .on_press(|s: &mut State, tx: &mut Tx| s.new_secret_note(tx))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(icon_path(LOCK, 15.0, p.accent))
                .child(
                    text("New secret note")
                        .font(type_::LABEL_STRONG)
                        .color(p.ink),
                ),
        )
        .child(
            text("Encrypted")
                .font(type_::TINY)
                .color(p.ink_soft)
                .px(7.0)
                .py(2.0)
                .radius(999.0)
                .fill(p.sheet),
        );

    let action_area = col()
        .w_full()
        .px(18.0)
        .pb(10.0)
        .gap(7.0)
        .child(new_button)
        .child(new_secret_button);

    let empty: Option<El> = if visible.is_empty() {
        if searching {
            Some(empty_state(
                SEARCH,
                "Nothing found",
                format!("No notes match “{query}”. Try another word, or clear the search."),
                secondary_button(
                    "clear-search",
                    "Clear search",
                    p,
                    |s: &mut State, tx: &mut Tx| {
                        s.search.replace_text("");
                        s.selection_changed();
                        tx.focus("search-input", true);
                    },
                ),
                p,
            ))
        } else if s.notes.is_empty() {
            Some(empty_state(
                crate::theme::NOTE,
                "A blank page",
                "Start with a single thought. It becomes a Markdown file in your GitHub repository as you write.",
                primary_button(
                    "empty-new-note",
                    "New note",
                    p,
                    |s: &mut State, tx: &mut Tx| s.new_note(tx),
                ),
                p,
            ))
        } else {
            Some(empty_state(
                FOLDER,
                "This folder is empty",
                "Write a note here, or move any note into this folder from the editor.",
                primary_button(
                    "empty-folder-new-note",
                    "New note",
                    p,
                    |s: &mut State, tx: &mut Tx| s.new_note(tx),
                ),
                p,
            ))
        }
    } else {
        None
    };

    let body: El = if let Some(empty) = empty {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(empty)
    } else {
        let mut list = col().key("notes-list").w_full().gap(2.0);
        for note in visible {
            let selected = s.selected_note == Some(note.id);
            list = list.child(note_card(
                note,
                selected,
                s.selected_folder.is_none(),
                p,
                now,
            ));
        }
        col()
            .key("notes-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .px(10.0)
            .pb(12.0)
            .child(list)
    };

    col()
        .key("notes-column")
        .w(304.0)
        .h_full()
        .min_h(0.0)
        .fill(p.list)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .child(header)
        .child(action_area)
        .child(body)
}

fn note_card(
    note: &Note,
    selected: bool,
    all_view: bool,
    p: crate::theme::Palette,
    now: i64,
) -> El {
    let id = note.id;
    let title = note.display_title();
    let time = relative_time(note.updated_ms, now);
    let folder = note.folder.clone();
    let title_color = if selected { p.accent } else { p.ink };
    let mut title_row = row().w_full().gap(8.0).center_y();
    if note.secret {
        title_row = title_row.child(icon_path(
            LOCK,
            12.0,
            if selected { p.accent } else { p.ink_soft },
        ));
    }
    title_row = title_row
        .child(
            text(title.clone())
                .font(type_::LIST_TITLE)
                .color(title_color)
                .grow(1.0)
                .shrink()
                .truncate(),
        )
        .child(text(time).font(type_::TINY).color(if selected {
            p.accent.alpha(0.85)
        } else {
            p.ink_faint
        }));
    let mut card = col()
        .key(format!("note-{id}"))
        .role("button")
        .label(format!("{title}, note"))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
        .padding(12.0)
        .gap(5.0)
        .radius(12.0)
        .fill(if selected {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if selected {
            p.accent_soft
        } else {
            p.ink.alpha(0.045)
        })
        .press_fill(if selected {
            p.accent.alpha(0.20)
        } else {
            p.ink.alpha(0.08)
        })
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(move |s: &mut State, tx: &mut Tx| s.select_note(id, tx))
        .child(title_row);
    if !note.snippet.is_empty() && !(note.secret && note.locked) {
        card = card.child(
            text(note.snippet.clone())
                .font(type_::LIST_SNIPPET)
                .color(p.ink_soft)
                .w_full()
                .wrap()
                .max_lines(2),
        );
    }
    if all_view && !folder.is_empty() {
        card = card.child(
            row()
                .w_full()
                .gap(5.0)
                .center_y()
                .child(icon_path(FOLDER, 11.0, p.ink_faint))
                .child(
                    text(folder_display(&folder))
                        .font(type_::TINY)
                        .color(p.ink_faint)
                        .truncate(),
                ),
        );
    }
    card
}

fn empty_state(
    icon: &'static str,
    title: &str,
    body: impl Into<String>,
    action: El,
    p: crate::theme::Palette,
) -> El {
    let body: String = body.into();
    col()
        .key("empty-state")
        .w_full()
        .padding(20.0)
        .pt(56.0)
        .gap(10.0)
        .items_center()
        .child(centered_note_icon(icon, p))
        .child(
            text(title.to_string())
                .font(type_::LABEL_STRONG)
                .color(p.ink)
                .w_full()
                .align(Align::Center),
        )
        .child(
            text(body)
                .font(type_::SMALL)
                .color(p.ink_soft)
                .w_full()
                .wrap()
                .align(Align::Center),
        )
        .child(el().h(8.0))
        .child(action)
}
