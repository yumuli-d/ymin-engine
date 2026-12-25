use super::*;
use std::cell::RefCell;
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
pub(super) const MANAGE: usize = 511;
pub(super) const EDIT: usize = 512;

const EVENT: u32 = WM_APP + 83;
enum WidgetEvent {
    Pointer(u32),
    DpiChanged,
    ContextMenu,
}
struct WidgetScheduler;
impl WidgetScheduler {
    fn delay(now: windows::Win32::Foundation::SYSTEMTIME) -> u32 {
        1000 - now.wMilliseconds as u32 + (59 - now.wSecond as u32) * 1000
    }
}
const TICK: usize = 71;
const SAVE: usize = 72;
const WAVE_TICK: usize = 73;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum ClockLayout {
    #[default]
    Minimal,
    Classic,
    Horizontal,
    Card,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum WaveStyle {
    /// Mirrored around the horizontal centre line.
    #[default]
    Mirror,
    /// Bars growing upward from the bottom edge.
    Bars,
    /// A matrix of discrete dots.
    Dots,
    /// A continuous smooth curve.
    Curve,
    /// Two layered spectrum ribbons.
    Dual,
    /// A radial spectrum around a ring.
    Ring,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum WavePalette {
    #[default]
    BluePurple,
    CyanBlue,
    White,
    FogPurple,
    Glacier,
    Sunset,
    Moonlight,
    Lime,
    Dream,
    WarmSand,
    Neon,
    Aurora,
    SeaSalt,
    Rose,
    Custom,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum WaveBand {
    #[default]
    Full,
    Low,
    Mid,
    High,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum SilenceMode {
    #[default]
    Baseline,
    Hidden,
    Breath,
}
fn wave_palette_colors(palette: WavePalette) -> (u32, u32) {
    match palette {
        WavePalette::BluePurple => (theme::c(0x7B86FF), theme::c(0xB07CFF)),
        WavePalette::CyanBlue => (theme::c(0x46D8D4), theme::c(0x4D9BFF)),
        WavePalette::White => (theme::c(0xFFFFFF), theme::c(0xB7C4D9)),
        WavePalette::FogPurple => (theme::c(0xC4B5FD), theme::c(0x93C5FD)),
        WavePalette::Glacier => (theme::c(0xA5F3FC), theme::c(0x7DD3FC)),
        WavePalette::Sunset => (theme::c(0xFB7185), theme::c(0xFDBA74)),
        WavePalette::Moonlight => (theme::c(0xE2E8F0), theme::c(0x94A3B8)),
        WavePalette::Lime => (theme::c(0xBEF264), theme::c(0x34D399)),
        WavePalette::Dream => (theme::c(0xC084FC), theme::c(0xF0ABFC)),
        WavePalette::WarmSand => (theme::c(0xFDE68A), theme::c(0xF59E0B)),
        WavePalette::Neon => (theme::c(0x22D3EE), theme::c(0xA855F7)),
        WavePalette::Aurora => (theme::c(0x5EEAD4), theme::c(0x818CF8)),
        WavePalette::SeaSalt => (theme::c(0x99F6E4), theme::c(0xBAE6FD)),
        WavePalette::Rose => (theme::c(0xF9A8D4), theme::c(0xFB7185)),
        WavePalette::Custom => (theme::c(0x7B86FF), theme::c(0xB07CFF)),
    }
}
fn clock_layout_name(layout: ClockLayout) -> &'static str {
    match layout {
        ClockLayout::Minimal => "极简透明",
        ClockLayout::Classic => "经典上下",
        ClockLayout::Horizontal => "横向布局",
        ClockLayout::Card => "卡片布局",
    }
}
fn wave_style_name(style: WaveStyle) -> &'static str {
    match style {
        WaveStyle::Mirror => "镜像频谱",
        WaveStyle::Bars => "单向频谱",
        WaveStyle::Dots => "圆点矩阵",
        WaveStyle::Curve => "流动曲线",
        WaveStyle::Dual => "双层波形",
        WaveStyle::Ring => "环形频谱",
    }
}
fn wave_palette_name(palette: WavePalette) -> &'static str {
    match palette {
        WavePalette::BluePurple => "蓝紫",
        WavePalette::CyanBlue => "青蓝",
        WavePalette::White => "纯白",
        WavePalette::FogPurple => "雾紫",
        WavePalette::Glacier => "冰川",
        WavePalette::Sunset => "落日",
        WavePalette::Moonlight => "月光",
        WavePalette::Lime => "青柠",
        WavePalette::Dream => "梦境",
        WavePalette::WarmSand => "暖砂",
        WavePalette::Neon => "霓虹",
        WavePalette::Aurora => "极光",
        WavePalette::SeaSalt => "海盐",
        WavePalette::Rose => "玫瑰",
        WavePalette::Custom => "自定义",
    }
}
fn wave_band_name(band: WaveBand) -> &'static str {
    match band {
        WaveBand::Full => "全频段",
        WaveBand::Low => "低频增强",
        WaveBand::Mid => "中频突出",
        WaveBand::High => "高频突出",
    }
}
fn silence_name(mode: SilenceMode) -> &'static str {
    match mode {
        SilenceMode::Baseline => "细微基线",
        SilenceMode::Hidden => "完全隐藏",
        SilenceMode::Breath => "轻微呼吸",
    }
}
const WAVE_STYLES: [WaveStyle; 6] = [
    WaveStyle::Mirror,
    WaveStyle::Bars,
    WaveStyle::Dots,
    WaveStyle::Curve,
    WaveStyle::Dual,
    WaveStyle::Ring,
];
const WAVE_PALETTES: [WavePalette; 14] = [
    WavePalette::FogPurple,
    WavePalette::Glacier,
    WavePalette::Sunset,
    WavePalette::Moonlight,
    WavePalette::Lime,
    WavePalette::Dream,
    WavePalette::WarmSand,
    WavePalette::Neon,
    WavePalette::Aurora,
    WavePalette::SeaSalt,
    WavePalette::Rose,
    WavePalette::White,
    WavePalette::BluePurple,
    WavePalette::CyanBlue,
];
/// Unified per-instance appearance. Fields are shared by both widget kinds so
/// every instance owns its complete look and never borrows the settings theme.
/// All fields have serde defaults, so engine.json files from earlier versions
/// keep loading; the legacy `preset`, `end` and `shadow` fields are only kept
/// for that compatibility.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct WidgetTheme {
    preset: usize,
    font: String,
    size: i32,
    weight: i32,
    text: u32,
    bg: u32,
    end: u32,
    opacity: i32,
    radius: i32,
    border: i32,
    padding: i32,
    shadow: bool,
    accent: u32,
    align: TextAlign,
    layout: ClockLayout,
    gradient: bool,
    wave: WaveStyle,
    palette: WavePalette,
    color_a: u32,
    color_b: u32,
    bar_width: i32,
    bar_gap: i32,
    bar_radius: i32,
    gradient_angle: i32,
    wave_opacity: i32,
    glow: bool,
    max_amplitude: i32,
    dot_size: i32,
    dot_gap_y: i32,
    curve_smoothing: i32,
    ring_inner: i32,
    ring_line: i32,
    sensitivity: i32,
    smoothing: i32,
    falloff: i32,
    amplitude_contrast: i32,
    dynamic_range: i32,
    band: WaveBand,
    silence: SilenceMode,
}
impl Default for WidgetTheme {
    fn default() -> Self {
        let (color_a, color_b) = wave_palette_colors(WavePalette::BluePurple);
        Self {
            preset: 0,
            font: "Microsoft YaHei UI".into(),
            size: 56,
            weight: 600,
            text: theme::c(0xE8ECF4),
            bg: theme::c(0x101218),
            end: 0,
            opacity: 0,
            radius: 18,
            border: 0,
            padding: 12,
            shadow: false,
            accent: theme::c(0x748CFA),
            align: TextAlign::Center,
            layout: ClockLayout::Minimal,
            gradient: true,
            wave: WaveStyle::Mirror,
            palette: WavePalette::BluePurple,
            color_a,
            color_b,
            bar_width: 6,
            bar_gap: 4,
            bar_radius: 3,
            gradient_angle: 0,
            wave_opacity: 100,
            glow: false,
            max_amplitude: 85,
            dot_size: 4,
            dot_gap_y: 5,
            curve_smoothing: 55,
            ring_inner: 55,
            ring_line: 4,
            sensitivity: 100,
            smoothing: 45,
            falloff: 50,
            amplitude_contrast: 50,
            dynamic_range: 8,
            band: WaveBand::Full,
            silence: SilenceMode::Baseline,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct WidgetLayout {
    monitor: String,
    anchor: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    locked: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Clock {
    id: u64,
    kind: WidgetKind,
    enabled: bool,
    hidden: bool,
    layout: WidgetLayout,
    #[serde(default)]
    theme: WidgetTheme,
    #[serde(default)]
    seconds: bool,
    #[serde(default)]
    date: bool,
    #[serde(default)]
    weekday: bool,
    #[serde(default)]
    twelve: bool,
    #[serde(default)]
    format: usize,
    #[serde(default)]
    order: usize,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum WidgetKind {
    Clock,
    Wave,
}
struct WidgetRegistry;
impl WidgetRegistry {
    fn create(kind: WidgetKind, id: u64, index: usize) -> Clock {
        match kind {
            WidgetKind::Clock => Clock::new(id, index),
            WidgetKind::Wave => Clock::new_wave(id, index),
        }
    }
}
enum WidgetLifecycle {
    Disabled,
    Hidden,
    Visible,
}
#[derive(Clone, Copy, PartialEq)]
enum ClockHit {
    None,
    Move,
    Resize,
    Settings,
    Lock,
    Close,
}
struct ClockChrome {
    settings: D2D_RECT_F,
    lock: D2D_RECT_F,
    close: D2D_RECT_F,
    grip: D2D_RECT_F,
    resize: D2D_RECT_F,
}
/// Editing chrome is laid out in DIPs once; draw and hit-testing share it.
fn clock_chrome(w: f32, h: f32) -> ClockChrome {
    let size = 24_f32.min(w / 5.);
    let margin = 6_f32;
    let gap = 2_f32;
    let top = 6_f32;
    let button = |slot: i32| D2D_RECT_F {
        left: w - margin - slot as f32 * (size + gap) - size,
        top,
        right: w - margin - slot as f32 * (size + gap),
        bottom: top + size,
    };
    let close = button(0);
    let lock = button(1);
    let settings = button(2);
    ClockChrome {
        settings,
        lock,
        close,
        grip: D2D_RECT_F {
            left: margin,
            top,
            right: margin + size,
            bottom: top + size,
        },
        resize: D2D_RECT_F {
            left: w - margin - size,
            top: h - margin - size,
            right: w - margin,
            bottom: h - margin,
        },
    }
}
fn clock_contains(r: D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
fn clock_hit(x: f32, y: f32, w: f32, h: f32) -> ClockHit {
    let chrome = clock_chrome(w, h);
    if clock_contains(chrome.settings, x, y) {
        ClockHit::Settings
    } else if clock_contains(chrome.lock, x, y) {
        ClockHit::Lock
    } else if clock_contains(chrome.close, x, y) {
        ClockHit::Close
    } else if clock_contains(chrome.grip, x, y) {
        ClockHit::Move
    } else if clock_contains(chrome.resize, x, y) {
        ClockHit::Resize
    } else {
        ClockHit::None
    }
}
fn em_width(s: &str) -> f32 {
    s.chars()
        .map(|c| if c as u32 >= 0x2e80 { 1.08 } else { 0.62 })
        .sum()
}
unsafe fn text_format(
    factory: &windows::Win32::Graphics::DirectWrite::IDWriteFactory,
    font: &str,
    size: f32,
    weight: i32,
    align: TextAlign,
) -> windows::core::Result<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat> {
    use windows::Win32::Graphics::DirectWrite::*;
    let font = if font.trim().is_empty() {
        "Microsoft YaHei UI"
    } else {
        font
    };
    let font_name: Vec<u16> = font.encode_utf16().chain(std::iter::once(0)).collect();
    let format = factory.CreateTextFormat(
        windows::core::PCWSTR(font_name.as_ptr()),
        None,
        DWRITE_FONT_WEIGHT(weight.clamp(100, 900)),
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size.max(6.0),
        windows::core::w!("zh-CN"),
    )?;
    format.SetTextAlignment(match align {
        TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
        TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
        TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
    })?;
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
    Ok(format)
}
unsafe fn text_width(
    factory: &windows::Win32::Graphics::DirectWrite::IDWriteFactory,
    font: &str,
    text: &str,
    size: f32,
    weight: i32,
) -> windows::core::Result<f32> {
    use windows::Win32::Graphics::DirectWrite::*;
    let format = text_format(factory, font, size, weight, TextAlign::Left)?;
    let wide: Vec<u16> = text.encode_utf16().collect();
    let layout = factory.CreateTextLayout(&wide, &format, 8192.0, 4096.0)?;
    let mut metrics = DWRITE_TEXT_METRICS::default();
    layout.GetMetrics(&mut metrics)?;
    Ok(metrics
        .widthIncludingTrailingWhitespace
        .max(metrics.width)
        .max(0.0))
}
unsafe fn draw_edit_chrome(
    dc: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
    factory: &windows::Win32::Graphics::DirectWrite::IDWriteFactory,
    w: f32,
    h: f32,
    locked: bool,
    accent: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush,
    ink: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush,
) -> windows::core::Result<()> {
    use windows::Win32::Graphics::Direct2D::*;
    use windows::Win32::Graphics::DirectWrite::*;
    let rect = |left, top, right, bottom| D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    };
    let chrome = clock_chrome(w, h);
    dc.DrawRectangle(
        &rect(0.5, 0.5, (w - 0.5).max(0.5), (h - 0.5).max(0.5)),
        accent,
        1.,
        None,
    );
    let mut dot = D2D1_ELLIPSE {
        radiusX: 1.6,
        radiusY: 1.6,
        ..Default::default()
    };
    for (dx, dy) in [(0., 0.), (8., 0.), (0., 8.), (8., 8.)] {
        dot.point.X = chrome.grip.left + 4. + dx;
        dot.point.Y = chrome.grip.top + 4. + dy;
        dc.FillEllipse(&dot, accent);
    }
    let glyph_format = factory.CreateTextFormat(
        windows::core::w!("Segoe MDL2 Assets"),
        None,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        12.,
        windows::core::w!("zh-CN"),
    )?;
    glyph_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    glyph_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    for (glyph, area) in [
        ("\u{e713}", chrome.settings),
        (if locked { "\u{e72e}" } else { "\u{e785}" }, chrome.lock),
        ("\u{e8bb}", chrome.close),
    ] {
        let text: Vec<u16> = glyph.encode_utf16().collect();
        dc.DrawText(
            &text,
            &glyph_format,
            &area,
            ink,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
    for i in 0..3 {
        let offset = 5. + i as f32 * 5.;
        dc.FillRectangle(
            &rect(
                chrome.resize.right - 3. - offset,
                chrome.resize.bottom - 3. - offset,
                chrome.resize.right - offset,
                chrome.resize.bottom - offset,
            ),
            accent,
        );
    }
    Ok(())
}
unsafe fn wave_brush(
    dc: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
    a: u32,
    b: u32,
    area: D2D_RECT_F,
    alpha: f32,
    angle_deg: f32,
) -> windows::core::Result<windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush> {
    use windows::Win32::Graphics::Direct2D::Common::*;
    use windows::Win32::Graphics::Direct2D::*;
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: theme::brush_color(a, alpha),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: theme::brush_color(b, alpha),
        },
    ];
    let target: ID2D1RenderTarget = dc.cast()?;
    let collection =
        target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
    let mut props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
    let angle = angle_deg.to_radians();
    let (sn, cs) = angle.sin_cos();
    let cx = (area.left + area.right) * 0.5;
    let cy = (area.top + area.bottom) * 0.5;
    let half = ((area.right - area.left) * cs.abs() + (area.bottom - area.top) * sn.abs()) * 0.5;
    props.startPoint.X = cx - cs * half;
    props.startPoint.Y = cy - sn * half;
    props.endPoint.X = cx + cs * half;
    props.endPoint.Y = cy + sn * half;
    target.CreateLinearGradientBrush(&props, None, &collection)
}
fn curve_value(values: &[f32], t: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    if values.len() == 1 {
        return values[0];
    }
    let x = t.clamp(0.0, 1.0) * (values.len() - 1) as f32;
    let i = (x.floor() as usize).min(values.len() - 2);
    let f = x - i as f32;
    let p0 = values[i.saturating_sub(1)];
    let p1 = values[i];
    let p2 = values[i + 1];
    let p3 = values[(i + 2).min(values.len() - 1)];
    let v = 0.5
        * ((2.0 * p1)
            + (-p0 + p2) * f
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f
            + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f * f * f);
    v.clamp(0.0, 1.0)
}
#[derive(Clone, Copy)]
enum WavePrim {
    Bar {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        alpha: f32,
    },
    Dot {
        cx: f32,
        cy: f32,
        r: f32,
        alpha: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        w: f32,
        alpha: f32,
    },
}
struct WaveRuntime {
    last: std::time::Instant,
    values: Vec<f32>,
    baseline: Vec<f32>,
    was_silent: bool,
}
thread_local! {
    static WAVE_RUNTIME: RefCell<std::collections::HashMap<u64, WaveRuntime>> =
        RefCell::new(std::collections::HashMap::new());
}
fn band_weight(band: WaveBand, freq: f32) -> f32 {
    let l = (freq.max(1.0) / 1000.0).log2();
    match band {
        WaveBand::Full => 1.0,
        WaveBand::Low => 1.0 + 0.9 * (-((l + 3.2) * (l + 3.2)) / 2.0).exp(),
        WaveBand::Mid => 1.0 + 0.9 * (-(l * l) / 1.4).exp(),
        WaveBand::High => 1.0 + 1.0 * (-((l - 2.7) * (l - 2.7)) / 1.6).exp(),
    }
}
fn band_sample(values: &[f32], t: f32) -> f32 {
    let n = values.len();
    if n == 0 {
        return 0.0;
    }
    let pos = t.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = pos.floor() as usize;
    let f = pos - i as f32;
    let a = values[i.min(n - 1)];
    let b = values[(i + 1).min(n - 1)];
    a + (b - a) * f
}
fn resample(values: &[f32], count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| band_sample(values, (i as f32 + 0.5) / count.max(1) as f32))
        .collect()
}
fn curve_sample(values: &[f32], t: f32, smoothing: f32) -> f32 {
    let linear = band_sample(values, t);
    if smoothing <= 0.01 {
        linear
    } else {
        linear + (curve_value(values, t) - linear) * smoothing.clamp(0.0, 1.0)
    }
}
/// Apply per-instance sensitivity, band weights and attack/release smoothing to
/// the shared spectrum. Silence decoration is applied afterwards so it never
/// feeds the analysis state.
fn wave_spectrum(c: &Clock, key: u64) -> Vec<f32> {
    let th = &c.theme;
    let raw = audio::snapshot();
    let silent = audio::is_silent();
    let bands = audio::BANDS;
    let sensitivity = th.sensitivity.clamp(40, 250) as f32 / 100.0;
    let db_span = audio::DB_CEIL - audio::DB_FLOOR;
    let range = th.dynamic_range.clamp(2, 24) as f32;
    let contrast = th.amplitude_contrast.clamp(0, 100) as f32 / 100.0;
    // Contrast expands distance from the midpoint; sensitivity scales that
    // expansion without becoming an unbounded gain. Both stay in 0..1.
    let gain = (0.55 + contrast * 1.45) * (0.55 + 0.45 * sensitivity).clamp(0.5, 1.8);
    let gamma = 1.0 + contrast * 0.5;
    let mut db = vec![audio::DB_FLOOR; bands];
    if !silent {
        for (i, slot) in db.iter_mut().enumerate() {
            let w = band_weight(th.band, audio::band_center(i));
            let base = (raw.get(i).copied().unwrap_or(0.0) * w).clamp(0.0, 1.0);
            if base >= 0.035 {
                // Invert the analyser's dB->normalised mapping to get the
                // actual floating-point band level in dB.
                *slot = audio::DB_FLOOR + base.powf(1.0 / 0.85) * db_span;
            }
        }
    }
    let now = std::time::Instant::now();
    let mut out = WAVE_RUNTIME.with(|cell| {
        let mut map = cell.borrow_mut();
        let e = map.entry(key).or_insert_with(|| WaveRuntime {
            last: now,
            values: vec![0.0; bands],
            baseline: vec![f32::NAN; bands],
            was_silent: true,
        });
        if e.values.len() != bands {
            e.values = vec![0.0; bands];
            e.baseline = vec![f32::NAN; bands];
            e.was_silent = true;
        }
        let dt = (now - e.last).as_secs_f32().clamp(0.002, 0.08);
        e.last = now;
        let sm = th.smoothing.clamp(0, 100) as f32 / 100.0;
        let attack_ms = 18.0 + sm * 42.0;
        let release_ms = 60.0 + (100 - th.falloff.clamp(0, 100)) as f32 * 2.4 + sm * 20.0;
        let ka = 1.0 - (-dt * 1000.0 / attack_ms.max(1.0)).exp();
        let kr = 1.0 - (-dt * 1000.0 / release_ms.max(1.0)).exp();
        if silent {
            e.was_silent = true;
            for v in &mut e.values {
                *v *= 1.0 - kr;
            }
            return e.values.clone();
        }
        let onset = e.was_silent || e.baseline.iter().any(|b| !b.is_finite());
        if onset {
            e.baseline.copy_from_slice(&db);
        }
        let mut target = vec![0.0f32; bands];
        for i in 0..bands {
            // Slow local baseline centres this band inside the active dB window.
            let local = (0.5 + (db[i] - e.baseline[i]) / range).clamp(0.0, 1.0);
            let v = (0.5 + (local - 0.5) * gain).clamp(0.0, 1.0);
            target[i] = v.powf(gamma);
            // Soft-ish hard gate: spectra this close to the global floor are
            // treated as noise/silence rather than stretched into fake detail.
            if db[i] <= audio::DB_FLOOR + 1.5 {
                target[i] = 0.0;
            }
        }
        e.was_silent = false;
        for i in 0..bands {
            let t = target[i];
            let cur = e.values[i];
            e.values[i] = if t > cur {
                cur + (t - cur) * ka
            } else {
                cur + (t - cur) * kr
            };
        }
        // The local baseline follows the envelope much more slowly (about 3 s)
        // than the fast attack/release path, so local peaks/valleys stay visible.
        let k_slow = 1.0 - (-dt / 3.2).exp();
        for i in 0..bands {
            e.baseline[i] += (db[i] - e.baseline[i]) * k_slow;
        }
        e.values.clone()
    });
    if silent {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f32())
            .unwrap_or(0.0);
        match th.silence {
            SilenceMode::Hidden => out.iter_mut().for_each(|v| *v = 0.0),
            SilenceMode::Baseline => out.iter_mut().for_each(|v| *v = 0.04),
            SilenceMode::Breath => {
                for (i, v) in out.iter_mut().enumerate() {
                    *v = (0.032 + 0.022 * (t * 1.35 + i as f32 * 0.11).sin()).max(0.0);
                }
            }
        }
    }
    out
}

fn wave_primitives(
    th: &WidgetTheme,
    bands: &[f32],
    x0: f32,
    y0: f32,
    w: f32,
    h: f32,
) -> Vec<WavePrim> {
    let mut out = Vec::new();
    let max_amp = (th.max_amplitude.clamp(20, 100) as f32 / 100.0).max(0.1);
    let mid = y0 + h * 0.5;
    match th.wave {
        WaveStyle::Mirror | WaveStyle::Bars => {
            let bw = th.bar_width.clamp(2, 24) as f32;
            let gap = th.bar_gap.clamp(0, 24) as f32;
            let count = (((w + gap) / (bw + gap)).floor() as usize).max(1);
            let vals = resample(bands, count);
            let step = w / count as f32;
            let dw = bw.min((step - gap).max(1.0)).max(1.0);
            let rad = (th.bar_radius.clamp(0, 12) as f32)
                .min(dw * 0.5)
                .min(h * 0.5);
            for (i, v) in vals.iter().enumerate() {
                let v = v.clamp(0.0, 1.0);
                let x = x0 + step * (i as f32 + 0.5) - dw * 0.5;
                if th.wave == WaveStyle::Mirror {
                    let half = (h * 0.46 * max_amp * v).max(0.8);
                    out.push(WavePrim::Bar {
                        x,
                        y: mid - half,
                        w: dw,
                        h: half * 2.0,
                        r: rad,
                        alpha: 1.0,
                    });
                } else {
                    let bh = (h * 0.92 * max_amp * v).max(1.0);
                    out.push(WavePrim::Bar {
                        x,
                        y: y0 + h - bh,
                        w: dw,
                        h: bh,
                        r: rad,
                        alpha: 1.0,
                    });
                }
            }
        }
        WaveStyle::Dots => {
            let ds = th.dot_size.clamp(2, 16) as f32;
            let gx = th.bar_gap.clamp(0, 24) as f32;
            let gy = th.dot_gap_y.clamp(1, 24) as f32;
            let cols = (((w + gx) / (ds + gx)).floor() as usize).max(1);
            let rows = (((h + gy) / (ds + gy)).floor() as usize).max(1);
            let vals = resample(bands, cols);
            let stepx = w / cols as f32;
            let stepy = h / rows as f32;
            let radius = (ds * 0.5).min(stepx * 0.44).min(stepy * 0.44);
            for (i, v) in vals.iter().enumerate() {
                let lit = ((v.clamp(0.0, 1.0) * rows as f32).round() as usize).min(rows);
                let cx = x0 + stepx * (i as f32 + 0.5);
                for row in 0..rows {
                    let cy = y0 + h - stepy * (row as f32 + 0.5);
                    out.push(WavePrim::Dot {
                        cx,
                        cy,
                        r: radius,
                        alpha: if row < lit { 1.0 } else { 0.12 },
                    });
                }
            }
        }
        WaveStyle::Curve => {
            let steps = ((w / 4.0).ceil() as usize).clamp(48, 360);
            let sm = th.curve_smoothing.clamp(0, 100) as f32 / 100.0;
            let stroke = (th.bar_width.clamp(2, 24) as f32 * 0.5).clamp(1.2, 8.0);
            let mut prev: (Option<(f32, f32)>, Option<(f32, f32)>) = (None, None);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let v = curve_sample(bands, t, sm);
                let half = (v * max_amp * h * 0.46).max(0.0);
                let x = x0 + w * t;
                let yt = mid - half;
                let yb = mid + half;
                if let Some((px, py)) = prev.0 {
                    out.push(WavePrim::Line {
                        x1: px,
                        y1: py,
                        x2: x,
                        y2: yt,
                        w: stroke,
                        alpha: 1.0,
                    });
                }
                if let Some((px, py)) = prev.1 {
                    out.push(WavePrim::Line {
                        x1: px,
                        y1: py,
                        x2: x,
                        y2: yb,
                        w: stroke,
                        alpha: 1.0,
                    });
                }
                prev = (Some((x, yt)), Some((x, yb)));
            }
        }
        WaveStyle::Dual => {
            let steps = ((w / 4.0).ceil() as usize).clamp(48, 360);
            let sm = th.curve_smoothing.clamp(0, 100) as f32 / 100.0;
            let base_stroke = (th.bar_width.clamp(2, 24) as f32 * 0.5).clamp(1.2, 8.0);
            let rev: Vec<f32> = bands.iter().rev().copied().collect();
            for layer in 0..2 {
                let (vals, amp, stroke, alpha) = if layer == 0 {
                    (bands, 1.0, base_stroke, 1.0)
                } else {
                    (rev.as_slice(), 0.62, base_stroke * 0.72, 0.45)
                };
                let mut prev: (Option<(f32, f32)>, Option<(f32, f32)>) = (None, None);
                for i in 0..=steps {
                    let t = i as f32 / steps as f32;
                    let v =
                        curve_sample(vals, t, (sm * (1.0 - layer as f32 * 0.25)).clamp(0.0, 1.0));
                    let half = (v * max_amp * h * 0.46 * amp).max(0.0);
                    let x = x0 + w * t;
                    let yt = mid - half;
                    let yb = mid + half;
                    if let Some((px, py)) = prev.0 {
                        out.push(WavePrim::Line {
                            x1: px,
                            y1: py,
                            x2: x,
                            y2: yt,
                            w: stroke,
                            alpha,
                        });
                    }
                    if let Some((px, py)) = prev.1 {
                        out.push(WavePrim::Line {
                            x1: px,
                            y1: py,
                            x2: x,
                            y2: yb,
                            w: stroke,
                            alpha,
                        });
                    }
                    prev = (Some((x, yt)), Some((x, yb)));
                }
            }
        }
        WaveStyle::Ring => {
            let cx = x0 + w * 0.5;
            let cy = y0 + h * 0.5;
            let rmax = (w.min(h) * 0.5).max(1.0);
            let inner = rmax * (th.ring_inner.clamp(25, 85) as f32 / 100.0);
            let max_len = (rmax - inner).max(1.0) * max_amp;
            let n = bands.len().max(1);
            for (i, v) in bands.iter().enumerate() {
                let len = max_len * v.clamp(0.0, 1.0);
                if len < 0.25 {
                    continue;
                }
                let ang =
                    -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * i as f32 / n as f32;
                let (sn, cs) = ang.sin_cos();
                out.push(WavePrim::Line {
                    x1: cx + cs * inner,
                    y1: cy + sn * inner,
                    x2: cx + cs * (inner + len),
                    y2: cy + sn * (inner + len),
                    w: th.ring_line.clamp(1, 12) as f32,
                    alpha: 1.0,
                });
            }
        }
    }
    out
}

unsafe fn paint_wave_prim(
    dc: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
    p: &WavePrim,
    brush: &windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush,
    expand: f32,
    alpha_mul: f32,
) {
    use windows::Win32::Graphics::Direct2D::*;
    match *p {
        WavePrim::Bar {
            x,
            y,
            w,
            h,
            r,
            alpha,
        } => {
            brush.SetOpacity((alpha * alpha_mul).clamp(0.0, 1.0));
            let e = expand;
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x - e,
                    top: y - e,
                    right: x + w + e,
                    bottom: y + h + e,
                },
                radiusX: (r + e).min((w + 2.0 * e) * 0.5),
                radiusY: (r + e).min((h + 2.0 * e) * 0.5),
            };
            dc.FillRoundedRectangle(&rr, brush);
        }
        WavePrim::Dot { cx, cy, r, alpha } => {
            brush.SetOpacity((alpha * alpha_mul).clamp(0.0, 1.0));
            let e = expand;
            dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: windows_numerics::Vector2 { X: cx, Y: cy },
                    radiusX: r + e,
                    radiusY: r + e,
                },
                brush,
            );
        }
        WavePrim::Line {
            x1,
            y1,
            x2,
            y2,
            w,
            alpha,
        } => {
            brush.SetOpacity((alpha * alpha_mul).clamp(0.0, 1.0));
            dc.DrawLine(
                windows_numerics::Vector2 { X: x1, Y: y1 },
                windows_numerics::Vector2 { X: x2, Y: y2 },
                brush,
                w + expand * 2.0,
                None,
            );
        }
    }
}

