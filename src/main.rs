//! Open Notes: a minimal, Markdown-native notebook that lives in a GitHub repository.
//!
//! Notes are `.md` files and folders are directories in the private `open-notes` repository of
//! the machine's signed-in GitHub account. The editor is a rich-text surface over Rune's
//! `TextEdit`; saves are converted to Markdown, committed, and pushed in the background.

#![forbid(unsafe_code)]

mod markdown;
mod secret;
mod state;
mod storage;
mod theme;
mod view;

use std::time::Duration;

use rune::AppSpec;

use crate::state::{AfterUnsaved, Dialog, State};

type Scene = (&'static str, fn(&mut State));

fn scenes() -> &'static [Scene] {
    &[
        ("ready", |s| *s = State::demo()),
        ("empty", |s| *s = State::demo_empty()),
        ("preview", |s| {
            *s = State::demo();
            s.toggle_preview();
        }),
        ("dialog", |s| {
            *s = State::demo();
            s.open_move_dialog();
        }),
        ("new-folder", |s| {
            *s = State::demo();
            s.open_new_folder_dialog();
        }),
        ("link", |s| {
            *s = State::demo();
            s.open_link_dialog();
        }),
        ("manual", |s| {
            *s = State::demo();
            s.auto_save = false;
        }),
        ("manual-dirty", |s| {
            *s = State::demo();
            s.auto_save = false;
            s.dirty = true;
            if let Some(note) = s.notes.first_mut() {
                note.dirty = true;
            }
        }),
        ("unsaved", |s| {
            *s = State::demo();
            s.auto_save = false;
            s.dirty = true;
            s.dialog = Some(Dialog::Unsaved {
                after: AfterUnsaved::CloseWindow,
                saving: false,
                error: None,
            });
        }),
        ("secret", |s| {
            *s = State::demo();
            s.add_locked_demo_secret();
        }),
        ("unlock", |s| {
            *s = State::demo();
            let id = s.add_locked_demo_secret();
            s.open_unlock_secret_dialog(id);
            if let Some(Dialog::UnlockSecret { passphrase, .. }) = &mut s.dialog {
                passphrase.replace_text("secret");
            }
        }),
        ("appearance", |s| {
            *s = State::demo();
            s.theme = crate::theme::Theme::Paper;
            s.open_appearance_dialog();
        }),
        ("welcome", |s| {
            *s = State::scene_auth(
                "GitHub CLI is not signed in. Run  gh auth login  in a terminal, then press Try again.",
            );
        }),
        ("error", |s| {
            *s = State::scene_error(
                "Couldn't reach GitHub. Check your network connection, then press Try again.",
            );
        }),
        ("loading", |s| {
            *s = State::scene_loading();
        }),
    ]
}

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: scenes(),
        min_size: Some((1040.0, 640.0)),
        setup: Some(|s: &mut State, waker| {
            s.attach_waker(waker);
            s.start_boot();
        }),
        poll: Some(state::poll),
        ..AppSpec::new("Open Notes", (1280.0, 820.0), State::default, view::view)
    }
}

fn main() {
    let _ = rune::set_app_icon(&include_bytes!("../assets/icon.png")[..]);
    rune::App::new(spec())
        .on_close_request(state::on_close_request)
        .on_quit_request(state::on_quit_request)
        .settle_ready(Duration::from_secs(30), |s: &State| s.is_settled())
        .run();
}
