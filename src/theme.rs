//! Visual identity: a warm paper palette for day, ink and ember for night, plus the app's
//! typographic scale and line icons.

use rune::{Color, ColorScheme, El, LineCap, Shape, canvas, hex};

/// Theme preference saved in the repository settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    pub fn color_scheme(self) -> ColorScheme {
        match self {
            Self::System => ColorScheme::System,
            Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

/// Global UI scale. The view lays out at `1.0 / UI_SCALE` points across the window, so lowering
/// this shrinks text, cards, inputs, buttons and spacing together without touching their sizes.
pub const UI_SCALE: f32 = 0.8;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub sidebar: Color,
    pub list: Color,
    pub sheet: Color,
    pub card: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub ink_faint: Color,
    pub line: Color,
    pub line_soft: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_press: Color,
    pub accent_soft: Color,
    pub accent_ink: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub ok: Color,
    pub warn: Color,
    pub chip: Color,
    pub shadow: Color,
    pub code_bg: Color,
    pub code_block_bg: Color,
    pub quote_bar: Color,
    pub marker: Color,
}

fn c(s: &str) -> Color {
    hex(s).unwrap_or(Color::WHITE)
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        let ink = c("#F2EDE3");
        let accent = c("#E68A5C");
        let danger = c("#F08A7E");
        Palette {
            bg: c("#12110F"),
            sidebar: c("#181614"),
            list: c("#1C1A17"),
            sheet: c("#211E1A"),
            card: c("#2A2621"),
            ink,
            ink_soft: c("#A8A093"),
            ink_faint: c("#7A7367"),
            line: c("#322E28"),
            line_soft: c("#292521"),
            accent,
            accent_hover: c("#F09A6F"),
            accent_press: c("#D97B4D"),
            accent_soft: accent.alpha(0.16),
            accent_ink: c("#20130B"),
            danger,
            danger_soft: danger.alpha(0.14),
            ok: c("#6DB88A"),
            warn: c("#E0B25C"),
            chip: c("#2B2722"),
            shadow: c("#000000").alpha(0.45),
            code_bg: c("#322D25"),
            code_block_bg: c("#1B1916"),
            quote_bar: c("#8A6A55"),
            marker: c("#A8A093"),
        }
    } else {
        let ink = c("#27231E");
        let accent = c("#B4532A");
        let danger = c("#B42318");
        Palette {
            bg: c("#ECE7DE"),
            sidebar: c("#F2EEE6"),
            list: c("#F8F5F0"),
            sheet: c("#FFFDF9"),
            card: c("#EBE5DB"),
            ink,
            ink_soft: c("#6F665B"),
            ink_faint: c("#9B9285"),
            line: c("#E2DCD1"),
            line_soft: c("#ECE7DE"),
            accent,
            accent_hover: c("#A34720"),
            accent_press: c("#8F3D1B"),
            accent_soft: c("#F6E5D9"),
            accent_ink: c("#FFF9F4"),
            danger,
            danger_soft: c("#FBE9E6"),
            ok: c("#2E8058"),
            warn: c("#B7791F"),
            chip: c("#E9E3D9"),
            shadow: c("#3A2E21").alpha(0.16),
            code_bg: c("#F2EADC"),
            code_block_bg: c("#F6F0E6"),
            quote_bar: c("#D3A98F"),
            marker: c("#9B9285"),
        }
    }
}

pub mod type_ {
    use rune::TextStyle;

