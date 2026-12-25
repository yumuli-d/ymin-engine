//! Pure(ish) Dock placement math shared by startup, drag snapping, presets and
//! workspace changes. Positions are resolved for the visible base rectangle,
//! not for the larger transparent render window.
use super::*;
use windows::Win32::Graphics::Gdi::*;

pub(super) const SAFE_MARGIN: f32 = 4.0;
pub(super) const SNAP_IN: f32 = 16.0;
pub(super) const SNAP_OUT: f32 = 24.0;

pub(super) struct MonitorDetails {
    pub name: String,
    pub work: RECT,
    pub bounds: RECT,
    pub dpi: u32,
}

pub(super) unsafe fn monitor_details(monitor: HMONITOR) -> MonitorDetails {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let _ = GetMonitorInfoW(monitor, &mut info.monitorInfo);
    let name = String::from_utf16_lossy(&info.szDevice)
        .trim_end_matches('\0')
        .to_string();
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(
        monitor,
        windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
        &mut dx,
        &mut dy,
    );
    let dpi = if dx >= 48 {
        dx
    } else {
        windows::Win32::UI::HiDpi::GetDpiForSystem().max(96)
    };
    MonitorDetails {
        name,
        work: info.monitorInfo.rcWork,
        bounds: info.monitorInfo.rcMonitor,
        dpi,
    }
}

pub(super) unsafe fn find_monitor(name: &str) -> Option<HMONITOR> {
    // A closure over the string is simpler than the generic callback API.
    unsafe extern "system" fn visit2(
        h: HMONITOR,
        _: HDC,
        _: *mut RECT,
        ctx: LPARAM,
    ) -> windows::core::BOOL {
        let (target, slot) = &mut *(ctx.0 as *mut (&str, Option<HMONITOR>));
        let details = monitor_details(h);
        if details.name.eq_ignore_ascii_case(target) {
            *slot = Some(h);
            return false.into();
        }
        true.into()
    }
    let mut ctx: (&str, Option<HMONITOR>) = (name, None);
    let _ = EnumDisplayMonitors(
        None,
        None,
        Some(visit2),
        LPARAM(&mut ctx as *mut _ as isize),
    );
    let found = ctx.1.unwrap_or_default();
    if found.is_invalid() {
        None
    } else {
        Some(found)
    }
}

pub(super) unsafe fn monitor_for(hwnd: HWND, placement: &DockPlacement) -> HMONITOR {
    if !placement.monitor.is_empty()
        && let Some(monitor) = find_monitor(&placement.monitor)
    {
        return monitor;
    }
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    if monitor.is_invalid() {
        MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
    } else {
        monitor
    }
}

pub(super) unsafe fn primary_monitor() -> HMONITOR {
    MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
}

pub(super) unsafe fn monitor_names() -> Vec<String> {
    unsafe extern "system" fn visit(
        h: HMONITOR,
        _: HDC,
        _: *mut RECT,
        ctx: LPARAM,
    ) -> windows::core::BOOL {
        let list = &mut *(ctx.0 as *mut Vec<String>);
        let name = monitor_details(h).name;
        if !name.is_empty() && !list.contains(&name) {
            list.push(name);
        }
        true.into()
    }
    let mut list: Vec<String> = Vec::new();
    let _ = EnumDisplayMonitors(
        None,
        None,
        Some(visit),
        LPARAM(&mut list as *mut _ as isize),
    );
    list
}

/// Priority: compress gap, then padding, then icon size. Never returns metrics
/// that make the layout wider than the available work area.
fn adapt_metrics(count: usize, style: &theme::Style, width: i32) -> DockMetrics {
    let mut m = DockMetrics {
        icon: style.icon as f32,
        gap: style.gap as f32,
        padding: style.padding as f32,
    };
    if count == 0 {
        return m;
    }
    let fits =
        |m: &DockMetrics| count as f32 * (m.icon + m.gap) + 4.0 * m.padding <= width as f32 + 0.01;
    while !fits(&m) && m.gap > 2.0 {
        m.gap = (m.gap - 1.0).max(2.0);
    }
    while !fits(&m) && m.padding > 4.0 {
        m.padding = (m.padding - 1.0).max(4.0);
    }
    while !fits(&m) && m.icon > 14.0 {
        m.icon = (m.icon - 1.0).max(14.0);
    }
    m
}