impl Clock {
    fn lifecycle(&self) -> WidgetLifecycle {
        if !self.enabled {
            WidgetLifecycle::Disabled
        } else if self.hidden {
            WidgetLifecycle::Hidden
        } else {
            WidgetLifecycle::Visible
        }
    }
    fn new(id: u64, index: usize) -> Self {
        Self {
            id,
            kind: WidgetKind::Clock,
            enabled: true,
            hidden: false,
            layout: WidgetLayout {
                monitor: unsafe { monitor_info(monitor_for("")).0 },
                anchor: "top-right".into(),
                x: 24,
                y: 24 + index as i32 * 132,
                width: 260,
                height: 120,
                locked: false,
            },
            theme: WidgetTheme::default(),
            seconds: false,
            date: true,
            weekday: true,
            twelve: false,
            format: 0,
            order: 0,
        }
    }
    fn validate(&mut self) {
        let l = &mut self.layout;
        l.width = l.width.clamp(140, 1200);
        l.height = l.height.clamp(65, 800);
        l.x = l.x.clamp(-32000, 32000);
        l.y = l.y.clamp(-32000, 32000);
        let t = &mut self.theme;
        t.size = t.size.clamp(16, 160);
        t.weight = t.weight.clamp(100, 900);
        t.opacity = t.opacity.clamp(0, 100);
        t.radius = t.radius.clamp(0, 80);
        t.padding = t.padding.clamp(0, 48);
        t.bar_width = t.bar_width.clamp(2, 24);
        t.bar_gap = t.bar_gap.clamp(0, 24);
        t.bar_radius = t.bar_radius.clamp(0, 12);
        t.gradient_angle = ((t.gradient_angle % 360) + 360) % 360;
        t.wave_opacity = t.wave_opacity.clamp(0, 100);
        t.max_amplitude = t.max_amplitude.clamp(20, 100);
        t.dot_size = t.dot_size.clamp(2, 16);
        t.dot_gap_y = t.dot_gap_y.clamp(1, 24);
        t.curve_smoothing = t.curve_smoothing.clamp(0, 100);
        t.ring_inner = t.ring_inner.clamp(25, 85);
        t.ring_line = t.ring_line.clamp(1, 12);
        t.sensitivity = t.sensitivity.clamp(40, 250);
        t.smoothing = t.smoothing.clamp(0, 100);
        t.falloff = t.falloff.clamp(0, 100);
        t.amplitude_contrast = t.amplitude_contrast.clamp(0, 100);
        t.dynamic_range = t.dynamic_range.clamp(2, 24);
        if t.font.trim().is_empty() {
            t.font = WidgetTheme::default().font;
        }
    }
    fn new_wave(id: u64, index: usize) -> Self {
        let mut wave = Self::new(id, index);
        wave.kind = WidgetKind::Wave;
        wave.layout.width = 360;
        wave.layout.height = 140;
        wave
    }
    fn time_text(&self) -> String {
        let now = unsafe { GetLocalTime() };
        let hour: u16 = if self.twelve {
            let h = now.wHour % 12;
            if h == 0 { 12 } else { h }
        } else {
            now.wHour
        };
        let head = if self.twelve {
            hour.to_string()
        } else {
            format!("{hour:02}")
        };
        let mut text = if self.seconds {
            format!("{}:{:02}:{:02}", head, now.wMinute, now.wSecond)
        } else {
            format!("{}:{:02}", head, now.wMinute)
        };
        if self.twelve {
            text.push_str(if now.wHour < 12 { " AM" } else { " PM" });
        }
        text
    }
    fn date_text(&self) -> String {
        let now = unsafe { GetLocalTime() };
        let mut text = String::new();
        if self.date {
            text.push_str(&format!(
                "{:04}-{:02}-{:02}",
                now.wYear, now.wMonth, now.wDay
            ));
        }
        if self.weekday {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str("星期");
            text.push_str(["日", "一", "二", "三", "四", "五", "六"][now.wDayOfWeek as usize]);
        }
        text
    }
    unsafe fn draw(
        &self,
        r: &Renderer,
        editing: bool,
        w: f32,
        h: f32,
    ) -> windows::core::Result<()> {
        match self.kind {
            WidgetKind::Clock => self.draw_clock(r, editing, w, h),
            WidgetKind::Wave => self.draw_wave(r, editing, w, h),
        }
    }
    unsafe fn draw_clock(
        &self,
        r: &Renderer,
        editing: bool,
        w: f32,
        h: f32,
    ) -> windows::core::Result<()> {
        use windows::Win32::Graphics::Direct2D::*;
        use windows::Win32::Graphics::DirectWrite::*;
        let dc = &r.context;
        let factory = &r.write_factory;
        let th = &self.theme;
        let rect = |left, top, right, bottom| D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        let time = self.time_text();
        let date = self.date_text();
        let has_date = !date.is_empty();
        let text_brush = dc.CreateSolidColorBrush(&theme::brush_color(th.text, 1.0), None)?;
        let accent_brush = dc.CreateSolidColorBrush(&theme::brush_color(th.accent, 1.0), None)?;
        let opacity = th.opacity.clamp(0, 100) as f32 / 100.0;
        let bg_brush = dc.CreateSolidColorBrush(&theme::brush_color(th.bg, opacity), None)?;
        let border_brush = dc.CreateSolidColorBrush(&theme::brush_color(th.accent, 0.38), None)?;
        let align = th.align;
        let pad = th.padding.clamp(0, 48) as f32;
        let avail_w = (w - 2.0 * pad).max(10.0);
        // Editing chrome lives in the top / bottom margins. Reserve that room
        // so the content is re-fitted instead of being covered by the handles.
        let edit_top = if editing { 32.0 } else { 0.0 };
        let edit_bottom = if editing { 20.0 } else { 0.0 };
        let inner_top = edit_top + pad;
        let avail_h = (h - edit_bottom - pad - inner_top).max(10.0);
        let base = th.size.clamp(16, 160) as f32;
        let weight = th.weight.clamp(100, 900);
        let date_weight = (weight - 140).max(300);
        let font = th.font.as_str();

        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        if opacity > 0.0 {
            let radius = th.radius.clamp(0, 80) as f32;
            let background = D2D1_ROUNDED_RECT {
                rect: rect(0.5, 0.5, (w - 0.5).max(0.5), (h - 0.5).max(0.5)),
                radiusX: radius,
                radiusY: radius,
            };
            dc.FillRoundedRectangle(&background, &bg_brush);
            if th.border > 0 {
                dc.DrawRoundedRectangle(&background, &border_brush, 1.0, None);
            }
        }
        match th.layout {
            ClockLayout::Minimal | ClockLayout::Classic | ClockLayout::Card => {
                let mut time_size = base;
                let mut date_size = (base * 0.42).max(10.0);
                let divided = th.layout == ClockLayout::Classic && has_date;
                let mut scale = 1.0_f32;
                let time_w = text_width(factory, font, &time, time_size, weight)?;
                if time_w > avail_w {
                    scale = scale.min(avail_w / time_w.max(1.0));
                }
                let date_w = if has_date {
                    text_width(factory, font, &date, date_size, date_weight)?
                } else {
                    0.0
                };
                if has_date && date_w > avail_w {
                    scale = scale.min(avail_w / date_w.max(1.0));
                }
                time_size *= scale;
                date_size *= scale;
                let mut gap = (time_size * 0.06).max(2.0);
                let divider_h = if divided { 1.5 } else { 0.0 };
                let mut block = time_size;
                if has_date {
                    block += if divided {
                        gap + divider_h + gap + date_size
                    } else {
                        gap + date_size
                    };
                }
                if block > avail_h {
                    let k = avail_h / block;
                    time_size *= k;
                    date_size *= k;
                    gap *= k;
                    block = avail_h;
                }
                let top = inner_top + (avail_h - block).max(0.0) * 0.5;
                let format = text_format(factory, font, time_size, weight, align)?;
                let wide: Vec<u16> = time.encode_utf16().collect();
                dc.DrawText(
                    &wide,
                    &format,
                    &rect(pad, top, w - pad, top + time_size),
                    &text_brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
                let mut y = top + time_size + gap;
                if divided {
                    let divider_w = (time_size * 1.05).clamp(24.0, 96.0).min(avail_w);
                    let left = match align {
                        TextAlign::Left => pad,
                        TextAlign::Center => pad + (avail_w - divider_w) * 0.5,
                        TextAlign::Right => w - pad - divider_w,
                    };
                    dc.FillRectangle(
                        &rect(left, y, left + divider_w, y + divider_h),
                        &accent_brush,
                    );
                    y += divider_h + gap;
                }
                if has_date {
                    let format = text_format(factory, font, date_size, date_weight, align)?;
                    let wide: Vec<u16> = date.encode_utf16().collect();
                    dc.DrawText(
                        &wide,
                        &format,
                        &rect(pad, y, w - pad, y + date_size),
                        &accent_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
            ClockLayout::Horizontal => {
                let mut time_size = base;
                let mut date_size = (base * 0.32).max(12.0);
                let mut gap = (base * 0.45).max(12.0);
                let time_w = text_width(factory, font, &time, time_size, weight)?;
                let date_w = if has_date {
                    text_width(factory, font, &date, date_size, date_weight)?
                } else {
                    0.0
                };
                let total_w = time_w + if has_date { gap + date_w } else { 0.0 };
                let mut scale = 1.0_f32;
                if total_w > avail_w {
                    scale = scale.min(avail_w / total_w.max(1.0));
                }
                if time_size > avail_h {
                    scale = scale.min(avail_h / time_size);
                }
                time_size *= scale;
                date_size *= scale;
                gap *= scale;
                let time_w = time_w * scale;
                let date_w = date_w * scale;
                let total = time_w + if has_date { gap + date_w } else { 0.0 };
                let start = pad
                    + match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => (avail_w - total).max(0.0) * 0.5,
                        TextAlign::Right => (avail_w - total).max(0.0),
                    };
                let format = text_format(factory, font, time_size, weight, TextAlign::Left)?;
                let wide: Vec<u16> = time.encode_utf16().collect();
                dc.DrawText(
                    &wide,
                    &format,
                    &rect(
                        start,
                        inner_top + (avail_h - time_size) * 0.5,
                        start + time_w.max(1.0),
                        inner_top + (avail_h + time_size) * 0.5,
                    ),
                    &text_brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
                if has_date {
                    let format =
                        text_format(factory, font, date_size, date_weight, TextAlign::Left)?;
                    let wide: Vec<u16> = date.encode_utf16().collect();
                    let x = start + time_w + gap;
                    dc.DrawText(
                        &wide,
                        &format,
                        &rect(
                            x,
                            inner_top + (avail_h - date_size) * 0.5,
                            x + date_w.max(1.0),
                            inner_top + (avail_h + date_size) * 0.5,
                        ),
                        &accent_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
        if editing {
            draw_edit_chrome(
                dc,
                factory,
                w,
                h,
                self.layout.locked,
                &accent_brush,
                &text_brush,
            )?;
        }
        dc.EndDraw(None, None)?;
        r.swap_chain.Present(1, DXGI_PRESENT(0)).ok()
    }
    unsafe fn draw_wave(
        &self,
        r: &Renderer,
        editing: bool,
        w: f32,
        h: f32,
    ) -> windows::core::Result<()> {
        use windows::Win32::Graphics::Direct2D::*;
        let dc = &r.context;
        let th = &self.theme;
        let rect = |left, top, right, bottom| D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        let inset = 6_f32.min(w * 0.04).min(h * 0.04);
        let top = if editing { 34.0 } else { inset };
        let bottom = h - inset - if editing { 14.0 } else { 0.0 };
        let left = inset + 4.0;
        let right = w - inset - 4.0;
        let area_w = (right - left).max(1.0);
        let area_h = (bottom - top).max(1.0);
        let area = rect(left, top, right, bottom);
        let bands = wave_spectrum(self, self.id);
        let prims = wave_primitives(th, &bands, left, top, area_w, area_h);
        let color_a = th.color_a;
        let color_b = if th.gradient { th.color_b } else { th.color_a };
        let alpha = th.wave_opacity.clamp(0, 100) as f32 / 100.0;
        let angle = th.gradient_angle as f32;
        let brush = wave_brush(dc, color_a, color_b, area, alpha, angle)?;
        let accent = dc.CreateSolidColorBrush(&theme::brush_color(th.accent, 1.0), None)?;
        let ink = dc.CreateSolidColorBrush(&theme::brush_color(th.text, 1.0), None)?;
        let opacity = th.opacity.clamp(0, 100) as f32 / 100.0;
        let bg = dc.CreateSolidColorBrush(&theme::brush_color(th.bg, opacity), None)?;
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        if opacity > 0.0 {
            let radius = th.radius.clamp(0, 80) as f32;
            let background = D2D1_ROUNDED_RECT {
                rect: rect(0.5, 0.5, (w - 0.5).max(0.5), (h - 0.5).max(0.5)),
                radiusX: radius,
                radiusY: radius,
            };
            dc.FillRoundedRectangle(&background, &bg);
        }
        if alpha > 0.0 {
            if th.glow {
                let glow_brush =
                    wave_brush(dc, color_a, color_b, area, (alpha * 0.22).min(1.0), angle)?;
                for p in &prims {
                    paint_wave_prim(dc, p, &glow_brush, 2.0, 1.0);
                }
            }
            for p in &prims {
                paint_wave_prim(dc, p, &brush, 0.0, 1.0);
            }
        }
        if editing {
            draw_edit_chrome(
                dc,
                &r.write_factory,
                w,
                h,
                self.layout.locked,
                &accent,
                &ink,
            )?;
        }
        dc.EndDraw(None, None)?;
        r.swap_chain.Present(1, DXGI_PRESENT(0)).ok()
    }
}

struct WidgetInstance {
    hwnd: HWND,
    renderer: Renderer,
    size: (i32, i32),
}
impl Drop for WidgetInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
#[derive(Default)]
struct WidgetManager {
    host: HWND,
    default_theme: usize,
    minute: Option<(u16, u16)>,
    clocks: Vec<Clock>,
    windows: std::collections::HashMap<u64, WidgetInstance>,
    editing: bool,
    selected: Option<u64>,
    scroll: usize,
    drag: Option<(u64, POINT, RECT, bool)>,
    page: bool,
    wave_levels: Vec<f32>,
    picker: bool,
    tab: usize,
    confirm_delete: bool,
    hover: Option<(i32, i32)>,
    second: Option<u16>,
    slider_drag: Option<u8>,
}
thread_local! {static MANAGER:RefCell<WidgetManager>=Default::default();}
pub(super) fn load(mut clocks: Vec<Clock>, preset: usize) {
    let mut ids = std::collections::HashSet::new();
    let mut next = 1;
    for c in &mut clocks {
        c.validate();
        if c.id == 0 || !ids.insert(c.id) {
            while ids.contains(&next) {
                next += 1
            }
            c.id = next;
            ids.insert(next);
        }
    }
    MANAGER.with_borrow_mut(|m| {
        m.clocks = clocks;
        m.default_theme = preset.min(5)
    })
}
pub(super) fn default_theme() -> usize {
    MANAGER.with_borrow(|m| m.default_theme)
}
pub(super) fn snapshot() -> Vec<Clock> {
    MANAGER.with_borrow(|m| m.clocks.clone())
}
pub(super) unsafe fn start(host: HWND) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: GetModuleHandleW(None).unwrap().into(),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
        lpszClassName: windows::core::w!("YminEngineClock"),
        ..Default::default()
    };
    RegisterClassW(&class);
    MANAGER.with_borrow_mut(|m| {
        m.host = host;
        m.sync()
    })
}
pub(super) fn shutdown() {
    MANAGER.with_borrow_mut(|m| m.windows.clear());
    audio::stop();
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONUP | WM_DPICHANGED => {
            if msg == WM_MOUSEMOVE && w.0 & 1 == 0 {
                return LRESULT(0);
            }
            let host = engine_window();
            if !host.is_invalid() {
                let _ = PostMessageW(Some(host), EVENT, WPARAM(msg as usize), LPARAM(h.0 as _));
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, msg, w, l)
}
unsafe fn create(width: i32, height: i32) -> windows::core::Result<WidgetInstance> {
    let h = CreateWindowExW(
        WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        windows::core::w!("YminEngineClock"),
        windows::core::w!("Ymin Engine · 时间日期"),
        WS_POPUP,
        0,
        0,
        width,
        height,
        None,
        None,
        Some(GetModuleHandleW(None)?.into()),
        None,
    )?;
    match Renderer::sized(h, width, height) {
        Ok(renderer) => Ok(WidgetInstance {
            hwnd: h,
            renderer,
            size: (width, height),
        }),
        Err(e) => {
            let _ = DestroyWindow(h);
            Err(e)
        }
    }
}
unsafe fn monitor_info(monitor: HMONITOR) -> (String, RECT) {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let _ = GetMonitorInfoW(monitor, &mut info.monitorInfo);
    let name = String::from_utf16_lossy(&info.szDevice)
        .trim_end_matches('\0')
        .to_string();
    (name, info.monitorInfo.rcWork)
}
unsafe fn monitor_for(name: &str) -> HMONITOR {
    unsafe extern "system" fn visit(
        h: HMONITOR,
        _: HDC,
        _: *mut RECT,
        ctx: LPARAM,
    ) -> windows::core::BOOL {
        let found = &mut *(ctx.0 as *mut (&str, HMONITOR));
        if monitor_info(h).0 == found.0 {
            found.1 = h;
            return false.into();
        }
        true.into()
    }
    let mut found = (
        name,
        MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
    );
    if !name.is_empty() {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(visit),
            LPARAM(&mut found as *mut _ as isize),
        );
    }
    found.1
}
impl WidgetManager {
    unsafe fn sync(&mut self) {
        self.windows.retain(|id, _| {
            self.clocks
                .iter()
                .any(|c| c.id == *id && matches!(c.lifecycle(), WidgetLifecycle::Visible))
        });
        for c in &self.clocks {
            if !matches!(c.lifecycle(), WidgetLifecycle::Visible) {
                continue;
            }
            let l = &c.layout;
            if !self.windows.contains_key(&c.id) {
                if let Ok(window) = create(l.width, l.height) {
                    self.windows.insert(c.id, window);
                } else {
                    manager::set_save_error();
                }
            }
            let Some(win) = self.windows.get_mut(&c.id) else {
                continue;
            };
            let h = win.hwnd;
            let monitor = monitor_for(&l.monitor);
            let area = monitor_info(monitor).1;
            let (mut dpi, mut other) = (96, 96);
            let _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(
                monitor,
                windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
                &mut dpi,
                &mut other,
            );
            let scale = dpi.max(96) as f32 / 96.;
            let px = |n: i32| (n as f32 * scale).round() as i32;
            let (w, height) = (px(l.width), px(l.height));
            let x = if l.anchor == "top-right" {
                area.right - w - px(l.x)
            } else {
                area.left + px(l.x)
            };
            let y = area.top + px(l.y);
            let _ = SetWindowPos(
                h,
                Some(HWND_BOTTOM),
                x.clamp(area.left, (area.right - w).max(area.left)),
                y.clamp(area.top, (area.bottom - height).max(area.top)),
                w,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            if win.renderer.scale != scale || win.size != (l.width, l.height) {
                if win.renderer.resize(l.width, l.height, dpi).is_ok() {
                    win.size = (l.width, l.height)
                }
            }
            let _ = c.draw(&win.renderer, self.editing, l.width as f32, l.height as f32);
        }
        let now = GetLocalTime();
        self.minute = Some((now.wHour, now.wMinute));
        self.second = Some(now.wSecond);
        let any_wave = self
            .clocks
            .iter()
            .any(|c| matches!(c.kind, WidgetKind::Wave) && self.windows.contains_key(&c.id));
        if any_wave {
            audio::ensure();
        } else {
            audio::stop();
        }
        self.schedule();
    }
    unsafe fn schedule(&self) {
        let _ = KillTimer(Some(self.host), TICK);
        let active = |c: &Clock| {
            matches!(c.kind, WidgetKind::Clock) && (self.windows.contains_key(&c.id) || self.page)
        };
        let now = GetLocalTime();
        let seconds = self.clocks.iter().any(|c| active(c) && c.seconds);
        if self.clocks.iter().any(active) {
            SetTimer(
                Some(self.host),
                TICK,
                if seconds {
                    (1000u32.saturating_sub(now.wMilliseconds as u32)).max(50)
                } else {
                    WidgetScheduler::delay(now)
                },
                None,
            );
        }
        let wave = self
            .clocks
            .iter()
            .any(|c| matches!(c.kind, WidgetKind::Wave) && self.windows.contains_key(&c.id));
        if wave {
            SetTimer(
                Some(self.host),
                WAVE_TICK,
                if audio::is_silent() { 50 } else { 16 },
                None,
            );
        } else {
            let _ = KillTimer(Some(self.host), WAVE_TICK);
        }
    }
    unsafe fn changed(&mut self) {
        self.sync();
        SetTimer(Some(self.host), SAVE, 300, None);
        let _ = InvalidateRect(Some(manager::window()), None, true);
    }
}
pub(super) unsafe fn page(open: bool) {
    MANAGER.with_borrow_mut(|m| {
        m.page = open;
        if !open {
            m.picker = false;
            m.confirm_delete = false;
            m.hover = None;
            m.editing = false;
        }
        m.schedule()
    })
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum WidgetAction {
    None,
    Back,
    OpenPicker,
    PickClock,
    PickWave,
    Card(usize),
    CardToggle(usize),
    Tab(usize),
    LayoutPreset(usize),
    FontCycle,
    SizeMinus,
    SizePlus,
    AlignCycle,
    TextColorCycle,
    AccentColorCycle,
    BgColorCycle,
    OpacityMinus,
    OpacityPlus,
    RadiusMinus,
    RadiusPlus,
    PaddingMinus,
    PaddingPlus,
    SecondsToggle,
    DateToggle,
    WeekdayToggle,
    TwelveToggle,
    WaveStylePreset(usize),
    PalettePreset(usize),
    WaveSlider(u8),
    GradientToggle,
    ColorACycle,
    ColorBCycle,
    EditColorA,
    EditColorB,
    GlowToggle,
    ResetWave,
    BandPreset(usize),
    SilencePreset(usize),
    BarWidthMinus,
    BarWidthPlus,
    BarGapMinus,
    BarGapPlus,
    BarRadiusMinus,
    BarRadiusPlus,
    WidthMinus,
    WidthPlus,
    HeightMinus,
    HeightPlus,
    CenterH,
    CenterV,
    ToggleEditing,
    LockToggle,
    EnableToggle,
    DeleteAsk,
    DeleteCancel,
    DeleteConfirm,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum UiStyle {
    Button,
    Display,
    Toggle,
    Card,
    Slider,
    Palette,
}
struct UiControl {
    action: WidgetAction,
    rect: RECT,
    text: String,
    active: bool,
    swatch: Option<u32>,
    swatch_b: Option<u32>,
    value: f32,
    value_text: String,
    style: UiStyle,
}
fn ctl(action: WidgetAction, x: i32, y: i32, w: i32, h: i32, text: &str) -> UiControl {
    UiControl {
        action,
        rect: RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        },
        text: text.to_string(),
        active: false,
        swatch: None,
        swatch_b: None,
        value: 0.0,
        value_text: String::new(),
        style: UiStyle::Button,
    }
}
fn display(x: i32, y: i32, w: i32, h: i32, text: &str) -> UiControl {
    let mut c = ctl(WidgetAction::None, x, y, w, h, text);
    c.style = UiStyle::Display;
    c
}
const TEXT_SWATCHES: [u32; 5] = [
    theme::c(0xE8ECF4),
    theme::c(0xFFFFFF),
    theme::c(0x1F2937),
    theme::c(0x2563EB),
    theme::c(0x0F766E),
];
const ACCENT_SWATCHES: [u32; 5] = [
    theme::c(0x748CFA),
    theme::c(0x22C1C3),
    theme::c(0xF59E0B),
    theme::c(0xF472B6),
    theme::c(0xE5E7EB),
];
const BG_SWATCHES: [u32; 5] = [
    theme::c(0x101218),
    theme::c(0x1E293B),
    theme::c(0xFFFFFF),
    theme::c(0x7C3AED),
    theme::c(0x0F766E),
];
const WAVE_SWATCHES: [u32; 7] = [
    theme::c(0x7B86FF),
    theme::c(0xB07CFF),
    theme::c(0x46D8D4),
    theme::c(0x4D9BFF),
    theme::c(0xFFFFFF),
    theme::c(0xFF8A65),
    theme::c(0xF472B6),
];
const FONT_CHOICES: [&str; 5] = [
    "Microsoft YaHei UI",
    "Segoe UI",
    "Consolas",
    "Georgia",
    "Bahnschrift",
];
fn next_swatch(current: u32, swatches: &[u32]) -> u32 {
    match swatches.iter().position(|c| *c == current) {
        Some(i) => swatches[(i + 1) % swatches.len()],
        None => swatches[0],
    }
}
fn widget_title(m: &WidgetManager, index: usize) -> String {
    let c = &m.clocks[index];
    let kind = match c.kind {
        WidgetKind::Clock => "时间日期",
        WidgetKind::Wave => "声浪",
    };
    let ordinal = 1 + m.clocks[..index]
        .iter()
        .filter(|other| other.kind == c.kind)
        .count();
    format!("{kind} {ordinal}")
}
fn widget_preset_name(c: &Clock) -> String {
    match c.kind {
        WidgetKind::Clock => clock_layout_name(c.theme.layout).into(),
        WidgetKind::Wave => format!(
            "{} · {}",
            wave_style_name(c.theme.wave),
            wave_palette_name(c.theme.palette)
        ),
    }
}
fn widget_status(c: &Clock) -> &'static str {
    match c.lifecycle() {
        WidgetLifecycle::Visible => "显示中",
        WidgetLifecycle::Hidden => "已隐藏",
        WidgetLifecycle::Disabled => "已停用",
    }
}
fn align_name(align: TextAlign) -> &'static str {
    match align {
        TextAlign::Left => "左对齐",
        TextAlign::Center => "居中",
        TextAlign::Right => "右对齐",
    }
}
const WS_BAR_WIDTH: u8 = 0;
const WS_BAR_GAP: u8 = 1;
const WS_BAR_RADIUS: u8 = 2;
const WS_MAX_AMP: u8 = 3;
const WS_DOT_SIZE: u8 = 4;
const WS_DOT_GAP_Y: u8 = 5;
const WS_CURVE_SMOOTH: u8 = 6;
const WS_RING_INNER: u8 = 7;
const WS_RING_LINE: u8 = 8;
const WS_OPACITY: u8 = 9;
const WS_ANGLE: u8 = 10;
const WS_SENSITIVITY: u8 = 11;
const WS_SMOOTHING: u8 = 12;
const WS_FALLOFF: u8 = 13;
const WS_CONTRAST: u8 = 14;
const WS_DYNAMIC_RANGE: u8 = 15;
const SLIDER_LABEL_W: i32 = 168;
const SLIDER_VALUE_W: i32 = 76;
fn wave_slider_info(k: u8) -> (&'static str, &'static str, i32, i32) {
    match k {
        WS_BAR_WIDTH => ("波形宽度", "DIP", 2, 24),
        WS_BAR_GAP => ("波形间距", "DIP", 0, 24),
        WS_BAR_RADIUS => ("圆角半径", "DIP", 0, 12),
        WS_MAX_AMP => ("最大振幅", "%", 20, 100),
        WS_DOT_SIZE => ("圆点大小", "DIP", 2, 14),
        WS_DOT_GAP_Y => ("垂直间距", "DIP", 1, 20),
        WS_CURVE_SMOOTH => ("曲线平滑", "%", 0, 100),
        WS_RING_INNER => ("内圈半径", "%", 25, 85),
        WS_RING_LINE => ("线条宽度", "DIP", 1, 12),
        WS_OPACITY => ("整体不透明度", "%", 0, 100),
        WS_ANGLE => ("渐变方向", "°", 0, 345),
        WS_SENSITIVITY => ("灵敏度", "%", 40, 250),
        WS_SMOOTHING => ("平滑程度", "%", 0, 100),
        WS_FALLOFF => ("回落速度", "%", 0, 100),
        WS_CONTRAST => ("振幅对比度", "%", 0, 100),
        WS_DYNAMIC_RANGE => ("动态范围", "dB", 2, 24),
        _ => ("", "", 0, 1),
    }
}
fn wave_slider_get(th: &WidgetTheme, k: u8) -> i32 {
    match k {
        WS_BAR_WIDTH => th.bar_width,
        WS_BAR_GAP => th.bar_gap,
        WS_BAR_RADIUS => th.bar_radius,
        WS_MAX_AMP => th.max_amplitude,
        WS_DOT_SIZE => th.dot_size,
        WS_DOT_GAP_Y => th.dot_gap_y,
        WS_CURVE_SMOOTH => th.curve_smoothing,
        WS_RING_INNER => th.ring_inner,
        WS_RING_LINE => th.ring_line,
        WS_OPACITY => th.wave_opacity,
        WS_ANGLE => th.gradient_angle,
        WS_SENSITIVITY => th.sensitivity,
        WS_SMOOTHING => th.smoothing,
        WS_FALLOFF => th.falloff,
        WS_CONTRAST => th.amplitude_contrast,
        WS_DYNAMIC_RANGE => th.dynamic_range,
        _ => 0,
    }
}
fn set_wave_slider(th: &mut WidgetTheme, k: u8, frac: f32) {
    let (_, _, a, b) = wave_slider_info(k);
    let v = a + (((b - a) as f32) * frac.clamp(0.0, 1.0)).round() as i32;
    match k {
        WS_BAR_WIDTH => th.bar_width = v,
        WS_BAR_GAP => th.bar_gap = v,
        WS_BAR_RADIUS => th.bar_radius = v,
        WS_MAX_AMP => th.max_amplitude = v,
        WS_DOT_SIZE => th.dot_size = v,
        WS_DOT_GAP_Y => th.dot_gap_y = v,
        WS_CURVE_SMOOTH => th.curve_smoothing = v,
        WS_RING_INNER => th.ring_inner = v,
        WS_RING_LINE => th.ring_line = v,
        WS_OPACITY => th.wave_opacity = v,
        WS_ANGLE => th.gradient_angle = v % 360,
        WS_SENSITIVITY => th.sensitivity = v,
        WS_SMOOTHING => th.smoothing = v,
        WS_FALLOFF => th.falloff = v,
        WS_CONTRAST => th.amplitude_contrast = v,
        WS_DYNAMIC_RANGE => th.dynamic_range = v,
        _ => {}
    }
}
fn wave_slider_fraction(rect: &RECT, x: i32) -> f32 {
    let left = rect.left + SLIDER_LABEL_W;
    let right = (rect.right - SLIDER_VALUE_W).max(left + 1);
    ((x - left) as f32 / (right - left) as f32).clamp(0.0, 1.0)
}
fn add_wave_slider(v: &mut Vec<UiControl>, th: &WidgetTheme, k: u8, y: i32, width: i32) {
    let (label, unit, min, max) = wave_slider_info(k);
    let cur = wave_slider_get(th, k);
    let mut q = ctl(WidgetAction::WaveSlider(k), 0, y, width, 26, label);
    q.style = UiStyle::Slider;
    q.value = ((cur - min) as f32 / (max - min).max(1) as f32).clamp(0.0, 1.0);
    q.value_text = format!("{} {}", cur, unit);
    v.push(q);
}
fn push_wave_controls(v: &mut Vec<UiControl>, m: &WidgetManager, c: &Clock, width: i32, gap: i32) {
    let tab = m.tab.min(2);
    let tabs = ["样式", "配色", "动态"];
    let tw = (width - 2 * gap) / 3;
    for (i, name) in tabs.iter().enumerate() {
        let mut t = ctl(
            WidgetAction::Tab(i),
            i as i32 * (tw + gap),
            302,
            tw,
            32,
            name,
        );
        t.active = tab == i;
        v.push(t);
    }
    let th = &c.theme;
    match tab {
        0 => {
            let cw = (width - 2 * gap) / 3;
            let ch = 62;
            for (i, st) in WAVE_STYLES.iter().enumerate() {
                let col = (i % 3) as i32;
                let row = (i / 3) as i32;
                let mut q = ctl(
                    WidgetAction::WaveStylePreset(i),
                    col * (cw + gap),
                    346 + row * (ch + 8),
                    cw,
                    ch,
                    wave_style_name(*st),
                );
                q.style = UiStyle::Card;
                q.active = th.wave == *st;
                v.push(q);
            }
            let sy = 346 + 2 * (ch + 8) + 4;
            let keys: &[u8] = match th.wave {
                WaveStyle::Mirror | WaveStyle::Bars | WaveStyle::Dual => {
                    &[WS_BAR_WIDTH, WS_BAR_GAP, WS_BAR_RADIUS, WS_MAX_AMP]
                }
                WaveStyle::Dots => &[WS_DOT_SIZE, WS_BAR_GAP, WS_DOT_GAP_Y, WS_MAX_AMP],
                WaveStyle::Curve => &[WS_BAR_WIDTH, WS_CURVE_SMOOTH, WS_MAX_AMP],
                WaveStyle::Ring => &[WS_RING_INNER, WS_RING_LINE, WS_MAX_AMP],
            };
            for (row, k) in keys.iter().enumerate() {
                add_wave_slider(v, th, *k, sy + row as i32 * 30, width);
            }
        }
        1 => {
            let cols: usize = 5;
            let cw = (width - (cols as i32 - 1) * 6) / cols as i32;
            let ch = 44;
            for (i, p) in WAVE_PALETTES.iter().enumerate() {
                let col = (i % cols) as i32;
                let row = (i / cols) as i32;
                let (a, b) = wave_palette_colors(*p);
                let mut q = ctl(
                    WidgetAction::PalettePreset(i),
                    col * (cw + 6),
                    346 + row * (ch + 6),
                    cw,
                    ch,
                    wave_palette_name(*p),
                );
                q.style = UiStyle::Palette;
                q.swatch = Some(a);
                q.swatch_b = Some(b);
                q.active = th.palette == *p;
                v.push(q);
            }
            let y = 346 + 3 * (ch + 6) + 4;
            let n = if th.gradient { 4 } else { 3 };
            let bw = (width - (n - 1) * 6) / n;
            let mut g = ctl(
                WidgetAction::GradientToggle,
                0,
                y,
                bw,
                30,
                if th.gradient {
                    "渐变：开"
                } else {
                    "渐变：关"
                },
            );
            g.active = th.gradient;
            v.push(g);
            let mut gl = ctl(
                WidgetAction::GlowToggle,
                bw + 6,
                y,
                bw,
                30,
                if th.glow {
                    "发光：开"
                } else {
                    "发光：关"
                },
            );
            gl.active = th.glow;
            v.push(gl);
            let mut a = ctl(WidgetAction::EditColorA, 2 * (bw + 6), y, bw, 30, "起始色");
            a.swatch = Some(th.color_a);
            v.push(a);
            if th.gradient {
                let mut b = ctl(WidgetAction::EditColorB, 3 * (bw + 6), y, bw, 30, "结束色");
                b.swatch = Some(th.color_b);
                v.push(b);
            }
            add_wave_slider(v, th, WS_OPACITY, y + 38, width);
            if th.gradient {
                add_wave_slider(v, th, WS_ANGLE, y + 68, width);
            }
        }
        _ => {
            add_wave_slider(v, th, WS_SENSITIVITY, 346, width);
            add_wave_slider(v, th, WS_SMOOTHING, 376, width);
            add_wave_slider(v, th, WS_FALLOFF, 406, width);
            add_wave_slider(v, th, WS_CONTRAST, 436, width);
            add_wave_slider(v, th, WS_DYNAMIC_RANGE, 466, width);
            v.push(display(0, 498, width, 22, "频段范围"));
            let bands = [WaveBand::Full, WaveBand::Low, WaveBand::Mid, WaveBand::High];
            let bw = (width - 3 * 6) / 4;
            for (i, band) in bands.iter().enumerate() {
                let mut q = ctl(
                    WidgetAction::BandPreset(i),
                    i as i32 * (bw + 6),
                    522,
                    bw,
                    30,
                    wave_band_name(*band),
                );
                q.active = th.band == *band;
                v.push(q);
            }
            v.push(display(0, 558, width, 22, "静音状态"));
            let silences = [
                SilenceMode::Baseline,
                SilenceMode::Hidden,
                SilenceMode::Breath,
            ];
            let sw = (width - 2 * 6) / 3;
            for (i, mode) in silences.iter().enumerate() {
                let mut q = ctl(
                    WidgetAction::SilencePreset(i),
                    i as i32 * (sw + 6),
                    582,
                    sw,
                    30,
                    silence_name(*mode),
                );
                q.active = th.silence == *mode;
                v.push(q);
            }
        }
    }
    v.push(ctl(
        WidgetAction::ResetWave,
        width - 120,
        618,
        120,
        30,
        "恢复默认设置",
    ));
    v.push(display(
        0,
        618,
        width - 128,
        30,
        "实时应用中 · 位置/缩放请在组件列表点「编辑布局」",
    ));
}

fn widget_controls(m: &WidgetManager, width: i32) -> Vec<UiControl> {
    let mut v = Vec::new();
    let gap = 8;
    if m.picker {
        v.push(ctl(WidgetAction::Back, 0, 88, 72, 30, "← 返回"));
        let cw = (width - gap) / 2;
        let mut a = ctl(WidgetAction::PickClock, 0, 128, cw, 232, "时间日期");
        a.style = UiStyle::Card;
        v.push(a);
        let mut b = ctl(WidgetAction::PickWave, cw + gap, 128, cw, 232, "声浪");
        b.style = UiStyle::Card;
        v.push(b);
        return v;
    }
    if let Some(c) = m.clocks.iter().find(|c| Some(c.id) == m.selected) {
        v.push(ctl(WidgetAction::Back, 0, 88, 72, 30, "← 返回"));
        if c.kind == WidgetKind::Wave {
            push_wave_controls(&mut v, m, c, width, gap);
            return v;
        }
        let tab_names = [
            "外观",
            match c.kind {
                WidgetKind::Clock => "内容",
                WidgetKind::Wave => "声浪参数",
            },
            "位置与尺寸",
        ];
        let tw = (width - 2 * gap) / 3;
        for (i, name) in tab_names.iter().enumerate() {
            let mut t = ctl(
                WidgetAction::Tab(i),
                i as i32 * (tw + gap),
                248,
                tw,
                32,
                name,
            );
            t.active = m.tab == i;
            v.push(t);
        }
        match (c.kind, m.tab) {
            (_, 2) => {
                v.push(display(
                    0,
                    292,
                    width,
                    24,
                    &format!(
                        "位置 X {} · Y {}      大小 {} × {} DIP",
                        c.layout.x, c.layout.y, c.layout.width, c.layout.height
                    ),
                ));
                let gw = (width - gap) / 2;
                v.push(ctl(WidgetAction::WidthMinus, 0, 326, 32, 32, "−"));
                v.push(display(
                    36,
                    326,
                    gw - 72,
                    32,
                    &format!("宽度 {}", c.layout.width),
                ));
                v.push(ctl(WidgetAction::WidthPlus, gw - 32, 326, 32, 32, "+"));
                let hx = gw + gap;
                v.push(ctl(WidgetAction::HeightMinus, hx, 326, 32, 32, "−"));
                v.push(display(
                    hx + 36,
                    326,
                    gw - 72,
                    32,
                    &format!("高度 {}", c.layout.height),
                ));
                v.push(ctl(
                    WidgetAction::HeightPlus,
                    hx + gw - 32,
                    326,
                    32,
                    32,
                    "+",
                ));
                v.push(ctl(WidgetAction::CenterH, 0, 366, gw, 32, "水平居中"));
                v.push(ctl(
                    WidgetAction::CenterV,
                    gw + gap,
                    366,
                    gw,
                    32,
                    "垂直居中",
                ));
                let mut q = ctl(
                    WidgetAction::ToggleEditing,
                    0,
                    406,
                    gw,
                    32,
                    if m.editing {
                        "退出布局编辑"
                    } else {
                        "编辑布局"
                    },
                );
                q.active = m.editing;
                v.push(q);
                v.push(display(gw + gap, 406, gw, 32, "编辑时显示细线边框与手柄"));
                v.push(display(
                    0,
                    448,
                    width,
                    32,
                    "拖动组件可移动，拖动右下角可缩放；锁定后不会误触。",
                ));
            }
            (WidgetKind::Clock, 0) => {
                let cw4 = (width - 3 * gap) / 4;
                let names = ["极简透明", "经典上下", "横向布局", "卡片布局"];
                let layouts = [
                    ClockLayout::Minimal,
                    ClockLayout::Classic,
                    ClockLayout::Horizontal,
                    ClockLayout::Card,
                ];
                for (i, name) in names.iter().enumerate() {
                    let mut q = ctl(
                        WidgetAction::LayoutPreset(i),
                        i as i32 * (cw4 + gap),
                        292,
                        cw4,
                        32,
                        name,
                    );
                    q.active = c.theme.layout == layouts[i];
                    v.push(q);
                }
                let half = (width - gap) / 2;
                v.push(ctl(
                    WidgetAction::FontCycle,
                    0,
                    332,
                    half,
                    32,
                    &format!("字体：{}", c.theme.font),
                ));
                v.push(ctl(
                    WidgetAction::AlignCycle,
                    half + gap,
                    332,
                    half,
                    32,
                    &format!("对齐：{}", align_name(c.theme.align)),
                ));
                v.push(ctl(WidgetAction::SizeMinus, 0, 372, 32, 32, "−"));
                v.push(display(36, 372, 104, 32, &format!("字号 {}", c.theme.size)));
                v.push(ctl(WidgetAction::SizePlus, 140, 372, 32, 32, "+"));
                let cw3 = (width - 2 * gap) / 3;
                let colors = [
                    (WidgetAction::TextColorCycle, "文字颜色", c.theme.text),
                    (WidgetAction::AccentColorCycle, "强调色", c.theme.accent),
                    (WidgetAction::BgColorCycle, "背景色", c.theme.bg),
                ];
                for (i, (action, label, color)) in colors.iter().enumerate() {
                    let mut q = ctl(*action, i as i32 * (cw3 + gap), 412, cw3, 32, label);
                    q.swatch = Some(*color);
                    v.push(q);
                }
                let gw = (width - 2 * gap) / 3;
                let groups = [
                    (
                        WidgetAction::OpacityMinus,
                        WidgetAction::OpacityPlus,
                        format!("不透明度 {}%", c.theme.opacity),
                    ),
                    (
                        WidgetAction::RadiusMinus,
                        WidgetAction::RadiusPlus,
                        format!("圆角 {}", c.theme.radius),
                    ),
                    (
                        WidgetAction::PaddingMinus,
                        WidgetAction::PaddingPlus,
                        format!("内边距 {}", c.theme.padding),
                    ),
                ];
                for (i, (minus, plus, label)) in groups.iter().enumerate() {
                    let x = i as i32 * (gw + gap);
                    v.push(ctl(*minus, x, 452, 32, 32, "−"));
                    v.push(display(x + 36, 452, gw - 72, 32, label));
                    v.push(ctl(*plus, x + gw - 32, 452, 32, 32, "+"));
                }
            }
            (WidgetKind::Clock, 1) => {
                let cw4 = (width - 3 * gap) / 4;
                let names = ["显示秒数", "显示日期", "显示星期"];
                let acts = [
                    WidgetAction::SecondsToggle,
                    WidgetAction::DateToggle,
                    WidgetAction::WeekdayToggle,
                ];
                let flags = [c.seconds, c.date, c.weekday];
                for i in 0..3 {
                    let mut q = ctl(acts[i], i as i32 * (cw4 + gap), 292, cw4, 32, names[i]);
                    q.active = flags[i];
                    v.push(q);
                }
                v.push(ctl(
                    WidgetAction::TwelveToggle,
                    (cw4 + gap) * 3,
                    292,
                    cw4,
                    32,
                    if c.twelve {
                        "小时制：12"
                    } else {
                        "小时制：24"
                    },
                ));
                v.push(display(
                    0,
                    340,
                    width,
                    32,
                    "关闭日期与星期时只显示时间；开启秒数后每秒刷新。",
                ));
            }
            (WidgetKind::Wave, 0) => {
                let cw4 = (width - 3 * gap) / 4;
                let names = ["蓝紫", "青蓝", "白色", "自定义"];
                let pals = [
                    WavePalette::BluePurple,
                    WavePalette::CyanBlue,
                    WavePalette::White,
                    WavePalette::Custom,
                ];
                for (i, name) in names.iter().enumerate() {
                    let mut q = ctl(
                        WidgetAction::PalettePreset(i),
                        i as i32 * (cw4 + gap),
                        292,
                        cw4,
                        32,
                        name,
                    );
                    q.active = c.theme.palette == pals[i];
                    v.push(q);
                }
                let cw3 = (width - 2 * gap) / 3;
                let mut g = ctl(
                    WidgetAction::GradientToggle,
                    0,
                    332,
                    cw3,
                    32,
                    if c.theme.gradient {
                        "渐变：开"
                    } else {
                        "渐变：关"
                    },
                );
                g.active = c.theme.gradient;
                v.push(g);
                let mut a = ctl(WidgetAction::ColorACycle, cw3 + gap, 332, cw3, 32, "起始色");
                a.swatch = Some(c.theme.color_a);
                v.push(a);
                let mut b = ctl(
                    WidgetAction::ColorBCycle,
                    2 * (cw3 + gap),
                    332,
                    cw3,
                    32,
                    "结束色",
                );
                b.swatch = Some(c.theme.color_b);
                v.push(b);
                v.push(display(
                    0,
                    372,
                    width,
                    32,
                    "纯色模式使用起始色；选自定义后可点击颜色循环切换。",
                ));
            }
            (WidgetKind::Wave, 1) => {
                let cw3 = (width - 2 * gap) / 3;
                let names = ["镜像柱形", "单向柱形", "平滑曲线"];
                let styles = [WaveStyle::Mirror, WaveStyle::Bars, WaveStyle::Curve];
                for (i, name) in names.iter().enumerate() {
                    let mut q = ctl(
                        WidgetAction::WaveStylePreset(i),
                        i as i32 * (cw3 + gap),
                        292,
                        cw3,
                        32,
                        name,
                    );
                    q.active = c.theme.wave == styles[i];
                    v.push(q);
                }
                let gw = (width - 2 * gap) / 3;
                let groups = [
                    (
                        WidgetAction::BarWidthMinus,
                        WidgetAction::BarWidthPlus,
                        format!("波形宽度 {}", c.theme.bar_width),
                    ),
                    (
                        WidgetAction::BarGapMinus,
                        WidgetAction::BarGapPlus,
                        format!("间距 {}", c.theme.bar_gap),
                    ),
                    (
                        WidgetAction::BarRadiusMinus,
                        WidgetAction::BarRadiusPlus,
                        format!("圆角 {}", c.theme.bar_radius),
                    ),
                ];
                for (i, (minus, plus, label)) in groups.iter().enumerate() {
                    let x = i as i32 * (gw + gap);
                    v.push(ctl(*minus, x, 332, 32, 32, "−"));
                    v.push(display(x + 36, 332, gw - 72, 32, label));
                    v.push(ctl(*plus, x + gw - 32, 332, 32, 32, "+"));
                }
                v.push(display(
                    0,
                    372,
                    width,
                    32,
                    "波形数量随组件宽度自动计算；静音时保持细微的静态基线。",
                ));
            }
            _ => {}
        }
        if m.confirm_delete {
            v.push(display(
                0,
                552,
                width - 216,
                32,
                "确认删除该组件？此操作不可恢复",
            ));
            v.push(ctl(
                WidgetAction::DeleteCancel,
                width - 208,
                552,
                96,
                32,
                "取消",
            ));
            let mut q = ctl(
                WidgetAction::DeleteConfirm,
                width - 104,
                552,
                104,
                32,
                "确认删除",
            );
            q.active = true;
            v.push(q);
        } else {
            let mut q = ctl(
                WidgetAction::LockToggle,
                0,
                552,
                140,
                32,
                if c.layout.locked {
                    "解除锁定"
                } else {
                    "锁定位置"
                },
            );
            q.active = c.layout.locked;
            v.push(q);
            v.push(ctl(
                WidgetAction::EnableToggle,
                148,
                552,
                140,
                32,
                if c.enabled {
                    "停用组件"
                } else {
                    "启用组件"
                },
            ));
            v.push(ctl(WidgetAction::DeleteAsk, 296, 552, 114, 32, "删除组件"));
        }
        return v;
    }
    let mut edit_layout = ctl(
        WidgetAction::ToggleEditing,
        width - 250,
        88,
        118,
        32,
        if m.editing {
            "退出布局编辑"
        } else {
            "编辑布局"
        },
    );
    edit_layout.active = m.editing;
    v.push(edit_layout);
    let mut add = ctl(
        WidgetAction::OpenPicker,
        width - 124,
        88,
        124,
        32,
        "＋ 添加组件",
    );
    add.active = true;
    v.push(add);
    let cw = (width - gap) / 2;
    let ch = 92;
    let visible = m.clocks.len().saturating_sub(m.scroll).min(8);
    for i in 0..visible {
        let idx = m.scroll + i;
        let x = (i as i32 % 2) * (cw + gap);
        let y = 136 + (i as i32 / 2) * (ch + 12);
        let mut card = ctl(WidgetAction::Card(idx), x, y, cw, ch, &widget_title(m, idx));
        card.style = UiStyle::Card;
        v.push(card);
        let c = &m.clocks[idx];
        let mut sw = ctl(
            WidgetAction::CardToggle(idx),
            x + cw - 60,
            y + 16,
            44,
            26,
            "",
        );
        sw.style = UiStyle::Toggle;
        sw.active = matches!(c.lifecycle(), WidgetLifecycle::Visible);
        v.push(sw);
    }
    v
}
fn color_luma(color: u32) -> f32 {
    let r = (color & 0xff) as f32 / 255.0;
    let g = ((color >> 8) & 0xff) as f32 / 255.0;
    let b = ((color >> 16) & 0xff) as f32 / 255.0;
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
fn preview_backdrop(c: &Clock) -> u32 {
    let lit = match c.kind {
        WidgetKind::Clock => color_luma(c.theme.text),
        WidgetKind::Wave => color_luma(c.theme.color_a).max(color_luma(c.theme.color_b)),
    };
    if lit > 0.55 {
        theme::c(0x1D2433)
    } else {
        theme::c(0xF1F4F9)
    }
}
unsafe fn draw_clock_preview(dc: HDC, area: RECT, c: &Clock, backdrop: u32) {
    let w = (area.right - area.left).max(1);
    let h = (area.bottom - area.top).max(1);
    let th = &c.theme;
    let time = c.time_text();
    let date = c.date_text();
    let has_date = !date.is_empty();
    let factor = h as f32 / c.layout.height.max(1) as f32;
    if th.opacity > 0 {
        let col = theme::mix(backdrop, th.bg, th.opacity as f32 / 100.0);
        let rad = (th.radius.clamp(0, 80) as f32 * factor).round() as i32;
        manager::rounded_fill(dc, area, col, rad);
    }
    let mut time_px = (th.size as f32 * factor).round() as i32;
    if th.layout == ClockLayout::Horizontal {
        time_px = (time_px as f32 * 0.78).round() as i32;
    }
    let max_w = if th.layout == ClockLayout::Horizontal {
        w as f32 * 0.42
    } else {
        w as f32 * 0.92
    };
    let tw_est = em_width(&time) * time_px as f32;
    if tw_est > max_w {
        time_px = (time_px as f32 * max_w / tw_est).round() as i32;
    }
    if has_date {
        let dw_est = em_width(&date) * (time_px as f32 * 0.42).max(6.0);
        if dw_est > max_w {
            time_px = (time_px as f32 * max_w / dw_est).round() as i32;
        }
    }
    let time_px = time_px.clamp(6, h.max(6));
    let date_px = ((time_px as f32 * 0.42).round() as i32).clamp(6, h.max(6));
    let centered = matches!(th.align, TextAlign::Center);
    if th.layout == ClockLayout::Horizontal {
        let split = area.left + (w as f32 * 0.56) as i32;
        manager::label(
            dc,
            RECT {
                left: area.left,
                right: split,
                ..area
            },
            &time,
            time_px,
            th.text,
            true,
        );
        if has_date {
            manager::label(
                dc,
                RECT {
                    left: split,
                    right: area.right,
                    ..area
                },
                &date,
                date_px,
                th.accent,
                true,
            );
        }
        return;
    }
    let gap = (time_px / 16).max(1);
    let divider = if th.layout == ClockLayout::Classic && has_date {
        (h / 60).max(1)
    } else {
        0
    };
    let block = time_px
        + if has_date {
            gap * 2 + divider + date_px
        } else {
            0
        };
    let mut y = area.top + (h - block).max(0) / 2;
    manager::label(
        dc,
        RECT {
            left: area.left,
            top: y,
            right: area.right,
            bottom: y + time_px,
        },
        &time,
        time_px,
        th.text,
        centered,
    );
    y += time_px;
    if has_date {
        y += gap;
        if divider > 0 {
            let dw = (w as f32 * 0.34) as i32;
            let lx = area.left + (w - dw) / 2;
            manager::rounded_fill(
                dc,
                RECT {
                    left: lx,
                    top: y,
                    right: lx + dw,
                    bottom: y + divider,
                },
                th.accent,
                divider,
            );
            y += divider;
        }
        y += gap;
        manager::label(
            dc,
            RECT {
                left: area.left,
                top: y,
                right: area.right,
                bottom: y + date_px,
            },
            &date,
            date_px,
            th.accent,
            centered,
        );
    }
}
unsafe fn gdi_rounded_fill(dc: HDC, rect: RECT, color: u32, diameter: i32) {
    if diameter <= 1 {
        let brush = CreateSolidBrush(COLORREF(color));
        FillRect(dc, &rect, brush);
        let _ = DeleteObject(brush.into());
    } else {
        manager::rounded_fill(dc, rect, color, diameter);
    }
}
unsafe fn gdi_wave_prim(dc: HDC, p: &WavePrim, color: u32, expand: f32) {
    match *p {
        WavePrim::Bar { x, y, w, h, r, .. } => {
            let e = expand.max(0.0);
            let rect = RECT {
                left: (x - e).floor() as i32,
                top: (y - e).floor() as i32,
                right: (x + w + e).ceil() as i32,
                bottom: (y + h + e).ceil() as i32,
            };
            gdi_rounded_fill(dc, rect, color, ((r + e) * 2.0).round() as i32);
        }
        WavePrim::Dot { cx, cy, r, .. } => {
            let rr = r + expand.max(0.0);
            gdi_rounded_fill(
                dc,
                RECT {
                    left: (cx - rr).floor() as i32,
                    top: (cy - rr).floor() as i32,
                    right: (cx + rr).ceil() as i32,
                    bottom: (cy + rr).ceil() as i32,
                },
                color,
                (rr * 2.0).round() as i32,
            );
        }
        WavePrim::Line {
            x1, y1, x2, y2, w, ..
        } => {
            let pen = CreatePen(
                PS_SOLID,
                ((w + expand * 2.0).round() as i32).max(1),
                COLORREF(color),
            );
            if pen.is_invalid() {
                return;
            }
            let old = SelectObject(dc, pen.into());
            let _ = MoveToEx(dc, x1.round() as i32, y1.round() as i32, None);
            let _ = LineTo(dc, x2.round() as i32, y2.round() as i32);
            SelectObject(dc, old);
            let _ = DeleteObject(pen.into());
        }
    }
}

unsafe fn draw_wave_preview(dc: HDC, area: RECT, c: &Clock, backdrop: u32) {
    let th = &c.theme;
    let aw = (area.right - area.left) as f32;
    let ah = (area.bottom - area.top) as f32;
    if aw <= 0.0 || ah <= 0.0 {
        return;
    }
    if th.opacity > 0 {
        let col = theme::mix(backdrop, th.bg, th.opacity as f32 / 100.0);
        manager::rounded_fill(dc, area, col, 8);
    }
    let bands = wave_spectrum(c, (1u64 << 63) | c.id);
    let ss = (ah / c.layout.height.max(1) as f32).clamp(0.25, 4.0);
    let mut scaled = th.clone();
    scaled.bar_width = (th.bar_width as f32 * ss).round().clamp(1.0, 48.0) as i32;
    scaled.bar_gap = (th.bar_gap as f32 * ss).round().clamp(0.0, 48.0) as i32;
    scaled.bar_radius = (th.bar_radius as f32 * ss).round().clamp(0.0, 24.0) as i32;
    scaled.dot_size = (th.dot_size as f32 * ss).round().clamp(1.0, 32.0) as i32;
    scaled.dot_gap_y = (th.dot_gap_y as f32 * ss).round().clamp(1.0, 40.0) as i32;
    scaled.ring_line = (th.ring_line as f32 * ss).round().clamp(1.0, 24.0) as i32;
    let prims = wave_primitives(
        &scaled,
        &bands,
        area.left as f32 + 2.0,
        area.top as f32 + 2.0,
        (aw - 4.0).max(1.0),
        (ah - 4.0).max(1.0),
    );
    let (sn, cs) = (th.gradient_angle as f32).to_radians().sin_cos();
    let cx = (area.left + area.right) as f32 * 0.5;
    let cy = (area.top + area.bottom) as f32 * 0.5;
    let half = ((aw * cs.abs() + ah * sn.abs()) * 0.5).max(1.0);
    let color_for = |px: f32, py: f32, alpha: f32| -> u32 {
        let t = (((px - cx) * cs + (py - cy) * sn) / (2.0 * half) + 0.5).clamp(0.0, 1.0);
        let base = if th.gradient {
            theme::mix(th.color_a, th.color_b, t)
        } else {
            th.color_a
        };
        theme::mix(backdrop, base, alpha.clamp(0.0, 1.0))
    };
    let wop = th.wave_opacity.clamp(0, 100) as f32 / 100.0;
    if th.glow && wop > 0.0 {
        for p in &prims {
            let (px, py) = match *p {
                WavePrim::Bar { x, y, w, h, .. } => (x + w * 0.5, y + h * 0.5),
                WavePrim::Dot { cx, cy, .. } => (cx, cy),
                WavePrim::Line { x1, y1, x2, y2, .. } => ((x1 + x2) * 0.5, (y1 + y2) * 0.5),
            };
            let alpha = wop
                * match *p {
                    WavePrim::Bar { alpha, .. }
                    | WavePrim::Dot { alpha, .. }
                    | WavePrim::Line { alpha, .. } => alpha,
                };
            gdi_wave_prim(dc, p, color_for(px, py, alpha * 0.22), 2.0);
        }
    }
    for p in &prims {
        let (px, py, a) = match *p {
            WavePrim::Bar {
                x, y, w, h, alpha, ..
            } => (x + w * 0.5, y + h * 0.5, alpha),
            WavePrim::Dot { cx, cy, alpha, .. } => (cx, cy, alpha),
            WavePrim::Line {
                x1,
                y1,
                x2,
                y2,
                alpha,
                ..
            } => ((x1 + x2) * 0.5, (y1 + y2) * 0.5, alpha),
        };
        gdi_wave_prim(dc, p, color_for(px, py, a * wop), 0.0);
    }
}

unsafe fn draw_widget_preview(dc: HDC, area: RECT, c: &Clock, backdrop: u32) {
    match c.kind {
        WidgetKind::Clock => draw_clock_preview(dc, area, c, backdrop),
        WidgetKind::Wave => draw_wave_preview(dc, area, c, backdrop),
    }
}
pub(super) unsafe fn paint(dc: HDC, dpi: u32, left: i32, right: i32) {
    let px = |n: i32| manager::scale(n, dpi);
    let p = theme::colors();
    let width = page_width();
    let _ = right;
    let to_px = |r: RECT| RECT {
        left: left + px(r.left),
        top: px(r.top),
        right: left + px(r.right),
        bottom: px(r.bottom),
    };
    MANAGER.with_borrow(|m| {
        let controls = widget_controls(m, width);
        let hover = m.hover;
        for c in &controls {
            let r = to_px(c.rect);
            let hovered = hover.map_or(false, |(hx, hy)| {
                hx >= c.rect.left && hx < c.rect.right && hy >= c.rect.top && hy < c.rect.bottom
            });
            match c.style {
                UiStyle::Display => {
                    manager::label(dc, r, &c.text, px(13), p.muted, true);
                }
                UiStyle::Toggle => {
                    let height = (r.bottom - r.top).max(1);
                    manager::rounded_fill(
                        dc,
                        r,
                        if c.active {
                            p.accent
                        } else {
                            theme::mix(p.bg, p.text, 0.2)
                        },
                        height,
                    );
                    let inset = px(3);
                    let th = (height - inset * 2).max(1);
                    let tx = if c.active {
                        r.right - inset - th
                    } else {
                        r.left + inset
                    };
                    manager::rounded_fill(
                        dc,
                        RECT {
                            left: tx,
                            top: r.top + inset,
                            right: tx + th,
                            bottom: r.bottom - inset,
                        },
                        0xffffff,
                        th,
                    );
                }
                UiStyle::Card => match c.action {
                    WidgetAction::Card(idx) => {
                        let Some(cw) = m.clocks.get(idx) else {
                            continue;
                        };
                        let border = if hovered {
                            p.accent
                        } else {
                            theme::mix(p.bg, p.text, 0.08)
                        };
                        manager::rounded_fill(dc, r, border, px(14));
                        manager::rounded_fill(
                            dc,
                            RECT {
                                left: r.left + px(1),
                                top: r.top + px(1),
                                right: r.right - px(1),
                                bottom: r.bottom - px(1),
                            },
                            if hovered {
                                theme::mix(p.bg, p.accent, 0.06)
                            } else {
                                p.bg
                            },
                            px(13),
                        );
                        let bg = preview_backdrop(cw);
                        let thumb = RECT {
                            left: r.left + px(12),
                            top: r.top + px(14),
                            right: r.left + px(88),
                            bottom: r.top + px(74),
                        };
                        manager::rounded_fill(dc, thumb, bg, px(10));
                        draw_widget_preview(
                            dc,
                            RECT {
                                left: thumb.left + px(3),
                                top: thumb.top + px(3),
                                right: thumb.right - px(3),
                                bottom: thumb.bottom - px(3),
                            },
                            cw,
                            bg,
                        );
                        let tx = r.left + px(102);
                        let tr = r.right - px(66);
                        manager::label(
                            dc,
                            RECT {
                                left: tx,
                                top: r.top + px(12),
                                right: tr,
                                bottom: r.top + px(36),
                            },
                            &c.text,
                            px(15),
                            p.text,
                            false,
                        );
                        manager::label(
                            dc,
                            RECT {
                                left: tx,
                                top: r.top + px(38),
                                right: tr,
                                bottom: r.top + px(56),
                            },
                            &widget_preset_name(cw),
                            px(12),
                            p.muted,
                            false,
                        );
                        manager::rounded_fill(
                            dc,
                            RECT {
                                left: tx,
                                top: r.top + px(66),
                                right: tx + px(6),
                                bottom: r.top + px(72),
                            },
                            if matches!(cw.lifecycle(), WidgetLifecycle::Visible) {
                                p.accent
                            } else {
                                p.muted
                            },
                            px(6),
                        );
                        manager::label(
                            dc,
                            RECT {
                                left: tx + px(12),
                                top: r.top + px(60),
                                right: tr,
                                bottom: r.top + px(80),
                            },
                            widget_status(cw),
                            px(11),
                            p.muted,
                            false,
                        );
                    }
                    WidgetAction::PickClock | WidgetAction::PickWave => {
                        let kind = if c.action == WidgetAction::PickClock {
                            WidgetKind::Clock
                        } else {
                            WidgetKind::Wave
                        };
                        manager::rounded_fill(
                            dc,
                            r,
                            if hovered {
                                p.accent
                            } else {
                                theme::mix(p.bg, p.text, 0.08)
                            },
                            px(14),
                        );
                        manager::rounded_fill(
                            dc,
                            RECT {
                                left: r.left + px(1),
                                top: r.top + px(1),
                                right: r.right - px(1),
                                bottom: r.bottom - px(1),
                            },
                            if hovered {
                                theme::mix(p.bg, p.accent, 0.06)
                            } else {
                                p.bg
                            },
                            px(13),
                        );
                        let prev = RECT {
                            left: r.left + px(16),
                            top: r.top + px(16),
                            right: r.right - px(16),
                            bottom: r.top + px(122),
                        };
                        let template = match kind {
                            WidgetKind::Clock => Clock::new(0, 0),
                            WidgetKind::Wave => Clock::new_wave(0, 0),
                        };
                        let bg = preview_backdrop(&template);
                        manager::rounded_fill(dc, prev, bg, px(12));
                        draw_widget_preview(
                            dc,
                            RECT {
                                left: prev.left + px(6),
                                top: prev.top + px(4),
                                right: prev.right - px(6),
                                bottom: prev.bottom - px(4),
                            },
                            &template,
                            bg,
                        );
                        let icon = RECT {
                            left: r.left + px(16),
                            top: r.top + px(136),
                            right: r.left + px(42),
                            bottom: r.top + px(162),
                        };
                        manager::rounded_fill(dc, icon, theme::mix(p.bg, p.accent, 0.18), px(8));
                        manager::label(
                            dc,
                            icon,
                            if kind == WidgetKind::Clock {
                                "时"
                            } else {
                                "声"
                            },
                            px(15),
                            p.accent,
                            true,
                        );
                        manager::label(
                            dc,
                            RECT {
                                left: r.left + px(52),
                                top: r.top + px(134),
                                right: r.right - px(16),
                                bottom: r.top + px(166),
                            },
                            &c.text,
                            px(18),
                            p.text,
                            false,
                        );
                        manager::label(
                            dc,
                            RECT {
                                left: r.left + px(16),
                                top: r.top + px(172),
                                right: r.right - px(16),
                                bottom: r.bottom - px(14),
                            },
                            if kind == WidgetKind::Clock {
                                "大号时间与日期，四种布局与自定义配色"
                            } else {
                                "系统输出音频的实时波形，三种样式"
                            },
                            px(12),
                            p.muted,
                            false,
                        );
                    }
                    WidgetAction::WaveStylePreset(i) => {
                        let Some(style) = WAVE_STYLES.get(i).copied() else {
                            continue;
                        };
                        let border = if c.active {
                            p.accent
                        } else if hovered {
                            theme::mix(p.bg, p.text, 0.25)
                        } else {
                            theme::mix(p.bg, p.text, 0.08)
                        };
                        manager::rounded_fill(dc, r, border, px(10));
                        manager::rounded_fill(
                            dc,
                            RECT {
                                left: r.left + px(1),
                                top: r.top + px(1),
                                right: r.right - px(1),
                                bottom: r.bottom - px(1),
                            },
                            p.bg,
                            px(9),
                        );
                        let prev = RECT {
                            left: r.left + px(5),
                            top: r.top + px(4),
                            right: r.right - px(5),
                            bottom: r.bottom - px(22),
                        };
                        if let Some(base) = m.clocks.iter().find(|x| Some(x.id) == m.selected) {
                            let mut tc = base.clone();
                            tc.id = 0x7A00 + i as u64;
                            tc.theme.wave = style;
                            tc.theme.opacity = 0;
                            let bg = preview_backdrop(&tc);
                            manager::rounded_fill(dc, prev, bg, px(5));
                            draw_wave_preview(
                                dc,
                                RECT {
                                    left: prev.left + px(2),
                                    top: prev.top + px(2),
                                    right: prev.right - px(2),
                                    bottom: prev.bottom - px(2),
                                },
                                &tc,
                                bg,
                            );
                        }
                        manager::label(
                            dc,
                            RECT {
                                left: r.left + px(4),
                                top: r.bottom - px(21),
                                right: r.right - px(4),
                                bottom: r.bottom - px(2),
                            },
                            &c.text,
                            px(12),
                            if c.active { p.accent } else { p.text },
                            true,
                        );
                    }
                    _ => {}
                },
                UiStyle::Palette => {
                    let a = c.swatch.unwrap_or(0);
                    let b = c.swatch_b.unwrap_or(a);
                    let border = if c.active {
                        p.accent
                    } else if hovered {
                        theme::mix(p.bg, p.text, 0.25)
                    } else {
                        theme::mix(p.bg, p.text, 0.08)
                    };
                    manager::rounded_fill(dc, r, border, px(9));
                    manager::rounded_fill(
                        dc,
                        RECT {
                            left: r.left + px(1),
                            top: r.top + px(1),
                            right: r.right - px(1),
                            bottom: r.bottom - px(1),
                        },
                        p.bg,
                        px(8),
                    );
                    let strip = RECT {
                        left: r.left + px(5),
                        top: r.top + px(4),
                        right: r.right - px(5),
                        bottom: r.top + px(23),
                    };
                    if strip.right > strip.left && strip.bottom > strip.top {
                        let steps = 14;
                        for k in 0..steps {
                            let x0 = strip.left + (strip.right - strip.left) * k / steps;
                            let x1 = strip.left + (strip.right - strip.left) * (k + 1) / steps;
                            let t = k as f32 / (steps - 1) as f32;
                            let color = theme::mix(a, b, t);
                            let brush = CreateSolidBrush(COLORREF(color));
                            let rr = RECT {
                                left: x0,
                                top: strip.top,
                                right: x1,
                                bottom: strip.bottom,
                            };
                            FillRect(dc, &rr, brush);
                            let _ = DeleteObject(brush.into());
                        }
                    }
                    manager::label(
                        dc,
                        RECT {
                            left: r.left + px(4),
                            top: r.top + px(23),
                            right: r.right - px(4),
                            bottom: r.bottom - px(2),
                        },
                        &c.text,
                        px(12),
                        if c.active { p.accent } else { p.text },
                        true,
                    );
                }
                UiStyle::Slider => {
                    manager::label(
                        dc,
                        RECT {
                            left: r.left,
                            top: r.top,
                            right: r.left + px(SLIDER_LABEL_W - 10),
                            bottom: r.bottom,
                        },
                        &c.text,
                        px(13),
                        p.text,
                        false,
                    );
                    let x1 = r.left + px(SLIDER_LABEL_W);
                    let x2 = (r.right - px(SLIDER_VALUE_W)).max(x1 + px(8));
                    let mid = (r.top + r.bottom) / 2;
                    manager::rounded_fill(
                        dc,
                        RECT {
                            left: x1,
                            top: mid - px(2),
                            right: x2,
                            bottom: mid + px(2),
                        },
                        theme::mix(p.bg, p.text, 0.14),
                        px(4),
                    );
                    let kx = x1 + ((x2 - x1) as f32 * c.value.clamp(0.0, 1.0)) as i32;
                    manager::rounded_fill(
                        dc,
                        RECT {
                            left: x1,
                            top: mid - px(2),
                            right: kx.max(x1 + px(2)),
                            bottom: mid + px(2),
                        },
                        p.accent,
                        px(4),
                    );
                    let kr = px(6);
                    manager::rounded_fill(
                        dc,
                        RECT {
                            left: kx - kr,
                            top: mid - kr,
                            right: kx + kr,
                            bottom: mid + kr,
                        },
                        if hovered { p.accent } else { p.text },
                        kr * 2,
                    );
                    manager::label(
                        dc,
                        RECT {
                            left: x2 + px(2),
                            top: r.top,
                            right: r.right,
                            bottom: r.bottom,
                        },
                        &c.value_text,
                        px(12),
                        p.muted,
                        true,
                    );
                }
                UiStyle::Button => {
                    manager::rounded_fill(
                        dc,
                        r,
                        if c.active {
                            p.accent
                        } else if hovered {
                            theme::mix(p.bg, p.text, 0.08)
                        } else {
                            p.bg
                        },
                        px(8),
                    );
                    let fg = if c.active {
                        0xffffff
                    } else if matches!(c.action, WidgetAction::DeleteAsk) {
                        p.error
                    } else {
                        p.text
                    };
                    let mut tr = r;
                    if c.swatch.is_some() {
                        tr.left += px(26);
                    }
                    manager::label(dc, tr, &c.text, px(13), fg, true);
                    if let Some(sw) = c.swatch {
                        let size = px(16);
                        let sr = RECT {
                            left: r.left + px(10),
                            top: (r.top + r.bottom - size) / 2,
                            right: r.left + px(10) + size,
                            bottom: (r.top + r.bottom + size) / 2,
                        };
                        manager::rounded_fill(dc, sr, 0xffffff, size);
                        manager::rounded_fill(
                            dc,
                            RECT {
                                left: sr.left + px(2),
                                top: sr.top + px(2),
                                right: sr.right - px(2),
                                bottom: sr.bottom - px(2),
                            },
                            sw,
                            size,
                        );
                    }
                }
            }
        }
        if m.picker {
            manager::label(
                dc,
                RECT {
                    left: left + px(88),
                    top: px(90),
                    right,
                    bottom: px(118),
                },
                "选择要添加的组件",
                px(13),
                p.muted,
                false,
            );
        } else if let Some(c) = m.clocks.iter().find(|c| Some(c.id) == m.selected) {
            if let Some(idx) = m.clocks.iter().position(|x| x.id == c.id) {
                manager::label(
                    dc,
                    RECT {
                        left: left + px(84),
                        top: px(90),
                        right: left + px(width - 120),
                        bottom: px(118),
                    },
                    &widget_title(m, idx),
                    px(18),
                    p.text,
                    false,
                );
            }
            manager::label(
                dc,
                RECT {
                    left: left + px(width - 110),
                    top: px(90),
                    right,
                    bottom: px(118),
                },
                widget_status(c),
                px(12),
                p.muted,
                true,
            );
            let pr = RECT {
                left: left,
                top: px(if c.kind == WidgetKind::Wave { 122 } else { 128 }),
                right: left + px(width),
                bottom: px(if c.kind == WidgetKind::Wave { 292 } else { 236 }),
            };
            let bg = preview_backdrop(c);
            manager::rounded_fill(dc, pr, bg, px(14));
            draw_widget_preview(
                dc,
                RECT {
                    left: pr.left + px(10),
                    top: pr.top + px(8),
                    right: pr.right - px(10),
                    bottom: pr.bottom - px(8),
                },
                c,
                bg,
            );
        } else if m.clocks.is_empty() {
            manager::label(
                dc,
                RECT {
                    left,
                    top: px(236),
                    right,
                    bottom: px(268),
                },
                "还没有桌面组件",
                px(18),
                p.text,
                true,
            );
            manager::label(
                dc,
                RECT {
                    left,
                    top: px(274),
                    right,
                    bottom: px(302),
                },
                "点击右上角「添加组件」开始",
                px(13),
                p.muted,
                true,
            );
        } else {
            let hint = if m.clocks.len() > 8 {
                format!("共 {} 个组件 · 滚轮查看更多", m.clocks.len())
            } else {
                format!("共 {} 个组件", m.clocks.len())
            };
            manager::label(
                dc,
                RECT {
                    left,
                    top: px(572),
                    right,
                    bottom: px(600),
                },
                &hint,
                px(12),
                p.muted,
                true,
            );
        }
    })
}
unsafe fn page_width() -> i32 {
    let h = manager::window();
    let mut r = RECT::default();
    if GetClientRect(h, &mut r).is_err() {
        return 590;
    }
    let dpi = GetDpiForWindow(h).max(96) as i32;
    (r.right * 96 / dpi - manager::CONTENT_LEFT - 24).max(260)
}
pub(super) unsafe fn click(x: i32, y: i32) {
    let width = page_width();
    let mut want_color: Option<bool> = None;
    MANAGER.with_borrow_mut(|m| {
        let hit = widget_controls(m, width)
            .into_iter()
            .rev()
            .find(|c| x >= c.rect.left && x < c.rect.right && y >= c.rect.top && y < c.rect.bottom);
        let Some(hit) = hit else {
            return;
        };
        let action = hit.action;
        match action {
            WidgetAction::None => return,
            WidgetAction::Back => {
                m.selected = None;
                m.picker = false;
                m.tab = 0;
                m.confirm_delete = false;
                m.editing = false;
            }
            WidgetAction::OpenPicker => {
                m.picker = true;
                m.confirm_delete = false;
            }
            WidgetAction::PickClock | WidgetAction::PickWave => {
                let kind = if action == WidgetAction::PickClock {
                    WidgetKind::Clock
                } else {
                    WidgetKind::Wave
                };
                let mut id = m
                    .clocks
                    .iter()
                    .map(|c| c.id)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .unwrap_or(0);
                if id == 0 {
                    id = (1..)
                        .find(|v| !m.clocks.iter().any(|c| c.id == *v))
                        .unwrap();
                }
                let index = m.clocks.len();
                m.clocks.push(WidgetRegistry::create(kind, id, index));
                m.selected = Some(id);
                m.picker = false;
                m.tab = 0;
                m.confirm_delete = false;
            }
            WidgetAction::Card(idx) => {
                if let Some(c) = m.clocks.get(idx) {
                    m.selected = Some(c.id);
                    m.tab = 0;
                    m.confirm_delete = false;
                }
            }
            WidgetAction::CardToggle(idx) => {
                if let Some(c) = m.clocks.get_mut(idx) {
                    if matches!(c.lifecycle(), WidgetLifecycle::Visible) {
                        c.hidden = true;
                    } else {
                        c.hidden = false;
                        c.enabled = true;
                    }
                }
            }
            WidgetAction::Tab(i) => {
                m.tab = i.min(2);
                m.confirm_delete = false;
            }
            WidgetAction::WaveSlider(k) => {
                let frac = wave_slider_fraction(&hit.rect, x);
                let selected = m.selected;
                if let Some(c) = m.clocks.iter_mut().find(|c| Some(c.id) == selected) {
                    set_wave_slider(&mut c.theme, k, frac);
                }
                m.slider_drag = Some(k);
                let _ = SetCapture(manager::window());
            }
            WidgetAction::EditColorA => want_color = Some(false),
            WidgetAction::EditColorB => want_color = Some(true),
            WidgetAction::DeleteAsk => {
                m.confirm_delete = true;
            }
            WidgetAction::ToggleEditing => {
                m.editing = !m.editing;
                m.confirm_delete = false;
            }
            WidgetAction::DeleteCancel => {
                m.confirm_delete = false;
            }
            WidgetAction::DeleteConfirm => {
                if let Some(id) = m.selected {
                    m.clocks.retain(|c| c.id != id);
                }
                m.selected = None;
                m.confirm_delete = false;
                m.tab = 0;
                m.scroll = m.scroll.min(m.clocks.len().saturating_sub(8));
            }
            other => {
                let selected = m.selected;
                let Some(c) = m.clocks.iter_mut().find(|c| Some(c.id) == selected) else {
                    return;
                };
                match other {
                    WidgetAction::LockToggle => c.layout.locked = !c.layout.locked,
                    WidgetAction::EnableToggle => c.enabled = !c.enabled,
                    WidgetAction::LayoutPreset(i) => {
                        c.theme.layout = match i {
                            0 => ClockLayout::Minimal,
                            1 => ClockLayout::Classic,
                            2 => ClockLayout::Horizontal,
                            _ => ClockLayout::Card,
                        };
                        if i == 3 && c.theme.opacity == 0 {
                            c.theme.opacity = 55;
                        }
                    }
                    WidgetAction::FontCycle => {
                        let idx = FONT_CHOICES
                            .iter()
                            .position(|f| f.eq_ignore_ascii_case(&c.theme.font))
                            .map(|i| (i + 1) % FONT_CHOICES.len())
                            .unwrap_or(0);
                        c.theme.font = FONT_CHOICES[idx].into();
                    }
                    WidgetAction::SizeMinus => c.theme.size = (c.theme.size - 4).max(16),
                    WidgetAction::SizePlus => c.theme.size = (c.theme.size + 4).min(160),
                    WidgetAction::AlignCycle => {
                        c.theme.align = match c.theme.align {
                            TextAlign::Center => TextAlign::Left,
                            TextAlign::Left => TextAlign::Right,
                            TextAlign::Right => TextAlign::Center,
                        };
                    }
                    WidgetAction::TextColorCycle => {
                        c.theme.text = next_swatch(c.theme.text, &TEXT_SWATCHES)
                    }
                    WidgetAction::AccentColorCycle => {
                        c.theme.accent = next_swatch(c.theme.accent, &ACCENT_SWATCHES)
                    }
                    WidgetAction::BgColorCycle => {
                        c.theme.bg = next_swatch(c.theme.bg, &BG_SWATCHES);
                        if c.theme.opacity == 0 {
                            c.theme.opacity = 35;
                        }
                    }
                    WidgetAction::OpacityMinus => c.theme.opacity = (c.theme.opacity - 5).max(0),
                    WidgetAction::OpacityPlus => c.theme.opacity = (c.theme.opacity + 5).min(100),
                    WidgetAction::RadiusMinus => c.theme.radius = (c.theme.radius - 2).max(0),
                    WidgetAction::RadiusPlus => c.theme.radius = (c.theme.radius + 2).min(80),
                    WidgetAction::PaddingMinus => c.theme.padding = (c.theme.padding - 2).max(0),
                    WidgetAction::PaddingPlus => c.theme.padding = (c.theme.padding + 2).min(48),
                    WidgetAction::SecondsToggle => c.seconds = !c.seconds,
                    WidgetAction::DateToggle => c.date = !c.date,
                    WidgetAction::WeekdayToggle => c.weekday = !c.weekday,
                    WidgetAction::TwelveToggle => c.twelve = !c.twelve,
                    WidgetAction::WaveStylePreset(i) => {
                        if let Some(st) = WAVE_STYLES.get(i) {
                            c.theme.wave = *st;
                        }
                    }
                    WidgetAction::PalettePreset(i) => {
                        c.theme.palette =
                            WAVE_PALETTES.get(i).copied().unwrap_or(WavePalette::Custom);
                        if c.theme.palette != WavePalette::Custom {
                            let (a, b) = wave_palette_colors(c.theme.palette);
                            c.theme.color_a = a;
                            c.theme.color_b = b;
                        }
                    }
                    WidgetAction::GradientToggle => c.theme.gradient = !c.theme.gradient,
                    WidgetAction::GlowToggle => c.theme.glow = !c.theme.glow,
                    WidgetAction::ResetWave => {
                        c.theme = WidgetTheme::default();
                    }
                    WidgetAction::BandPreset(i) => {
                        c.theme.band = match i {
                            1 => WaveBand::Low,
                            2 => WaveBand::Mid,
                            3 => WaveBand::High,
                            _ => WaveBand::Full,
                        };
                    }
                    WidgetAction::SilencePreset(i) => {
                        c.theme.silence = match i {
                            1 => SilenceMode::Hidden,
                            2 => SilenceMode::Breath,
                            _ => SilenceMode::Baseline,
                        };
                    }
                    WidgetAction::ColorACycle => {
                        c.theme.color_a = next_swatch(c.theme.color_a, &WAVE_SWATCHES);
                        c.theme.palette = WavePalette::Custom;
                    }
                    WidgetAction::ColorBCycle => {
                        c.theme.color_b = next_swatch(c.theme.color_b, &WAVE_SWATCHES);
                        c.theme.palette = WavePalette::Custom;
                    }
                    WidgetAction::BarWidthMinus => {
                        c.theme.bar_width = (c.theme.bar_width - 1).max(2)
                    }
                    WidgetAction::BarWidthPlus => {
                        c.theme.bar_width = (c.theme.bar_width + 1).min(24)
                    }
                    WidgetAction::BarGapMinus => c.theme.bar_gap = (c.theme.bar_gap - 1).max(0),
                    WidgetAction::BarGapPlus => c.theme.bar_gap = (c.theme.bar_gap + 1).min(24),
                    WidgetAction::BarRadiusMinus => {
                        c.theme.bar_radius = (c.theme.bar_radius - 1).max(0)
                    }
                    WidgetAction::BarRadiusPlus => {
                        c.theme.bar_radius = (c.theme.bar_radius + 1).min(12)
                    }
                    WidgetAction::WidthMinus => c.layout.width = (c.layout.width - 16).max(140),
                    WidgetAction::WidthPlus => c.layout.width = (c.layout.width + 16).min(1200),
                    WidgetAction::HeightMinus => c.layout.height = (c.layout.height - 12).max(65),
                    WidgetAction::HeightPlus => c.layout.height = (c.layout.height + 12).min(800),
                    WidgetAction::CenterH => {
                        let area = monitor_info(monitor_for(&c.layout.monitor)).1;
                        c.layout.anchor = "top-left".into();
                        c.layout.x = ((area.right - area.left) - c.layout.width) / 2;
                    }
                    WidgetAction::CenterV => {
                        let area = monitor_info(monitor_for(&c.layout.monitor)).1;
                        c.layout.anchor = "top-left".into();
                        c.layout.y = ((area.bottom - area.top) - c.layout.height) / 2;
                    }
                    _ => {}
                }
            }
        }
        m.hover = None;
        m.changed();
    });
    if let Some(is_b) = want_color {
        let picked = MANAGER.with_borrow(|m| {
            m.clocks.iter().find(|c| Some(c.id) == m.selected).map(|c| {
                (
                    (if is_b {
                        c.theme.color_b
                    } else {
                        c.theme.color_a
                    }),
                    c.theme.wave_opacity,
                )
            })
        });
        if let Some((color, alpha)) = picked {
            if let Some((color, alpha)) = super::color_picker::pick_color(
                manager::window(),
                color,
                alpha.clamp(0, 100) as u32,
            ) {
                MANAGER.with_borrow_mut(|m| {
                    if let Some(c) = m.clocks.iter_mut().find(|c| Some(c.id) == m.selected) {
                        if is_b {
                            c.theme.color_b = color;
                        } else {
                            c.theme.color_a = color;
                        }
                        c.theme.palette = WavePalette::Custom;
                        c.theme.wave_opacity = (alpha as f32 * 100.0 / 255.0).round() as i32;
                        m.changed();
                    }
                });
            }
        }
    }
}
pub(super) unsafe fn hover(x: i32, y: i32) {
    MANAGER.with_borrow_mut(|m| {
        if m.hover != Some((x, y)) {
            m.hover = Some((x, y));
            let _ = InvalidateRect(Some(manager::window()), None, false);
        }
    });
}
pub(super) unsafe fn parameter(x: i32, finish: bool) {
    let width = page_width();
    MANAGER.with_borrow_mut(|m| {
        let Some(k) = m.slider_drag else {
            return;
        };
        if finish {
            m.slider_drag = None;
            return;
        }
        let rect = widget_controls(m, width)
            .into_iter()
            .find(|c| matches!(c.action, WidgetAction::WaveSlider(kk) if kk == k))
            .map(|c| c.rect);
        if let Some(rect) = rect {
            let frac = wave_slider_fraction(&rect, x);
            let selected = m.selected;
            if let Some(c) = m.clocks.iter_mut().find(|c| Some(c.id) == selected) {
                set_wave_slider(&mut c.theme, k, frac);
            }
            m.hover = None;
            m.changed();
        }
    });
}
pub(super) unsafe fn scroll(up: bool) {
    MANAGER.with_borrow_mut(|m| {
        if m.selected.is_some() || m.picker {
            return;
        }
        let max = m.clocks.len().saturating_sub(8);
        m.scroll = m.scroll.min(max);
        m.scroll = if up {
            m.scroll.saturating_sub(2)
        } else {
            (m.scroll + 2).min(max)
        }
    });
    let _ = InvalidateRect(Some(manager::window()), None, true);
}
unsafe fn manage(state: &AppState) {
    let _ = manager::open(
        state.items.clone(),
        &state.preferences,
        startup_enabled().ok(),
    );
    manager::widgets_page();
}
unsafe fn popup(owner: HWND) -> usize {
    let Ok(menu) = CreatePopupMenu() else {
        return 0;
    };
    for (i, label) in [
        "组件设置",
        "编辑布局",
        "锁定或解锁位置",
        "隐藏组件",
        "移除组件",
    ]
    .iter()
    .enumerate()
    {
        let _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(wide(label).as_ptr()));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(owner);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        Some(0),
        owner,
        None,
    )
    .0 as usize;
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    cmd
}
pub(super) unsafe fn event(
    host: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    state: &mut AppState,
) -> bool {
    if msg == WM_COMMAND && w.0 == MANAGE {
        MANAGER.with_borrow_mut(|m| m.selected = None);
        manage(state);
        return true;
    }
    if msg == WM_TIMER && w.0 == SAVE {
        let _ = KillTimer(Some(host), SAVE);
        if config::save(state).is_err() {
            manager::set_save_error()
        }
        return true;
    }
    if msg == WM_TIMER && w.0 == TICK {
        MANAGER.with_borrow_mut(|m| {
            let now = GetLocalTime();
            let minute = (now.wHour, now.wMinute);
            let minute_changed = m.minute != Some(minute);
            m.minute = Some(minute);
            let second_changed = m.second != Some(now.wSecond);
            m.second = Some(now.wSecond);
            let seconds_active = m.clocks.iter().any(|c| {
                matches!(c.kind, WidgetKind::Clock)
                    && c.seconds
                    && (m.windows.contains_key(&c.id) || m.page)
            });
            let changed = minute_changed || (second_changed && seconds_active);
            if changed {
                for c in &m.clocks {
                    if let Some(win) = m.windows.get(&c.id) {
                        let _ = c.draw(
                            &win.renderer,
                            m.editing,
                            c.layout.width as f32,
                            c.layout.height as f32,
                        );
                    }
                }
                let _ = InvalidateRect(Some(manager::window()), None, true);
            }
            m.schedule()
        });
        return true;
    }
    if msg == WM_TIMER && w.0 == WAVE_TICK {
        MANAGER.with_borrow_mut(|m| {
            let levels = audio::snapshot();
            m.wave_levels = levels;
            for c in &m.clocks {
                if !matches!(c.kind, WidgetKind::Wave) {
                    continue;
                }
                if let Some(win) = m.windows.get(&c.id) {
                    let _ = c.draw(
                        &win.renderer,
                        m.editing,
                        c.layout.width as f32,
                        c.layout.height as f32,
                    );
                }
            }
            if m.page {
                let _ = InvalidateRect(Some(manager::window()), None, true);
            }
            SetTimer(
                Some(m.host),
                WAVE_TICK,
                if audio::is_silent() { 50 } else { 16 },
                None,
            );
        });
        return true;
    }
    if matches!(
        msg,
        WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_POWERBROADCAST | WM_SETTINGCHANGE
    ) {
        MANAGER.with_borrow_mut(|m| m.sync());
        return false;
    }
    if msg == WM_COMMAND && w.0 == EDIT {
        MANAGER.with_borrow_mut(|m| {
            m.editing = !m.editing;
            m.changed()
        });
        return true;
    }
    if msg != EVENT {
        return false;
    }
    let h = HWND(l.0 as _);
    let event = match w.0 as u32 {
        WM_DPICHANGED => WidgetEvent::DpiChanged,
        WM_RBUTTONUP => WidgetEvent::ContextMenu,
        other => WidgetEvent::Pointer(other),
    };
    let action = match event {
        WidgetEvent::DpiChanged => WM_DPICHANGED,
        WidgetEvent::ContextMenu => WM_RBUTTONUP,
        WidgetEvent::Pointer(msg) => msg,
    };
    let cmd = if matches!(event, WidgetEvent::ContextMenu) {
        popup(state.menu_owner)
    } else {
        0
    };
    let mut open = false;
    MANAGER.with_borrow_mut(|m| {
        let Some(index) = m
            .clocks
            .iter()
            .position(|c| m.windows.get(&c.id).is_some_and(|v| v.hwnd == h))
        else {
            return;
        };
        let c = &mut m.clocks[index];
        let mut pos = POINT::default();
        let _ = GetCursorPos(&mut pos);
        let mut rect = RECT::default();
        let _ = GetWindowRect(h, &mut rect);
        let scale = GetDpiForWindow(h).max(96) as f32 / 96.;
        let mut commit = false;
        if action == WM_LBUTTONDOWN && m.editing {
            let hit = clock_hit(
                (pos.x - rect.left) as f32 / scale,
                (pos.y - rect.top) as f32 / scale,
                c.layout.width as f32,
                c.layout.height as f32,
            );
            match hit {
                ClockHit::Move | ClockHit::Resize if !c.layout.locked => {
                    m.drag = Some((c.id, pos, rect, hit == ClockHit::Resize));
                    SetCapture(h);
                }
                ClockHit::Settings => {
                    m.selected = Some(c.id);
                    open = true;
                }
                ClockHit::Lock => {
                    c.layout.locked = !c.layout.locked;
                    m.changed();
                }
                ClockHit::Close => {
                    c.hidden = true;
                    m.changed();
                }
                _ => {}
            }
            return;
        }
        if action == WM_DPICHANGED && m.drag.is_some() {
            return;
        }
        if action == WM_MOUSEMOVE || action == WM_LBUTTONUP {
            let Some((id, start, old, resize)) = m.drag else {
                return;
            };
            if id != c.id {
                return;
            }
            let (dx, dy) = (pos.x - start.x, pos.y - start.y);
            let (mut x, mut y) = (old.left, old.top);
            let (mut width, mut height) = (old.right - x, old.bottom - y);
            if resize {
                width = (width + dx).clamp(140, (1200. * scale) as i32);
                height = (height + dy).clamp(65, (800. * scale) as i32)
            } else {
                x += dx;
                y += dy
            }
            let area = monitor_info(MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST)).1;
            let snap = (12. * scale) as i32;
            if (x - area.left).abs() < snap {
                x = area.left
            }
            if (y - area.top).abs() < snap {
                y = area.top
            }
            if (x + width - area.right).abs() < snap {
                x = area.right - width
            }
            if (y + height - area.bottom).abs() < snap {
                y = area.bottom - height
            }
            let _ = SetWindowPos(h, None, x, y, width, height, SWP_NOACTIVATE | SWP_NOZORDER);
            if action == WM_MOUSEMOVE {
                if resize && let Some(win) = m.windows.get_mut(&c.id) {
                    let size = (
                        (width as f32 / scale).round() as i32,
                        (height as f32 / scale).round() as i32,
                    );
                    if win.size != size
                        && win
                            .renderer
                            .resize(size.0, size.1, GetDpiForWindow(h).max(96))
                            .is_ok()
                    {
                        win.size = size;
                        let _ = c.draw(&win.renderer, true, size.0 as f32, size.1 as f32);
                    }
                }
                return;
            }
            m.drag = None;
            commit = true;
            let _ = ReleaseCapture();
            let area = monitor_info(MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST)).1;
            let scale = GetDpiForWindow(h).max(96) as f32 / 96.;
            let dip = |n: i32| (n as f32 / scale).round() as i32;
            c.layout.monitor = monitor_info(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)).0;
            c.layout.anchor = "top-left".into();
            c.layout.x = dip(x - area.left);
            c.layout.y = dip(y - area.top);
            c.layout.width = dip(width);
            c.layout.height = dip(height);
            c.validate()
        }
        match cmd {
            1 => {
                m.selected = Some(c.id);
                open = true
            }
            2 => m.editing = !m.editing,
            3 => c.layout.locked = !c.layout.locked,
            4 => c.hidden = true,
            5 => {
                m.clocks.remove(index);
                m.selected = None;
                m.scroll = m.scroll.min(m.clocks.len().saturating_sub(8));
            }
            _ => {}
        }
        if cmd != 0 || commit || action == WM_DPICHANGED {
            m.changed()
        }
    });
    if open {
        manage(state)
    }
    true
}
pub(super) unsafe fn restore() {
    MANAGER.with_borrow_mut(|m| m.sync())
}
