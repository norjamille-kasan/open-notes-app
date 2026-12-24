//! The writing surface: a paper sheet with note actions, a formatting toolbar, the rich editor,
//! and a quiet status footer.

use rune::{
    Align, Block, Color, Cursor, El, Mark, RichStyle, ScrollSpec, TextStyle, Tx, col, el, row,
    text, text_input,
};

use crate::state::{Note, State};
use crate::storage;
use crate::theme::Palette;
use crate::theme::{
    ALERT, CODE, EYE, FOLDER, FOLDER_INPUT, LINK, LIST, LIST_ORDERED, LOCK, PENCIL, QUOTE, TRASH,
    icon_path, palette, type_,
};
use crate::view::widgets::{
    centered_note_icon, folder_display, icon_button, icon_button_tinted, primary_button,
    relative_time, shortcut, status_dot,
};

pub fn editor_pane(s: &State, dark: bool) -> El {
    let p = palette(dark);
    let now = storage::now_ms();
    let sheet: El = match s.selected() {
        Some(note) if note.secret && note.locked => locked_note_sheet(note, &p),
        Some(note) => note_sheet(s, note, &p, now),
        None => empty_sheet(s, &p),
    };
    col()
        .key("editor-pane")
        .grow(1.0)
        .shrink()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .fill(p.bg)
        .padding(12.0)
        .child(sheet)
}

fn sheet_shell(p: Palette) -> El {
    col()
        .key("sheet")
        .w_full()
        .h_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(16.0)
        .fill(p.sheet)
        .border(1.0, p.line)
        .shadow(3.0, 14.0, p.shadow)
        .clip_rounded(16.0)
}

fn empty_sheet(s: &State, p: &Palette) -> El {
    let mut content = col()
        .key("sheet-inner")
        .w_full()
        .h_full()
        .max_w(760.0)
        .self_center()
        .grow(1.0)
        .min_h(0.0);
    if let Some(banner) = sync_banner(s, *p) {
        content = content.child(
            col()
                .key("empty-banner-wrap")
                .w_full()
                .px(38.0)
                .pt(18.0)
                .child(banner),
        );
    }
    let hints = row()
        .gap(16.0)
        .center_y()
        .child(hint(shortcut("N"), "New note", *p))
        .child(hint(shortcut("F"), "Search", *p))
        .child(hint(shortcut("E"), "Preview", *p));
    content = content.child(
        col().w_full().grow(1.0).min_h(0.0).center().padding(32.0).gap(12.0)
            .child(centered_note_icon(PENCIL, *p))
            .child(text("A quiet place to write").font(type_::HERO).color(p.ink).w_full().align(Align::Center))
            .child(text("Pick a note from the list, or start a new one. Every note is saved as Markdown in your GitHub repository.")
                .font(type_::DIALOG_BODY).color(p.ink_soft).max_w(420.0).wrap().align(Align::Center))
            .child(el().h(4.0))
            .child(primary_button("empty-editor-new-note", "New note", *p, |s, tx| s.new_note(tx)))
            .child(el().h(6.0))
            .child(hints),
    );
    sheet_shell(*p).child(content)
}

fn hint(key: String, label: &'static str, p: Palette) -> El {
    row()
        .gap(6.0)
        .center_y()
        .child(
            text(key)
                .font(type_::TINY)
                .color(p.ink_faint)
                .px(6.0)
                .py(2.0)
                .radius(5.0)
                .fill(p.ink.alpha(0.05)),
        )
        .child(text(label).font(type_::TINY).color(p.ink_faint))
}

