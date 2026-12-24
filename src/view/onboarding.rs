//! Launch, sign-in, and connection-failure screens.

use rune::{El, col, el, row, text};

use crate::state::State;
use crate::theme::{Palette, icon_path, palette, type_};
use crate::view::widgets::{brand_mark, ghost_button, primary_button};

pub fn loading_dark(dark: bool) -> El {
    let p = palette(dark);
    splash(
        &p,
        "Opening your notebook…",
        "Checking GitHub and syncing open-notes",
    )
}

fn splash(p: &Palette, title: &str, subtitle: &str) -> El {
    col()
        .key("splash")
        .w_full()
        .h_full()
        .fill(p.bg)
        .center()
        .gap(18.0)
        .child(brand_mark(*p, 58.0))
        .child(
            col()
                .center()
                .gap(6.0)
                .child(
                    text(title.to_string())
                        .font(type_::DIALOG_TITLE)
                        .color(p.ink),
                )
                .child(
                    text(subtitle.to_string())
                        .font(type_::LABEL)
                        .color(p.ink_soft),
                ),
        )
        .child(
            row()
                .key("splash-progress")
                .w(132.0)
                .h(3.0)
                .radius(1.5)
                .fill(p.ink.alpha(0.08))
                .child(el().w(54.0).h(3.0).radius(1.5).fill(p.accent)),
        )
}

pub fn auth(message: &str, dark: bool) -> El {
    let p = palette(dark);
    let step = |n: &str, title: &str, body: &str| -> El {
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(
                el().size(24.0, 24.0)
                    .radius(12.0)
                    .fill(p.accent_soft)
                    .center()
                    .child(text(n.to_string()).font(type_::TINY).color(p.accent)),
            )
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .gap(3.0)
                    .child(
                        text(title.to_string())
                            .font(type_::LABEL_STRONG)
                            .color(p.ink),
                    )
                    .child(
                        text(body.to_string())
                            .font(type_::SMALL)
                            .color(p.ink_soft)
                            .w_full()
                            .wrap(),
                    ),
            )
    };
    let card = col()
        .key("auth-card")
        .w(560.0)
        .max_w_full()
        .padding(36.0)
        .gap(20.0)
        .radius(22.0)
        .fill(p.sheet)
        .border(1.0, p.line)
        .shadow(14.0, 44.0, p.shadow)
        .child(
            row().gap(12.0).center_y()
                .child(brand_mark(p, 40.0))
                .child(col().gap(1.0)
                    .child(text("Open Notes").font(type_::BRAND).color(p.ink))
                    .child(text("MARKDOWN NOTEBOOK ON GITHUB").font(type_::SECTION).color(p.ink_faint))),
        )
        .child(
            col().gap(8.0)
                .child(text("Bring your notes to GitHub.").font(type_::NOTE_TITLE).color(p.ink))
                .child(text("Open Notes keeps every note as a plain Markdown file in a private repository called open-notes under your GitHub account. Nothing else to configure.")
                    .font(type_::DIALOG_BODY).color(p.ink_soft).w_full().wrap()),
        )
        .child(
            col().w_full().gap(14.0)
                .child(step("1", "Sign in with the GitHub CLI", "Run  gh auth login  in a terminal. Open Notes reads this machine's GitHub sign-in, so there is no token to paste."))
                .child(step("2", "Come back here", "Press Try again. Open Notes finds your account, creates the private open-notes repository on first run, and shows your notes.")),
        )
        .child(
            row().w_full().gap(8.0).center_y()
                .child(icon_path(crate::theme::CODE, 14.0, p.ink_faint))
                .child(el().key("auth-command").grow(1.0).h(34.0).px(10.0).center_y().radius(8.0).fill(p.bg)
                    .child(text("gh auth login").font(type_::MONO).color(p.ink))),
        )
        .child(
            row().w_full().gap(10.0).items_start().padding(12.0).radius(10.0).fill(p.danger_soft)
                .child(icon_path(crate::theme::X, 14.0, p.danger))
                .child(text(clamp(message)).font(type_::SMALL).color(p.danger).grow(1.0).shrink().wrap()),
        )
        .child(
            row().w_full().justify_between().center_y()
                .child(text("Stored as .md files you can read, clone, or edit anywhere.").font(type_::SMALL).color(p.ink_faint))
                .child(
                    row().gap(8.0)
                        .child(ghost_button("auth-quit", "Quit", p, |_, tx| tx.request_quit()))
                        .child(primary_button("auth-retry", "Try again", p, |s, _| s.retry_boot())),
                ),
        );
    shell(p, card, true)
}

pub fn error(message: &str, dark: bool) -> El {
    let p = palette(dark);
    let card = col()
        .key("error-card")
        .w(520.0)
        .padding(34.0)
        .gap(18.0)
        .radius(22.0)
        .fill(p.sheet)
        .border(1.0, p.line)
        .shadow(14.0, 44.0, p.shadow)
        .child(brand_mark(p, 40.0))
        .child(
            col().gap(8.0)
                .child(text("Couldn't open your notebook").font(type_::DIALOG_TITLE).color(p.ink))
                .child(text(clamp(message)).font(type_::DIALOG_BODY).color(p.ink_soft).w_full().wrap()),
        )
        .child(
            col().w_full().gap(8.0).padding(12.0).radius(10.0).fill(p.bg)
                .child(text("Open Notes needs the GitHub CLI (gh), Git, and a signed-in account. Running  gh auth login  in a terminal usually fixes sign-in problems.")
                    .font(type_::SMALL).color(p.ink_faint).w_full().wrap()),
        )
        .child(
            row().w_full().justify_between().center_y()
                .child(ghost_button("error-quit", "Quit", p, |_, tx| tx.request_quit()))
                .child(primary_button("error-retry", "Try again", p, |s, _| s.retry_boot())),
        );
    shell(p, card, true)
}

fn clamp(message: &str) -> String {
    let joined = message
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() > 420 {
        let cut: String = joined.chars().take(417).collect();
        format!("{}…", cut.trim_end())
    } else {
        joined
    }
}

fn shell(p: Palette, card: El, retry_on_enter: bool) -> El {
    let mut root = col()
        .key("onboard")
        .w_full()
        .h_full()
        .fill(p.bg)
        .center()
        .padding(28.0)
        .child(card);
    if retry_on_enter {
        root = root.on_key_preview(|s: &mut State, ev, _tx| {
            if ev.key == rune::Key::Enter {
                s.retry_boot();
                true
            } else {
                false
            }
        });
    }
    root
}
