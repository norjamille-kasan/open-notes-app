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
    Paper,
    Sepia,
    Graphite,
    Midnight,
    Nord,
    Carbon,
}

impl Theme {
    pub const ALL: [Theme; 9] = [
        Theme::System,
        Theme::Light,
        Theme::Dark,
        Theme::Paper,
        Theme::Sepia,
        Theme::Graphite,
        Theme::Midnight,
        Theme::Nord,
        Theme::Carbon,
    ];

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light | Self::Paper | Self::Sepia | Self::Graphite => false,
            Self::Dark | Self::Midnight | Self::Nord | Self::Carbon => true,
        }
    }

    pub fn color_scheme(self) -> ColorScheme {
        match self {
            Self::System => ColorScheme::System,
            Self::Light | Self::Paper | Self::Sepia | Self::Graphite => ColorScheme::Light,
            Self::Dark | Self::Midnight | Self::Nord | Self::Carbon => ColorScheme::Dark,
        }
    }

    pub fn palette(self, system_dark: bool) -> Palette {
        palette_for(self, system_dark)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::Paper => "Paper",
            Self::Sepia => "Sepia",
            Self::Graphite => "Graphite",
            Self::Midnight => "Midnight",
            Self::Nord => "Nord",
            Self::Carbon => "Carbon",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::System => "Light by day, Dark at night.",
            Self::Light => "Warm paper and ember accent.",
            Self::Dark => "Ink and ember for night.",
            Self::Paper => "Warm off-white, classic notebook.",
            Self::Sepia => "Soft paper tones, easy on the eyes.",
            Self::Graphite => "Cool greys, crisp contrast.",
            Self::Midnight => "Deep blue-black, calm focus.",
            Self::Nord => "Arctic slate and frost blues.",
            Self::Carbon => "Near-black, high contrast.",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Paper => "paper",
            Self::Sepia => "sepia",
            Self::Graphite => "graphite",
            Self::Midnight => "midnight",
            Self::Nord => "nord",
            Self::Carbon => "carbon",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "paper" => Some(Self::Paper),
            "sepia" => Some(Self::Sepia),
            "graphite" => Some(Self::Graphite),
            "midnight" => Some(Self::Midnight),
            "nord" => Some(Self::Nord),
            "carbon" => Some(Self::Carbon),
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
    pub shadow: Color,
    pub code_bg: Color,
    pub code_block_bg: Color,
    pub quote_bar: Color,
    pub marker: Color,
}

fn c(s: &str) -> Color {
    hex(s).unwrap_or(Color::WHITE)
}

pub fn palette_for(theme: Theme, system_dark: bool) -> Palette {
    match theme {
        Theme::System => palette(system_dark),
        Theme::Light => palette(false),
        Theme::Dark => palette(true),
        Theme::Paper => paper_palette(),
        Theme::Sepia => sepia_palette(),
        Theme::Graphite => graphite_palette(),
        Theme::Midnight => midnight_palette(),
        Theme::Nord => nord_palette(),
        Theme::Carbon => carbon_palette(),
    }
}

fn paper_palette() -> Palette {
    let mut p = palette(false);
    p.bg = c("#F3EEE3");
    p.sidebar = c("#F8F3E9");
    p.sheet = c("#FFFCF4");
    p.card = c("#EDE5D6");
    p.ink = c("#2B241B");
    p.ink_soft = c("#6A5F50");
    p.ink_faint = c("#988C7A");
    p.line = c("#E1D7C4");
    p.line_soft = c("#EDE4D3");
    p.accent = c("#A8552F");
    p.accent_hover = c("#964A26");
    p.accent_press = c("#823F1F");
    p.accent_soft = c("#F4E3D5");
    p.accent_ink = c("#FFF9F2");
    p.code_bg = c("#F1E8D8");
    p.code_block_bg = c("#F8F2E7");
    p.quote_bar = c("#D6B49A");
    p.marker = c("#9A8B76");
    p
}

fn sepia_palette() -> Palette {
    let mut p = palette(false);
    p.bg = c("#EFE3CE");
    p.sidebar = c("#F3E9D8");
    p.sheet = c("#FBF4E4");
    p.card = c("#E8DAC0");
    p.ink = c("#3A2E20");
    p.ink_soft = c("#6F5D45");
    p.ink_faint = c("#A08B6D");
    p.line = c("#D9C8AC");
    p.line_soft = c("#EADCC4");
    p.accent = c("#9B5A2D");
    p.accent_hover = c("#8A4E25");
    p.accent_press = c("#77421E");
    p.accent_soft = c("#F1E0C8");
    p.accent_ink = c("#FFF8EC");
    p.code_bg = c("#EADCC2");
    p.code_block_bg = c("#F3E9D4");
    p.quote_bar = c("#C7A67F");
    p.marker = c("#8B7658");
    p
}

