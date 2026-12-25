use super::*;
use std::cell::RefCell;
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

/// Legacy appearance fields kept only so existing engine.json files still load.
/// The clock ignores them and always renders two lines in the theme text colour.
#[derive(Clone, Default, Serialize, Deserialize)]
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
    }
    fn new_wave(id: u64, index: usize) -> Self {
        let mut wave = Self::new(id, index);
        wave.kind = WidgetKind::Wave;
        wave.layout.width = 360;
        wave.layout.height = 140;
        wave
    }
    fn strings(&self) -> (String, String) {
        let now = unsafe { GetLocalTime() };
        let time = format!("{:02}:{:02}", now.wHour, now.wMinute);
        let date = format!(
            "{:04}-{:02}-{:02} 星期{}",
            now.wYear,
            now.wMonth,
            now.wDay,
            ["日", "一", "二", "三", "四", "五", "六"][now.wDayOfWeek as usize]
        );
        (time, date)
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
        let rect = |left, top, right, bottom| D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        let p = theme::colors();
        let brush = dc.CreateSolidColorBrush(&theme::brush_color(p.text, 1.0), None)?;
        let accent = dc.CreateSolidColorBrush(&theme::brush_color(p.accent, 1.0), None)?;
        let inset = 6_f32.min(w * 0.04).min(h * 0.04);
        let (time, date) = self.strings();
        let em = |s: &str| -> f32 {
            s.chars()
                .map(|c| if c as u32 >= 0x2e80 { 1.08 } else { 0.62 })
                .sum()
        };
        let width_room = (w - 2. * inset).max(1.);
        let mut time_size = 54_f32.min(width_room / em(&time).max(1.));
        let mut date_size = 24_f32.min(width_room / em(&date).max(1.));
        let gap = (h * 0.012).clamp(2., 6.);
        let available = (h - 2. * inset).max(1.);
        let total = time_size + gap + date_size;
        if total > available {
            let k = available / total;
            time_size = (time_size * k).max(6.);
            date_size = (date_size * k).max(6.);
        }
        let gap = gap.min((available - time_size - date_size).max(0.));
        let block = time_size + gap + date_size;
        let block_top = ((h - block) * 0.5).max(inset);
        let time_area = rect(inset, block_top, w - inset, block_top + time_size);
        let date_area = rect(
            inset,
            block_top + time_size + gap,
            w - inset,
            block_top + block,
        );
        let lines: [(Vec<u16>, f32); 2] = [
            (time.encode_utf16().collect(), time_size),
            (date.encode_utf16().collect(), date_size),
        ];
        let factory = &r.write_factory;
        let mut formats = Vec::new();
        for (i, (_, size)) in lines.iter().enumerate() {
            let font = factory.CreateTextFormat(
                windows::core::w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT(if i == 0 { 600 } else { 500 }),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                *size,
                windows::core::w!("zh-CN"),
            )?;
            font.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            font.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            formats.push(font);
        }
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        let areas = [time_area, date_area];
        for (i, ((text, _), font)) in lines.iter().zip(&formats).enumerate() {
            dc.DrawText(
                text,
                font,
                &areas[i],
                if i == 0 { &accent } else { &brush },
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        if editing {
            let chrome = clock_chrome(w, h);
            dc.DrawRectangle(&rect(0.5, 0.5, w - 0.5, h - 0.5), &accent, 1., None);
            // top-left drag grip: a two-by-two dot matrix
            let mut dot = D2D1_ELLIPSE {
                radiusX: 1.6,
                radiusY: 1.6,
                ..Default::default()
            };
            for (dx, dy) in [(0., 0.), (8., 0.), (0., 8.), (8., 8.)] {
                dot.point.X = chrome.grip.left + 4. + dx;
                dot.point.Y = chrome.grip.top + 4. + dy;
                dc.FillEllipse(&dot, &accent);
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
                (
                    if self.layout.locked {
                        "\u{e72e}"
                    } else {
                        "\u{e785}"
                    },
                    chrome.lock,
                ),
                ("\u{e8bb}", chrome.close),
            ] {
                let text: Vec<u16> = glyph.encode_utf16().collect();
                dc.DrawText(
                    &text,
                    &glyph_format,
                    &area,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
            // bottom-right resize grip: a short diagonal staircase
            for i in 0..3 {
                let offset = 5. + i as f32 * 5.;
                dc.FillRectangle(
                    &rect(
                        chrome.resize.right - 3. - offset,
                        chrome.resize.bottom - 3. - offset,
                        chrome.resize.right - offset,
                        chrome.resize.bottom - offset,
                    ),
                    &accent,
                );
            }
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
        use windows::Win32::Graphics::DirectWrite::*;
        let dc = &r.context;
        let rect = |left, top, right, bottom| D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        let p = theme::colors();
        let accent = dc.CreateSolidColorBrush(&theme::brush_color(p.accent, 1.0), None)?;
        let ink = dc.CreateSolidColorBrush(&theme::brush_color(p.text, 1.0), None)?;
        let levels = audio::snapshot();
        let inset = 6_f32.min(w * 0.04).min(h * 0.04);
        let top = if editing { 34. } else { inset };
        let bottom = h - inset;
        let mid = (top + bottom) * 0.5;
        let left = inset + 4.;
        let right = w - inset - 4.;
        let step = ((right - left) / levels.len().max(1) as f32).max(1.);
        let bar_w = (step * 0.55).max(1.);
        dc.BeginDraw();
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        for (i, level) in levels.iter().enumerate() {
            let amount = (level.clamp(0.0, 1.0) * 1.8).sqrt().min(1.0);
            let half = ((bottom - top) * 0.5 * amount).max(0.8);
            let cx = left + step * (i as f32 + 0.5);
            let bar = D2D1_ROUNDED_RECT {
                rect: rect(cx - bar_w * 0.5, mid - half, cx + bar_w * 0.5, mid + half),
                radiusX: bar_w * 0.5,
                radiusY: bar_w * 0.5,
            };
            dc.FillRoundedRectangle(&bar, &accent);
        }
        if editing {
            let chrome = clock_chrome(w, h);
            dc.DrawRectangle(&rect(0.5, 0.5, w - 0.5, h - 0.5), &accent, 1., None);
            let mut dot = D2D1_ELLIPSE {
                radiusX: 1.6,
                radiusY: 1.6,
                ..Default::default()
            };
            for (dx, dy) in [(0., 0.), (8., 0.), (0., 8.), (8., 8.)] {
                dot.point.X = chrome.grip.left + 4. + dx;
                dot.point.Y = chrome.grip.top + 4. + dy;
                dc.FillEllipse(&dot, &accent);
            }
            let glyph_format = r.write_factory.CreateTextFormat(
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
                (
                    if self.layout.locked {
                        "\u{e72e}"
                    } else {
                        "\u{e785}"
                    },
                    chrome.lock,
                ),
                ("\u{e8bb}", chrome.close),
            ] {
                let text: Vec<u16> = glyph.encode_utf16().collect();
                dc.DrawText(
                    &text,
                    &glyph_format,
                    &area,
                    &ink,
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
                    &accent,
                );
            }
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
            matches!(c.kind, WidgetKind::Clock)
                && (self.windows.contains_key(&c.id) || self.page && self.selected == Some(c.id))
        };
        if self.clocks.iter().any(active) {
            SetTimer(
                Some(self.host),
                TICK,
                WidgetScheduler::delay(GetLocalTime()),
                None,
            );
        }
        let wave = self
            .clocks
            .iter()
            .any(|c| matches!(c.kind, WidgetKind::Wave) && self.windows.contains_key(&c.id));
        if wave {
            SetTimer(Some(self.host), WAVE_TICK, 33, None);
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
        m.schedule()
    })
}
pub(super) unsafe fn paint(dc: HDC, dpi: u32, left: i32, right: i32) {
    let px = |n| manager::scale(n, dpi);
    let p = theme::colors();
    let button = |x: i32, y: i32, w: i32, title: &str| {
        let r = RECT {
            left: left + px(x),
            top: px(y),
            right: (left + px(x + w)).min(right),
            bottom: px(y + 32),
        };
        manager::rounded_fill(dc, r, p.bg, px(8));
        manager::label(dc, r, title, px(14), p.text, true)
    };
    MANAGER.with_borrow(|m| {
        if let Some(c) = m.clocks.iter().find(|c| Some(c.id) == m.selected) {
            button(0, 88, 92, "返回列表");
            button(
                0,
                136,
                160,
                if c.layout.locked {
                    "解除锁定"
                } else {
                    "锁定位置"
                },
            );
            button(168, 136, 128, "隐藏组件");
            button(304, 136, 110, "删除组件");
            let note = match c.kind {
                WidgetKind::Clock => "时间日期 · 两行显示：HH:mm / yyyy-MM-dd 星期X（24 小时制）",
                WidgetKind::Wave => "声浪 · 系统输出音频实时波形",
            };
            manager::label(
                dc,
                RECT {
                    left,
                    top: px(196),
                    right,
                    bottom: px(226),
                },
                note,
                px(theme::SMALL),
                p.muted,
                false,
            );
        } else {
            button(0, 88, 200, "添加时间日期");
            button(210, 88, 150, "添加声浪");
            button(
                370,
                88,
                138,
                if m.editing {
                    "退出布局编辑"
                } else {
                    "编辑布局"
                },
            );
            for (i, c) in m.clocks.iter().skip(m.scroll).take(8).enumerate() {
                let y = 136 + i as i32 * 50;
                let kind = match c.kind {
                    WidgetKind::Clock => "时间日期",
                    WidgetKind::Wave => "声浪",
                };
                let ordinal = 1 + m.clocks[..m.scroll + i]
                    .iter()
                    .filter(|other| other.kind == c.kind)
                    .count();
                button(0, y, 150, &format!("{kind} {ordinal}"));
                button(
                    156,
                    y,
                    85,
                    match c.lifecycle() {
                        WidgetLifecycle::Disabled => "启用",
                        WidgetLifecycle::Hidden => "显示",
                        WidgetLifecycle::Visible => "停用",
                    },
                );
                button(248, y, 80, "设置");
                button(334, y, 80, "删除");
            }
        }
    })
}
pub(super) unsafe fn click(x: i32, y: i32) {
    let mut delete_id = None;
    MANAGER.with_borrow_mut(|m| {
        if let Some(c) = m.clocks.iter_mut().find(|c| Some(c.id) == m.selected) {
            if (88..120).contains(&y) && x < 92 {
                m.selected = None
            } else if (136..168).contains(&y) {
                match x {
                    0..=159 => c.layout.locked = !c.layout.locked,
                    168..=295 => c.hidden = true,
                    304..=413 => delete_id = Some(c.id),
                    _ => {}
                }
            }
        } else if (88..120).contains(&y) {
            if x < 200 || (210..360).contains(&x) {
                let id = m
                    .clocks
                    .iter()
                    .map(|c| c.id)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .unwrap_or_else(|| {
                        (1..)
                            .find(|v| !m.clocks.iter().any(|c| c.id == *v))
                            .unwrap()
                    });
                let kind = if x < 200 {
                    WidgetKind::Clock
                } else {
                    WidgetKind::Wave
                };
                m.clocks
                    .push(WidgetRegistry::create(kind, id, m.clocks.len()));
                m.selected = Some(id)
            } else if x >= 370 && x < 520 {
                m.editing = !m.editing
            }
        } else if y >= 136 && (y - 136) % 50 < 32 {
            let index = m.scroll + ((y - 136) / 50) as usize;
            if let Some(c) = m.clocks.get_mut(index) {
                match x {
                    156..=241 => {
                        if c.hidden {
                            c.hidden = false;
                            c.enabled = true
                        } else {
                            c.enabled = !c.enabled
                        }
                    }
                    248..=328 => m.selected = Some(c.id),
                    334..=414 => {
                        m.clocks.remove(index);
                        m.scroll = m.scroll.min(m.clocks.len().saturating_sub(8));
                    }
                    _ => {}
                }
            }
        }
        if let Some(id) = delete_id {
            m.clocks.retain(|c| c.id != id);
            m.selected = None;
            m.scroll = m.scroll.min(m.clocks.len().saturating_sub(8));
        }
        m.changed()
    });
}
pub(super) unsafe fn parameter(_x: i32, _finish: bool) {}
pub(super) unsafe fn scroll(up: bool) {
    MANAGER.with_borrow_mut(|m| {
        let max = m.clocks.len().saturating_sub(8);
        m.scroll = m.scroll.min(max);
        m.scroll = if up {
            m.scroll.saturating_sub(1)
        } else {
            (m.scroll + 1).min(max)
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
            let changed = m.minute != Some(minute);
            m.minute = Some(minute);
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
            if m.wave_levels == levels {
                return;
            }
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