fn locked_note_sheet(note: &Note, p: &Palette) -> El {
    let p = *p;
    let id = note.id;
    let header = row()
        .key("locked-secret-header")
        .w_full()
        .px(38.0)
        .pt(18.0)
        .pb(4.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(
            row()
                .grow(1.0)
                .shrink()
                .gap(6.0)
                .center_y()
                .child(icon_path(FOLDER, 12.0, p.ink_faint))
                .child(
                    text(folder_display(&note.folder))
                        .font(type_::TINY)
                        .color(p.ink_faint)
                        .truncate(),
                ),
        )
        .child(icon_button_tinted(
            "delete-note",
            TRASH,
            "Delete note",
            p,
            p.ink_soft,
            p.danger_soft,
            |s: &mut State, _tx| s.open_delete_note_dialog(),
        ));

    let content = col()
        .key("locked-secret-sheet")
        .w_full()
        .h_full()
        .max_w(760.0)
        .self_center()
        .min_h(0.0)
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .padding(32.0)
                .gap(12.0)
                .child(centered_note_icon(LOCK, p))
                .child(
                    text("Locked secret note")
                        .font(type_::HERO)
                        .color(p.ink)
                        .w_full()
                        .align(Align::Center),
                )
                .child(
                    text(
                        "Your passphrase decrypts your secret notes for this session only. It is never saved to disk or GitHub.",
                    )
                        .font(type_::DIALOG_BODY)
                        .color(p.ink_soft)
                        .max_w(420.0)
                        .wrap()
                        .align(Align::Center),
                )
                .child(el().h(4.0))
                .child(primary_button(
                    "unlock-secret-note",
                    "Unlock note",
                    p,
                    move |s: &mut State, _tx| s.open_unlock_secret_dialog(id),
                )),
        );
    sheet_shell(p).child(content)
}