fn graphite_palette() -> Palette {
    let mut p = palette(false);
    p.bg = c("#ECEFF2");
    p.sidebar = c("#F2F5F8");
    p.sheet = c("#FBFCFE");
    p.card = c("#E4E8ED");
    p.ink = c("#1E242C");
    p.ink_soft = c("#57616D");
    p.ink_faint = c("#8A94A1");
    p.line = c("#D4DAE1");
    p.line_soft = c("#E6EAEF");
    p.accent = c("#3D6B8E");
    p.accent_hover = c("#335D7D");
    p.accent_press = c("#2A4E69");
    p.accent_soft = c("#DDEAF4");
    p.accent_ink = c("#F7FBFF");
    p.code_bg = c("#E4EAF0");
    p.code_block_bg = c("#F1F4F8");
    p.quote_bar = c("#9FB2C3");
    p.marker = c("#7E8895");
    p.shadow = c("#1F2933").alpha(0.16);
    p
}

fn midnight_palette() -> Palette {
    let mut p = palette(true);
    p.bg = c("#0B111C");
    p.sidebar = c("#101826");
    p.sheet = c("#141E30");
    p.card = c("#1D2A42");
    p.ink = c("#E9EFFA");
    p.ink_soft = c("#9BABC4");
    p.ink_faint = c("#6C7D98");
    p.line = c("#283550");
    p.line_soft = c("#1D2A40");
    p.accent = c("#7C9BFF");
    p.accent_hover = c("#93ADFF");
    p.accent_press = c("#6884E6");
    p.accent_soft = p.accent.alpha(0.16);
    p.accent_ink = c("#0A1020");
    p.danger = c("#F58A8A");
    p.danger_soft = p.danger.alpha(0.14);
    p.ok = c("#6BC7A3");
    p.warn = c("#E6BC72");
    p.shadow = c("#000000").alpha(0.5);
    p.code_bg = c("#1B2740");
    p.code_block_bg = c("#0F1726");
    p.quote_bar = c("#4C6191");
    p.marker = c("#9BABC4");
    p
}

fn nord_palette() -> Palette {
    let mut p = palette(true);
    p.bg = c("#2E3440");
    p.sidebar = c("#353C4A");
    p.sheet = c("#3B4252");
    p.card = c("#434C5E");
    p.ink = c("#ECEFF4");
    p.ink_soft = c("#D8DEE9");
    p.ink_faint = c("#A6B0C0");
    p.line = c("#4C566A");
    p.line_soft = c("#3A4252");
    p.accent = c("#88C0D0");
    p.accent_hover = c("#9AD0DD");
    p.accent_press = c("#76AAB8");
    p.accent_soft = p.accent.alpha(0.18);
    p.accent_ink = c("#26303D");
    p.danger = c("#BF616A");
    p.danger_soft = p.danger.alpha(0.18);
    p.ok = c("#A3BE8C");
    p.warn = c("#EBCB8B");
    p.shadow = c("#000000").alpha(0.35);
    p.code_bg = c("#434C5E");
    p.code_block_bg = c("#2E3440");
    p.quote_bar = c("#81A1C1");
    p.marker = c("#D8DEE9");
    p
}

fn carbon_palette() -> Palette {
    let mut p = palette(true);
    p.bg = c("#0A0A0A");
    p.sidebar = c("#101010");
    p.sheet = c("#151515");
    p.card = c("#202020");
    p.ink = c("#F5F5F5");
    p.ink_soft = c("#B3B3B3");
    p.ink_faint = c("#7C7C7C");
    p.line = c("#2D2D2D");
    p.line_soft = c("#202020");
    p.accent = c("#7FB2FF");
    p.accent_hover = c("#96C2FF");
    p.accent_press = c("#6A9AE6");
    p.accent_soft = p.accent.alpha(0.16);
    p.accent_ink = c("#06101F");
    p.danger = c("#FF6B6B");
    p.danger_soft = p.danger.alpha(0.14);
    p.ok = c("#5CD68A");
    p.warn = c("#F0C36A");
    p.shadow = c("#000000").alpha(0.6);
    p.code_bg = c("#232323");
    p.code_block_bg = c("#0F0F0F");
    p.quote_bar = c("#5C5C5C");
    p.marker = c("#B3B3B3");
    p
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        let ink = c("#F2EDE3");
        let accent = c("#E68A5C");
        let danger = c("#F08A7E");
        Palette {
            bg: c("#12110F"),
            sidebar: c("#181614"),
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

    pub const HERO: TextStyle = TextStyle::new(24.0, 600.0).lh(31.0).tracking(-0.4);
    pub const BRAND: TextStyle = TextStyle::new(15.0, 600.0).tracking(-0.2);
    pub const SECTION: TextStyle = TextStyle::new(10.5, 600.0).tracking(0.9);
    pub const LABEL: TextStyle = TextStyle::new(12.5, 500.0);
    pub const LABEL_STRONG: TextStyle = TextStyle::new(12.5, 600.0);
    pub const TINY: TextStyle = TextStyle::new(11.0, 500.0);
    pub const SMALL: TextStyle = TextStyle::new(11.5, 400.0);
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
pub const PALETTE: &str = "M12 3a9 9 0 0 0 0 18h1.5a2.5 2.5 0 0 0 0-5H12a2 2 0 0 1 0-4h4a5 5 0 0 0 0-10h-4zM7.5 10.5h.01M10 7h.01M14 7h.01M17 10h.01";
