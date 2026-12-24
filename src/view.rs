//! Top-level view: routes between launch/connection screens and the three-pane notebook.

pub mod dialogs;
pub mod editor;
pub mod notes;
pub mod onboarding;
pub mod sidebar;
pub mod widgets;

use rune::memo::memo_with_hash;
use rune::{Cx, El, KeyEvent, Tx, col, row};

use crate::state::{Phase, State};
use crate::theme::palette;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.zoom(crate::theme::UI_SCALE);
    let dark = s.theme.is_dark(cx.system_dark());
    match &s.phase {
        Phase::Loading => onboarding::loading_dark(dark),
        Phase::Auth(message) => onboarding::auth(message, dark),
        Phase::Error(message) => onboarding::error(message, dark),
        Phase::Ready => {
            let p = palette(dark);
            let now = crate::storage::now_ms();
            let sidebar = memo_with_hash("sidebar", sidebar::sidebar_version(s, dark), || {
                sidebar::sidebar(s, dark)
            });
            let notes_column = memo_with_hash(
                "notes-column",
                notes::notes_column_version(s, dark, now),
                || notes::notes_column(s, dark, now),
            );
            let mut root = col()
                .key("root")
                .w_full()
                .h_full()
                .fill(p.bg)
                .child(
                    row()
                        .key("shell")
                        .w_full()
                        .h_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .child(sidebar)
                        .child(notes_column)
                        .child(editor::editor_pane(s, dark)),
                )
                .on_key_preview(shortcuts);
            if s.dialog.is_some() {
                root = root.child(dialogs::dialog(s, dark));
            }
            root
        }
    }
}

fn shortcuts(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.dialog.is_some() || matches!(s.phase, Phase::Loading | Phase::Auth(_) | Phase::Error(_)) {
        return false;
    }
    if ev.mods.alt {
        return false;
    }
    if ev.is_command('n') && !ev.mods.shift {
        s.new_note(tx);
        return true;
    }
    if ev.is_command('f') && !ev.mods.shift {
        tx.focus("search-input", true);
        return true;
    }
    if ev.is_command('s') && !ev.mods.shift {
        s.save_now();
        return true;
    }
    if ev.is_command('e') && !ev.mods.shift && s.selected_note.is_some() {
        s.toggle_preview();
        if !s.preview {
            tx.focus("note-editor", false);
        }
        return true;
    }
    false
}
