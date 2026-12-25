use super::*;
use std::cell::Cell;
pub const SPACE: i32 = 8;
pub const CONTROL: i32 = 8;
pub const PANEL: i32 = 12;
pub const BODY: i32 = 14;
pub const SMALL: i32 = 13;
pub const TITLE: i32 = 24;
pub const HEADING: i32 = 16;
pub const BRAND: i32 = 19;
pub const TILE: i32 = 26;
pub const ENTER: f32 = 0.15;
pub const EXIT: f32 = 0.18;
pub const MOTION_SECONDS: [f32; 3] = [0.12, 0.16, 0.20];
pub const SHADOW_TINT: f32 = 0.075;
pub const SHADOW_LAYERS: i32 = 6;
pub const SHADOW_STEP: f32 = 1.0;
pub const DOCK_HOVER_GROW: f32 = 0.25;
pub const DOCK_HOVER_LIFT: f32 = 36.0;
pub const DOCK_TILE_RADIUS: f32 = 15.0;
pub const DOCK_DOT_RADIUS: f32 = 1.75;
pub const DOCK_LABEL_TOP: f32 = 68.0;
pub const DOCK_LABEL_BOTTOM: f32 = 101.0;
pub const MODE: usize = 1040;
pub const OPACITY: usize = 1043;
pub const RADIUS: usize = 1044;
pub const BORDER: usize = 1045;
pub const RESET: usize = 1047;
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}
pub const MODES: [Mode; 3] = [Mode::System, Mode::Light, Mode::Dark];
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Style {
    pub preset: StringId,
    pub dark: Option<bool>,
    pub fill: u32,
    pub edge: u32,
    pub shadow: u8,
    pub icon: u8,
    pub gap: u8,
    pub padding: u8,
    pub custom: u32,
    pub flat: bool,
    pub mode: Mode,
    pub opacity: u8,
    pub radius: u8,
    pub border: bool,
}
impl Style {
    pub fn dock_changed(self, other: Self) -> bool {
        Self {
            mode: other.mode,
            ..self
        } != other
    }
}
impl Default for Style {
    fn default() -> Self {
        Self {
            mode: Mode::System,
            preset: StringId::Legacy,
            dark: None,
            fill: 0,
            edge: 0,
            shadow: 16,
            icon: 40,
            gap: 20,
            padding: 12,
            custom: 0,
            flat: false,
            opacity: 65,
            radius: 18,
            border: true,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: u32,
    pub panel: u32,
    pub hover: u32,
    pub line: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub error: u32,
    #[allow(dead_code)] // Reserved for affirmative status messages.
    pub success: u32,
    pub on: u32,
    pub shadow: u32,
}
pub const fn c(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
const DARK: Colors = Colors {
    bg: c(0x101218),
    panel: c(0x191c24),
    hover: c(0x222630),
    line: c(0x303642),
    text: c(0xe8ecf4),
    muted: c(0x929bad),
    accent: c(0x748cfa),
    error: c(0xf07885),
    success: c(0x48c9b0),
    on: c(0x101218),
    shadow: c(0x000000),
};
const LIGHT: Colors = Colors {
    bg: c(0xf3f5f8),
    panel: c(0xffffff),
    hover: c(0xe9edf4),
    line: c(0xdce1e9),
    text: c(0x202633),
    muted: c(0x697386),
    accent: c(0x526de0),
    error: c(0xcf4255),
    success: c(0x168572),
    on: c(0xffffff),
    shadow: c(0x202633),
};
thread_local! {
pub static STYLE:Cell<Style>=Cell::new(Style::default());
pub static DARK_MODE:Cell<bool>=const{Cell::new(false)};
}
pub fn palette(dark: bool) -> Colors {
    if dark { DARK } else { LIGHT }
}
pub fn colors() -> Colors {
    if DARK_MODE.get() { DARK } else { LIGHT }
}
pub fn radius() -> f32 {
    STYLE.get().radius.min(30) as f32
}
/// Dock radius follows the configured value but never exceeds half of the
/// panel height, so short dock layouts stay a pill instead of clipping.
pub fn dock_radius(height: f32) -> f32 {
    radius().min((height * 0.5).max(0.0))
}
/// Convert one of the theme's packed colours (see `c`) into a Direct2D colour.
pub fn brush_color(
    color: u32,
    alpha: f32,
) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
    windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
        r: (color & 0xff) as f32 / 255.0,
        g: ((color >> 8) & 0xff) as f32 / 255.0,
        b: ((color >> 16) & 0xff) as f32 / 255.0,
        a: alpha.clamp(0.0, 1.0),
    }
}
pub fn apply(style: Style) {
    STYLE.set(style);
    DARK_MODE.set(is_dark(style.mode));
}
pub fn is_dark(mode: Mode) -> bool {
    use windows::Win32::System::Registry::*;
    use windows::core::w;
    match mode {
        Mode::Dark => true,
        Mode::Light => false,
        Mode::System => unsafe {
            let mut light = 1u32;
            let mut bytes = 4;
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut light as *mut u32).cast()),
                Some(&mut bytes),
            );
            light == 0
        },
    }
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    [0u32, 8, 16]
        .into_iter()
        .map(|i| {
            ((((a >> i) & 255) as f32 * (1. - t) + ((b >> i) & 255) as f32 * t).round() as u32) << i
        })
        .sum()
}
pub fn surface(pressed: bool, hot: bool, selected: bool, disabled: bool) -> u32 {
    let p = colors();
    if disabled {
        p.bg
    } else if pressed {
        mix(p.panel, p.accent, 0.21)
    } else if selected {
        mix(p.panel, p.accent, 0.12)
    } else if hot {
        p.hover
    } else {
        p.panel
    }
}