fn note_sheet(s: &State, note: &Note, p: &Palette, now: i64) -> El {
    let p = *p;
    let id = note.id;
    let crumb = folder_display(&note.folder);
    let rich_style = rich_style(p);

    let mut crumb_row = row()
        .grow(1.0)
        .shrink()
        .gap(6.0)
        .center_y()
        .child(icon_path(FOLDER, 12.0, p.ink_faint))
        .child(text(crumb).font(type_::TINY).color(p.ink_faint).truncate());
    if note.secret {
        crumb_row = crumb_row.child(
            row()
                .key("secret-indicator")
                .gap(4.0)
                .center_y()
                .child(icon_path(LOCK, 12.0, p.accent))
                .child(text("Secret").font(type_::TINY).color(p.ink_soft)),
        );
    }

    let mut actions = row()
        .gap(3.0)
        .center_y()
        .child(mode_switch(s.preview, p))
        .child(el().w(5.0));
    if note.secret && !s.dirty {
        actions = actions.child(icon_button(
            "lock-secrets",
            LOCK,
            "Lock secrets",
            p,
            false,
            |s: &mut State, _tx| {
                s.lock_secrets();
            },
        ));
    }
    actions = actions
        .child(icon_button(
            "move-note",
            FOLDER_INPUT,
            "Move to folder",
            p,
            false,
            |s: &mut State, _tx| s.open_move_dialog(),
        ))
        .child(icon_button_tinted(
            "delete-note",
            TRASH,
            "Delete note",
            p,
            p.ink_soft,
            p.danger_soft,
            |s: &mut State, _tx| s.open_delete_note_dialog(),
        ));

    let header = col()
        .key("editor-header")
        .w_full()
        .px(38.0)
        .pt(18.0)
        .pb(4.0)
        .gap(2.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .justify_between()
                .child(crumb_row)
                .child(actions),
        )
        .child(
            text_input(&note.title, type_::NOTE_TITLE)
                .key("note-title")
                .label("Note title")
                .single_line()
                .placeholder("Untitled", p.ink_faint)
                .color(p.ink)
                .w_full()
                .h(46.0)
                .px(0.0)
                .py(0.0)
                .align_y(Align::Center)
                .fill(Color::TRANSPARENT)
                .focus_ring(0.0, 0.0, Color::TRANSPARENT)
                .select_all_on_focus(true)
                .on_edit_opt(move |s: &mut State| {
                    s.notes
                        .iter_mut()
                        .find(|n| n.id == id)
                        .map(|n| &mut n.title)
                })
                .on_input_change(move |s: &mut State, _tx| s.title_changed(id))
                .on_submit(|s: &mut State, tx: &mut Tx| s.note_title_submitted(tx)),
        );

    let toolbar_row: El = if s.preview {
        row()
            .key("editor-toolbar-row")
            .w_full()
            .px(38.0)
            .h(38.0)
            .center_y()
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(icon_path(EYE, 13.0, p.ink_faint))
                    .child(
                        text("Preview · read-only")
                            .font(type_::TINY)
                            .color(p.ink_faint),
                    ),
            )
    } else {
        row()
            .key("editor-toolbar-row")
            .w_full()
            .px(38.0)
            .h(38.0)
            .center_y()
            .child(toolbar(note, p))
    };

    let banner = sync_banner(s, p).map(|b| {
        col()
            .key("editor-banner-wrap")
            .w_full()
            .px(38.0)
            .pb(6.0)
            .child(b)
    });

    let field: El = if s.preview {
        text_input(&note.edit, type_::EDITOR)
            .key("note-editor")
            .w_full()
            .min_h(380.0)
            .px(0.0)
            .py(0.0)
            .color(p.ink)
            .fill(Color::TRANSPARENT)
            .focus_ring(0.0, 0.0, Color::TRANSPARENT)
            .rich_style(rich_style)
            .read_only(true)
    } else {
        text_input(&note.edit, type_::EDITOR)
            .key("note-editor")
            .label("Note body")
            .placeholder("Start writing…", p.ink_faint)
            .w_full()
            .min_h(380.0)
            .px(0.0)
            .py(0.0)
            .color(p.ink)
            .fill(Color::TRANSPARENT)
            .focus_ring(0.0, 0.0, Color::TRANSPARENT)
            .rich_style(rich_style)
            .caret(p.accent, p.accent.alpha(0.22))
            .return_inserts_newline(true)
            .indent_with_tab(true)
            .spellcheck(true)
            .on_edit_opt(move |s: &mut State| {
                s.notes.iter_mut().find(|n| n.id == id).map(|n| &mut n.edit)
            })
            .on_input_change(move |s: &mut State, _tx| s.content_changed(id))
            .on_input_selection(|s: &mut State, _tx| s.selection_changed())
    };

    let body = col()
        .key("editor-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .key("editor-body")
                .w_full()
                .px(38.0)
                .pt(14.0)
                .pb(30.0)
                .child(field),
        );

    let words = if note.words == 0 {
        "Empty note".to_string()
    } else {
        format!(
            "{} word{} · ~{} min read",
            note.words,
            if note.words == 1 { "" } else { "s" },
            note.words.div_ceil(200)
        )
    };
    let (status_text, status_color) = footer_status(s, p, now);
    let mut footer_right = row().gap(8.0).center_y();
    if !s.auto_save && s.dirty && !s.saving && !s.syncing {
        footer_right = footer_right.child(save_button(p));
    }
    footer_right = footer_right.child(
        row()
            .gap(6.0)
            .center_y()
            .child(status_dot(status_color, 6.0))
            .child(text(status_text).font(type_::TINY).color(p.ink_soft)),
    );
    let footer = row()
        .key("editor-footer")
        .w_full()
        .px(38.0)
        .h(42.0)
        .center_y()
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line_soft)
        .child(text(words).font(type_::TINY).color(p.ink_faint))
        .child(footer_right);

    let mut inner = col()
        .key("sheet-inner")
        .w_full()
        .h_full()
        .max_w(760.0)
        .self_center()
        .min_h(0.0)
        .child(header)
        .child(toolbar_row);
    if let Some(banner) = banner {
        inner = inner.child(banner);
    }
    sheet_shell(p).child(inner.child(body).child(footer))
}

fn mode_switch(preview: bool, p: Palette) -> El {
    let seg = |key: &'static str,
               label: &'static str,
               icon: &'static str,
               active: bool,
               target_preview: bool|
     -> El {
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .h(25.0)
            .px(9.0)
            .gap(5.0)
            .center_y()
            .radius(7.0)
            .fill(if active { p.sheet } else { Color::TRANSPARENT })
            .hover_fill(if active { p.sheet } else { p.ink.alpha(0.05) })
            .press_fill(p.ink.alpha(0.09))
            .press_scale(0.96)
            .focus_ring(2.0, 1.0, p.accent)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if s.preview != target_preview {
                    s.toggle_preview();
                }
                if !target_preview {
                    tx.focus("note-editor", false);
                }
            })
            .child(icon_path(
                icon,
                12.0,
                if active { p.ink } else { p.ink_soft },
            ))
            .child(
                text(label)
                    .font(type_::TINY)
                    .color(if active { p.ink } else { p.ink_soft }),
            )
    };
    row()
        .key("mode-switch")
        .h(30.0)
        .padding(2.0)
        .gap(1.0)
        .center_y()
        .radius(9.0)
        .fill(p.card)
        .border(1.0, p.line_soft)
        .child(seg("mode-write", "Write", PENCIL, !preview, false))
        .child(seg("mode-preview", "Preview", EYE, preview, true))
}