/// Determine the runtime window width (DIP) and compressed render metrics.
/// Usually the existing 1080 DIP window remains; it only grows (up to the work
/// area) when even the smallest soft icon size cannot fit.
pub(super) fn compute_layout(
    count: usize,
    style: &theme::Style,
    work_width_px: i32,
    dpi: u32,
) -> (i32, DockMetrics) {
    let scale = dpi.max(48) as f32 / 96.0;
    let available =
        ((work_width_px as f32 / scale).floor() as i32 - (2.0 * SAFE_MARGIN) as i32).max(240);
    let mut width = WINDOW_WIDTH.min(available);
    let mut metrics = adapt_metrics(count, style, width);
    let fits = |m: &DockMetrics| {
        count == 0 || count as f32 * (m.icon + m.gap) + 4.0 * m.padding <= width as f32 + 0.01
    };
    if count > 0 && !fits(&metrics) && available > width {
        width = available;
        metrics = adapt_metrics(count, style, width);
    }
    (width, metrics)
}

pub(super) fn snap_to(
    placement: &DockPlacement,
    details: &MonitorDetails,
    base: D2D_RECT_F,
) -> (i32, i32) {
    let scale = details.dpi as f32 / 96.0;
    let bw_px = (base.right - base.left) * scale;
    let bh_px = (base.bottom - base.top) * scale;
    let work = details.work;
    let edge = placement.edge_margin.max(SAFE_MARGIN as i32) as f32 * scale;
    let safe = SAFE_MARGIN * scale;
    let ox = placement.offset_x as f32 * scale;
    let oy = placement.offset_y as f32 * scale;
    let mut bx = match placement.horizontal {
        HorizontalAnchor::Left => work.left as f32 + edge + ox,
        HorizontalAnchor::Center => (work.left + work.right) as f32 * 0.5 - bw_px * 0.5 + ox,
        HorizontalAnchor::Right => work.right as f32 - bw_px - edge + ox,
        HorizontalAnchor::Free => placement.free_x * scale,
    };
    let mut by = match placement.vertical {
        VerticalAnchor::Top => work.top as f32 + edge + oy,
        VerticalAnchor::Center => (work.top + work.bottom) as f32 * 0.5 - bh_px * 0.5 + oy,
        VerticalAnchor::Bottom => work.bottom as f32 - bh_px - edge + oy,
        VerticalAnchor::Free => placement.free_y * scale,
    };
    let min_x = work.left as f32 + safe;
    let max_x = work.right as f32 - bw_px - safe;
    let min_y = work.top as f32 + safe;
    let max_y = work.bottom as f32 - bh_px - safe;
    if max_x >= min_x {
        bx = bx.clamp(min_x, max_x);
    } else {
        bx = min_x;
    }
    if max_y >= min_y {
        by = by.clamp(min_y, max_y);
    } else {
        by = min_y;
    }
    let wx = (bx - base.left * scale).round() as i32;
    let wy = (by - base.top * scale).round() as i32;
    (wx, wy)
}

pub(super) fn snap_axis_index(
    desired_px: f32,
    candidates: [f32; 3],
    latched: bool,
    scale: f32,
) -> Option<usize> {
    let threshold = if latched { SNAP_OUT } else { SNAP_IN } * scale;
    let mut best: Option<(usize, f32)> = None;
    for (i, candidate) in candidates.iter().enumerate() {
        let dist = (desired_px - *candidate).abs();
        if dist <= threshold && best.is_none_or(|(_, d)| dist < d) {
            best = Some((i, dist));
        }
    }
    best.map(|(i, _)| i)
}
