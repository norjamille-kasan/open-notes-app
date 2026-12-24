//! Small shared UI pieces: buttons, the brand mark, formatting time, and text helpers.

use rune::{Color, Cursor, El, Tx, col, el, row, text};

use crate::state::State;
use crate::theme::{Palette, icon_path, type_};

pub fn brand_mark(p: Palette, size: f32) -> El {
    static PIXELS: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
    let pixels = PIXELS.get_or_init(|| {
        rune::Pixels::from_rgba(
            128,
            128,
            include_bytes!("../../assets/icon-128.rgba").to_vec(),
        )
    });
    el().key("brand-mark")
        .size(size, size)
        .radius(size * 0.29)
        .clip_rounded(size * 0.29)
        .shadow(2.0, 6.0, p.accent.alpha(0.28))
        .child(el().size(size, size).pixels(pixels))
}

pub fn icon_button(
    key: &'static str,
    icon: &'static str,
    help: &'static str,
    pal: Palette,
    active: bool,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    icon_button_sized(key, icon, help, 30.0, pal, active, f)
}

pub fn icon_button_sized(
    key: &'static str,
    icon: &'static str,
    help: &'static str,
    size: f32,
    pal: Palette,
    active: bool,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let fg = if active { pal.accent } else { pal.ink_soft };
    let icon_size = if size >= 30.0 { 16.0 } else { 15.0 };
    el().key(key)
        .role("button")
        .label(help.to_string())
        .help(help)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(size, size)
        .center()
        .radius(8.0)
        .fill(if active {
            pal.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if active {
            pal.accent_soft
        } else {
            pal.ink.alpha(0.07)
        })
        .press_fill(pal.ink.alpha(0.12))
        .press_scale(0.94)
        .focus_ring(2.0, 2.0, pal.accent)
        .on_press(f)
        .child(icon_path(icon, icon_size, fg))
}

pub fn icon_button_tinted(
    key: &'static str,
    icon: &'static str,
    help: &'static str,
    pal: Palette,
    fg: Color,
    hover_bg: Color,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(help.to_string())
        .help(help)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .center()
        .radius(8.0)
        .fill(Color::TRANSPARENT)
        .hover_fill(hover_bg)
        .press_fill(pal.ink.alpha(0.12))
        .press_scale(0.94)
        .focus_ring(2.0, 2.0, pal.accent)
        .on_press(f)
        .child(icon_path(icon, 16.0, fg))
}

pub fn primary_button(
    key: &'static str,
    label: impl Into<String>,
    pal: Palette,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(36.0)
        .px(14.0)
        .gap(6.0)
        .center_y()
        .radius(10.0)
        .fill(pal.accent)
        .hover_fill(pal.accent_hover)
        .press_fill(pal.accent_press)
        .press_scale(0.975)
        .shadow(1.0, 5.0, pal.accent.alpha(0.24))
        .focus_ring(2.0, 2.0, pal.accent)
        .on_press(f)
        .child(text(label).font(type_::LABEL_STRONG).color(pal.accent_ink))
}

pub fn ghost_button(
    key: &'static str,
    label: impl Into<String>,
    pal: Palette,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(36.0)
        .px(14.0)
        .center_y()
        .radius(10.0)
        .fill(Color::TRANSPARENT)
        .hover_fill(pal.ink.alpha(0.06))
        .press_fill(pal.ink.alpha(0.11))
        .press_scale(0.975)
        .focus_ring(2.0, 2.0, pal.accent)
        .on_press(f)
        .child(text(label).font(type_::LABEL_STRONG).color(pal.ink_soft))
}

pub fn secondary_button(
    key: &'static str,
    label: impl Into<String>,
    pal: Palette,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(36.0)
        .px(14.0)
        .center_y()
        .radius(10.0)
        .fill(pal.sheet)
        .border(1.0, pal.line)
        .hover_fill(pal.ink.alpha(0.045))
        .press_fill(pal.ink.alpha(0.09))
        .press_scale(0.975)
        .focus_ring(2.0, 2.0, pal.accent)
        .on_press(f)
        .child(text(label).font(type_::LABEL_STRONG).color(pal.ink))
}

pub fn danger_button(
    key: &'static str,
    label: impl Into<String>,
    pal: Palette,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(36.0)
        .px(14.0)
        .center_y()
        .radius(10.0)
        .fill(pal.danger)
        .hover_fill(pal.danger.brightness(1.08))
        .press_fill(pal.danger.brightness(0.92))
        .press_scale(0.975)
        .focus_ring(2.0, 2.0, pal.accent)
        .on_press(f)
        .child(text(label).font(type_::LABEL_STRONG).color(Color::WHITE))
}

pub fn dialog_input_style(field: El, pal: Palette) -> El {
    field
        .h(38.0)
        .px(11.0)
        .radius(9.0)
        .fill(pal.bg)
        .border(1.0, pal.line)
        .focus_border(pal.accent)
        .color(pal.ink)
        .align_y(rune::Align::Center)
        .focus_ring(0.0, 0.0, Color::TRANSPARENT)
}

pub fn status_dot(color: Color, size: f32) -> El {
    el().size(size, size).radius(size * 0.5).fill(color)
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().filter(|w| !w.is_empty()) {
        if let Some(ch) = word.chars().next() {
            out.extend(ch.to_uppercase());
            if out.chars().count() == 2 {
                break;
            }
        }
    }
    if out.is_empty() {
        name.chars().take(1).collect::<String>().to_uppercase()
    } else {
        out
    }
}

pub fn folder_display(folder: &str) -> String {
    if folder.is_empty() {
        "Notes".into()
    } else {
        folder.replace('/', " / ")
    }
}

/// "just now", "12m ago", "3h ago", "2d ago", then "Dec 24" (and year if not this year).
pub fn relative_time(ms: i64, now: i64) -> String {
    if ms <= 0 {
        return "a while ago".into();
    }
    let diff = (now - ms).max(0);
    const MIN: i64 = 60_000;
    const HOUR: i64 = 3_600_000;
    const DAY: i64 = 86_400_000;
    if diff < MIN {
        "just now".into()
    } else if diff < HOUR {
        format!("{}m ago", diff / MIN)
    } else if diff < DAY {
        format!("{}h ago", diff / HOUR)
    } else if diff < 7 * DAY {
        format!("{}d ago", diff / DAY)
    } else {
        let (y, m, d) = civil_from_ms(ms);
        let (cy, _, _) = civil_from_ms(now);
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let month = MONTHS[(m as usize).saturating_sub(1).min(11)];
        if y == cy {
            format!("{month} {d}")
        } else {
            format!("{month} {d}, {y}")
        }
    }
}

fn civil_from_ms(ms: i64) -> (i64, u32, u32) {
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + i64::from(m <= 2), m, d)
}

pub fn centered_note_icon(icon: &'static str, pal: Palette) -> El {
    el().size(56.0, 56.0)
        .radius(16.0)
        .fill(pal.accent_soft)
        .center()
        .child(icon_path(icon, 24.0, pal.accent))
}

#[allow(dead_code)]
pub fn stack(items: Vec<El>) -> El {
    let mut c = col();
    for item in items {
        c = c.child(item);
    }
    c
}

pub fn shortcut(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    }
}