fn rich_style(p: Palette) -> RichStyle {
    RichStyle {
        code_fg: None,
        code_bg: p.code_bg,
        code_block_bg: p.code_block_bg,
        link: p.accent,
        quote_bar: p.quote_bar,
        marker: Some(p.marker),
    }
}

fn toolbar(note: &Note, p: Palette) -> El {
    let block = note.edit.active_block();
    let mark_active = |m: &Mark| note.edit.has_mark(m);
    let fg_for = |active: bool| if active { p.accent } else { p.ink_soft };

    let mut bar = row()
        .key("editor-toolbar")
        .h(36.0)
        .gap(2.0)
        .center_y()
        .keeps_text_selection();

    // Headings
    let h1_active = block == Block::Heading(1);
    let h2_active = block == Block::Heading(2);
    bar = bar
        .child(tool_shell(
            "tool-h1",
            "Heading 1",
            h1_active,
            p,
            text("H1")
                .font(TextStyle::new(12.0, 600.0).tracking(-0.2))
                .color(fg_for(h1_active)),
            |s, tx| s.toggle_block(Block::Heading(1), tx),
        ))
        .child(tool_shell(
            "tool-h2",
            "Heading 2",
            h2_active,
            p,
            text("H2")
                .font(TextStyle::new(12.0, 600.0).tracking(-0.2))
                .color(fg_for(h2_active)),
            |s, tx| s.toggle_block(Block::Heading(2), tx),
        ))
        .child(tool_sep(p));

    // Inline marks
    let bold = mark_active(&Mark::Bold);
    let italic = mark_active(&Mark::Italic);
    let underline = mark_active(&Mark::Underline);
    let strike = mark_active(&Mark::Strike);
    bar = bar
        .child(tool_shell(
            "tool-bold",
            &format!("Bold ({})", shortcut("B")),
            bold,
            p,
            text("B")
                .font(TextStyle::new(13.0, 600.0))
                .color(fg_for(bold)),
            |s, tx| s.toggle_mark(Mark::Bold, tx),
        ))
        .child(tool_shell(
            "tool-italic",
            &format!("Italic ({})", shortcut("I")),
            italic,
            p,
            text("I")
                .font(TextStyle::new(13.0, 600.0).italic())
                .color(fg_for(italic)),
            |s, tx| s.toggle_mark(Mark::Italic, tx),
        ))
        .child(tool_shell(
            "tool-underline",
            &format!("Underline ({})", shortcut("U")),
            underline,
            p,
            letter_with_line("U", fg_for(underline), 17.0),
            |s, tx| s.toggle_mark(Mark::Underline, tx),
        ))
        .child(tool_shell(
            "tool-strike",
            "Strikethrough",
            strike,
            p,
            letter_with_line("S", fg_for(strike), 11.2),
            |s, tx| s.toggle_mark(Mark::Strike, tx),
        ))
        .child(tool_sep(p));

    // Blocks
    let quote = block == Block::Quote;
    let bullet = matches!(block, Block::Bullet(_));
    let numbered = matches!(block, Block::Numbered(_));
    let code = block == Block::Code;
    bar = bar
        .child(tool_shell(
            "tool-quote",
            "Quote",
            quote,
            p,
            icon_path(QUOTE, 16.0, fg_for(quote)),
            |s, tx| s.toggle_block(Block::Quote, tx),
        ))
        .child(tool_shell(
            "tool-bullet",
            "Bulleted list",
            bullet,
            p,
            icon_path(LIST, 16.0, fg_for(bullet)),
            |s, tx| s.toggle_block(Block::Bullet(0), tx),
        ))
        .child(tool_shell(
            "tool-numbered",
            "Numbered list",
            numbered,
            p,
            icon_path(LIST_ORDERED, 16.0, fg_for(numbered)),
            |s, tx| s.toggle_block(Block::Numbered(0), tx),
        ))
        .child(tool_shell(
            "tool-code",
            "Code block",
            code,
            p,
            icon_path(CODE, 16.0, fg_for(code)),
            |s, tx| s.toggle_block(Block::Code, tx),
        ))
        .child(tool_sep(p));

    let link = note.edit.active_link().is_some();
    bar.child(tool_shell(
        "tool-link",
        "Link",
        link,
        p,
        icon_path(LINK, 16.0, fg_for(link)),
        |s, _tx| s.open_link_dialog(),
    ))
}