pub const PRESET: usize = 1100;
pub const FILL: usize = 1130;
pub const EDGE: usize = 1131;
pub const SHADOW_ID: usize = 1132;
pub const ICON: usize = 1133;
pub const GAP: usize = 1134;
pub const PAD: usize = 1135;
pub const SAVE: usize = 1136;
pub const CUSTOM_DELETE: usize = 1207;
pub const CUSTOM: usize = 3000;
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum StringId {
    #[default]
    Legacy,
    Obsidian,
    Frosted,
    Invisible,
    Midnight,
    Graphite,
    Aurora,
    Ivory,
    MistBlue,
    ClassicMetal,
    FloatingPill,
}
use StringId::*;
pub struct Preset {
    pub id: StringId,
    pub name: &'static str,
    pub stops: [u32; 3],
    pub dark: bool,
    pub opacity: u8,
    pub radius: u8,
    pub edge: u32,
    pub edge_alpha: u8,
    pub shadow: u8,
    pub icon: u8,
    pub gap: u8,
    pub padding: u8,
    pub vertical: bool,
}
macro_rules! preset {
    ($id:ident,$name:literal,$a:expr,$b:expr,$d:expr,$dark:expr,$opacity:expr,$radius:expr,$edge:expr,$alpha:expr,$shadow:expr,$icon:expr,$gap:expr,$padding:expr,$vertical:expr) => {
        Preset {
            id: $id,
            name: $name,
            stops: [c($a), c($b), c($d)],
            dark: $dark,
            opacity: $opacity,
            radius: $radius,
            edge: c($edge),
            edge_alpha: $alpha,
            shadow: $shadow,
            icon: $icon,
            gap: $gap,
            padding: $padding,
            vertical: $vertical,
        }
    };
}
pub const PRESETS: [Preset; 10] = [
    preset!(
        Obsidian,
        "曜石玻璃",
        0x191c24,
        0x191c24,
        0x191c24,
        true,
        68,
        18,
        0xffffff,
        16,
        16,
        40,
        20,
        12,
        false
    ),
    preset!(
        Frosted,
        "冰晶玻璃",
        0xf3f5f8,
        0xf3f5f8,
        0xf3f5f8,
        false,
        62,
        18,
        0xffffff,
        65,
        10,
        40,
        20,
        12,
        false
    ),
    preset!(
        Invisible,
        "极简透明",
        0,
        0,
        0,
        false,
        0,
        0,
        0,
        0,
        0,
        42,
        18,
        12,
        false
    ),
    preset!(
        Midnight,
        "午夜蓝",
        0x233754,
        0x1a2a44,
        0x111d33,
        true,
        88,
        16,
        0x829abf,
        24,
        18,
        40,
        18,
        14,
        true
    ),
    preset!(
        Graphite,
        "石墨黑",
        0x24262a,
        0x24262a,
        0x24262a,
        true,
        96,
        12,
        0xffffff,
        0,
        12,
        38,
        16,
        12,
        false
    ),
    preset!(
        Aurora, "极光", 0x344c69, 0x554b70, 0x2d6265, true, 82, 20, 0xdce8ff, 22, 14, 40, 22, 16,
        false
    ),
    preset!(
        Ivory,
        "奶油白",
        0xf7f0e3,
        0xf7f0e3,
        0xf7f0e3,
        false,
        94,
        14,
        0xb9a88c,
        32,
        10,
        40,
        18,
        14,
        false
    ),
    preset!(
        MistBlue,
        "雾霾蓝",
        0xdce8f2,
        0xc9d9e6,
        0xb6c9da,
        false,
        84,
        22,
        0xf6faff,
        52,
        12,
        40,
        20,
        16,
        true
    ),
    preset!(
        ClassicMetal,
        "经典金属",
        0xf0f2f4,
        0xb7bec6,
        0xd4d9de,
        false,
        100,
        8,
        0x697480,
        48,
        16,
        36,
        16,
        10,
        true
    ),
    preset!(
        FloatingPill,
        "悬浮胶囊",
        0x222630,
        0x222630,
        0x222630,
        true,
        90,
        30,
        0xffffff,
        12,
        20,
        40,
        22,
        24,
        false
    ),
];
pub fn preset(s: Style) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == s.preset)
}
pub fn select(s: Style, p: &Preset) -> Style {
    Style {
        preset: p.id,
        dark: Some(p.dark),
        fill: p.stops[0],
        edge: p.edge,
        opacity: p.opacity,
        radius: p.radius,
        border: p.edge_alpha > 0,
        shadow: p.shadow,
        icon: p.icon,
        gap: p.gap,
        padding: p.padding,
        custom: 0,
        flat: false,
        ..s
    }
}
pub fn legacy(mut s: Style) -> Style {
    let dark = is_dark(s.mode);
    let p = palette(dark);
    s.dark = Some(dark);
    s.fill = p.bg;
    s.edge = p.line;
    s
}
pub fn dock_colors() -> Colors {
    let s = STYLE.get();
    let mut p = palette(s.dark.unwrap_or(false));
    p.bg = s.fill;
    p.line = s.edge;
    p
}
pub fn gradient(s: Style) -> Option<&'static Preset> {
    preset(s).filter(|p| !s.flat && p.stops[0] != p.stops[2])
}
pub fn limits(s: Style, id: usize) -> (i32, i32, i32) {
    match id {
        OPACITY => (0, 100, s.opacity as i32),
        RADIUS => (0, 30, s.radius as i32),
        SHADOW_ID => (0, 30, s.shadow as i32),
        ICON => (24, 48, s.icon as i32),
        GAP => (4, 32, s.gap as i32),
        _ => (4, 32, s.padding as i32),
    }
}
pub fn slider(id: usize) -> bool {
    matches!(id, OPACITY | RADIUS | SHADOW_ID | ICON | GAP | PAD)
}
pub fn adjust(s: &mut Style, id: usize, value: isize) {
    let (lo, hi, _) = limits(*s, id);
    let v = value.clamp(lo as isize, hi as isize) as u8;
    match id {
        OPACITY => s.opacity = v,
        RADIUS => s.radius = v,
        SHADOW_ID => s.shadow = v,
        ICON => s.icon = v,
        GAP => s.gap = v,
        PAD => s.padding = v,
        FILL => {
            s.fill = value as u32 & 0xffffff;
            s.flat = true;
            s.dark = Some((s.fill & 255) + 2 * ((s.fill >> 8) & 255) + (s.fill >> 16) < 520)
        }
        EDGE => s.edge = value as u32 & 0xffffff,
        _ => {}
    }
}
pub fn validate(s: &mut Style) {
    for id in [OPACITY, RADIUS, SHADOW_ID, ICON, GAP, PAD] {
        adjust(s, id, limits(*s, id).2 as isize)
    }
    s.fill &= 0xffffff;
    s.edge &= 0xffffff;
}