    pub const COLUMN_TITLE: TextStyle = TextStyle::new(20.0, 600.0).lh(26.0).tracking(-0.35);
    pub const HERO: TextStyle = TextStyle::new(24.0, 600.0).lh(31.0).tracking(-0.4);
    pub const BRAND: TextStyle = TextStyle::new(15.0, 600.0).tracking(-0.2);
    pub const SECTION: TextStyle = TextStyle::new(10.5, 600.0).tracking(0.9);
    pub const LABEL: TextStyle = TextStyle::new(12.5, 500.0);
    pub const LABEL_STRONG: TextStyle = TextStyle::new(12.5, 600.0);
    pub const TINY: TextStyle = TextStyle::new(11.0, 500.0);
    pub const SMALL: TextStyle = TextStyle::new(11.5, 400.0);
    pub const LIST_TITLE: TextStyle = TextStyle::new(14.5, 600.0).lh(19.0).tracking(-0.15);
    pub const LIST_SNIPPET: TextStyle = TextStyle::new(12.5, 400.0).lh(18.0);
    pub const NOTE_TITLE: TextStyle = TextStyle::new(28.0, 600.0).lh(35.0).tracking(-0.6);
    pub const EDITOR: TextStyle = TextStyle::new(15.5, 400.0).lh(26.0).tracking(-0.03);
    pub const DIALOG_TITLE: TextStyle = TextStyle::new(18.0, 600.0).lh(24.0).tracking(-0.2);
    pub const DIALOG_BODY: TextStyle = TextStyle::new(13.0, 400.0).lh(20.0);
    pub const MONO: TextStyle = TextStyle::new(11.5, 500.0).mono();
}

pub fn icon_path(d: &'static str, size: f32, color: Color) -> El {
    icon_path_stroke(d, size, color, 1.75)
}

pub fn icon_path_stroke(d: &'static str, size: f32, color: Color, stroke: f32) -> El {
    let shape = Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg(d, stroke, LineCap::Round, color);
    canvas(shape).size(size, size)
}

// Icon path catalog (24 x 24, stroke icons in the spirit of Lucide).
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const SEARCH: &str = "M21 21l-4.3-4.3M11 19a8 8 0 1 1 0-16 8 8 0 0 1 0 16z";
pub const FOLDER: &str =
    "M3 7a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z";
pub const FOLDER_OPEN: &str = "M3 7a2 2 0 0 1 2-2h4l2 3h7a2 2 0 0 1 2 2v1M3 18V7M3 18l2.1-6.1A2 2 0 0 1 7 10.5h14l-2.1 6.1A2 2 0 0 1 17 18H4.8A1.8 1.8 0 0 1 3 16.2V18z";
pub const CHEVRON_RIGHT: &str = "M9 6l6 6-6 6";
pub const CHEVRON_DOWN: &str = "M6 9l6 6 6-6";
pub const TRASH: &str =
    "M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3";
pub const REFRESH: &str = "M21 12a9 9 0 0 1-15.5 6.2M3 12a9 9 0 0 1 15.5-6.2M18 3v5h-5M6 21v-5h5";
pub const PENCIL: &str = "M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z";
pub const EYE: &str =
    "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z";
pub const LINK: &str = "M10 13a5 5 0 0 0 7.1 0l2-2a5 5 0 0 0-7.1-7.1l-1.1 1.1M14 11a5 5 0 0 0-7.1 0l-2 2a5 5 0 0 0 7.1 7.1l1.1-1.1";
pub const CODE: &str = "M8 9l-4 3 4 3M16 9l4 3-4 3M13 5l-2 14";
pub const LIST: &str = "M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01";
pub const LIST_ORDERED: &str =
    "M10 6h11M10 12h11M10 18h11M4 6h1v4M4 10h2M6 18H4c0-1 2-2 2-3s-1-1.5-2-1";
pub const QUOTE: &str = "M9.5 11H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h3.5a1 1 0 0 1 1 1v4c0 3-1.5 5-3.5 6M19 11h-4.5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1H18a1 1 0 0 1 1 1v4c0 3-1.5 5-3.5 6";
pub const X: &str = "M6 6l12 12M18 6L6 18";
pub const CHECK: &str = "M5 12l5 5L20 7";
pub const FOLDER_INPUT: &str = "M3 7a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7zM10 13h6M14 11l2 2-2 2";
pub const ALERT: &str = "M12 9v4M12 17h.01M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z";
pub const LOCK: &str = "M5 11h14a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2zM7 11V7a5 5 0 0 1 10 0v4";
pub const NOTE: &str =
    "M4 5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5zM8 8h8M8 12h8M8 16h5";