fn tool_shell(
    key: &'static str,
    help: &str,
    active: bool,
    p: Palette,
    child: El,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(help.to_string())
        .help(help.to_string())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .center()
        .radius(8.0)
        .fill(if active {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if active {
            p.accent_soft
        } else {
            p.ink.alpha(0.06)
        })
        .press_fill(p.ink.alpha(0.11))
        .press_scale(0.92)
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(f)
        .child(child)
}

fn tool_sep(p: Palette) -> El {
    el().w(1.0).h(16.0).radius(0.5).fill(p.line).mx(5.0)
}

fn letter_with_line(letter: &'static str, fg: Color, line_y: f32) -> El {
    el().size(20.0, 20.0)
        .center()
        .child(text(letter).font(TextStyle::new(12.5, 600.0)).color(fg))
        .child(
            el().absolute(4.2, line_y)
                .w(11.6)
                .h(1.5)
                .radius(0.75)
                .fill(fg),
        )
}

fn sync_banner(s: &State, p: Palette) -> Option<El> {
    let msg = s.save_error.clone().or_else(|| s.sync_error.clone())?;
    Some(
        row()
            .key("sync-banner")
            .w_full()
            .padding(10.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .fill(p.danger_soft)
            .child(icon_path(ALERT, 15.0, p.danger))
            .child(
                text(msg)
                    .font(type_::SMALL)
                    .color(p.danger)
                    .grow(1.0)
                    .shrink()
                    .wrap()
                    .max_lines(2),
            )
            .child(
                row()
                    .key("banner-retry")
                    .role("button")
                    .label("Retry sync")
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .h(26.0)
                    .px(10.0)
                    .center_y()
                    .radius(7.0)
                    .fill(Color::TRANSPARENT)
                    .border(1.0, p.danger.alpha(0.35))
                    .hover_fill(p.danger.alpha(0.10))
                    .press_fill(p.danger.alpha(0.16))
                    .focus_ring(2.0, 1.0, p.accent)
                    .on_press(|s: &mut State, _tx: &mut Tx| s.retry_pending())
                    .child(text("Retry").font(type_::TINY).color(p.danger)),
            ),
    )
}

fn save_button(p: Palette) -> El {
    row()
        .key("save-note")
        .role("button")
        .label("Save changes")
        .help(format!("Save changes ({})", shortcut("S")))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(24.0)
        .px(9.0)
        .center_y()
        .radius(7.0)
        .fill(p.accent_soft)
        .border(1.0, p.accent.alpha(0.35))
        .hover_fill(p.accent.alpha(0.22))
        .press_fill(p.accent.alpha(0.32))
        .press_scale(0.96)
        .focus_ring(2.0, 1.0, p.accent)
        .on_press(|s: &mut State, tx: &mut Tx| {
            s.save_now();
            tx.focus("note-editor", false);
        })
        .child(text("Save").font(type_::TINY).color(p.accent))
}

fn footer_status(s: &State, p: Palette, now: i64) -> (String, Color) {
    if s.syncing || s.saving {
        let label = if s.syncing {
            "Syncing with GitHub…"
        } else {
            "Saving to GitHub…"
        };
        (label.to_string(), p.accent)
    } else if s.save_error.is_some() || s.sync_error.is_some() {
        ("Not synced".to_string(), p.danger)
    } else if s.dirty {
        let label = if s.auto_save {
            "Editing…"
        } else {
            "Unsaved changes"
        };
        (label.to_string(), p.warn)
    } else if s.last_saved_ms > 0 {
        (
            format!("Saved {}", relative_time(s.last_saved_ms, now)),
            p.ok,
        )
    } else {
        ("Up to date".to_string(), p.ok)
    }
}
