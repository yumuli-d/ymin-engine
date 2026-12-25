use super::*;
use std::cell::{Cell, RefCell};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetThreadDpiAwarenessContext,
};
use windows::{
    Win32::{Foundation::COLORREF, Graphics::Gdi::*, UI::Controls::DRAWITEMSTRUCT},
    core::w,
};
thread_local! {
 static WINDOW:Cell<HWND>=Cell::new(HWND::default());
 static ROWS:RefCell<Vec<DockItem>>=const{RefCell::new(Vec::new())};
 static ROW_ICONS:RefCell<Vec<Option<HICON>>>=const{RefCell::new(Vec::new())};
 static DELETE_PRESSED:Cell<Option<usize>>=const{Cell::new(None)};
 static STARTUP: Cell<Option<bool>> = const { Cell::new(None) };
 static HIDE_ICONS: Cell<bool> = const { Cell::new(true) };
 static SAVE_ERROR: Cell<bool> = const { Cell::new(false) };
}
pub(super) fn window() -> HWND {
    WINDOW.get()
}
const LIST: i32 = 10;
const SIDEBAR: i32 = 208;
pub(super) const CONTENT_LEFT: i32 = SIDEBAR + 24;
// GDI COLORREF values are stored as BGR.
const APPS_TAB: usize = 12;
const SETTINGS_TAB: usize = 13;
use theme::*;
const LOOK: usize = 14;
pub(super) const HOVER_PAGE: usize = 516;
pub(super) const PLACEMENT_PAGE: usize = 517;
const NAV: [usize; 6] = [
    APPS_TAB,
    LOOK,
    SETTINGS_TAB,
    514,
    HOVER_PAGE,
    PLACEMENT_PAGE,
];
const NAMES: [&str; 6] = [
    "应用管理",
    "Dock 外观",
    "系统设置",
    "组件管理",
    "悬停效果",
    "位置与对齐",
];
const PAGE_TITLES: [&str; 6] = [
    "应用管理",
    "Dock 外观",
    "系统设置",
    "桌面组件",
    "悬停效果",
    "位置与对齐",
];
const MODES_TEXT: [&str; 3] = ["跟随系统", "浅色", "深色"];
/// The window no longer has a separate title bar. All page coordinates are
/// already relative to the top of the client area.
pub(super) const TITLE_HEIGHT: i32 = 0;
const NAV_Y: [i32; 6] = [104, 148, 396, 312, 192, 236];
const MINIMIZE: usize = 20;
const MAXIMIZE: usize = 21;
const CLOSE: usize = 22;
const CONFIG: usize = 23;
pub(super) const HOVER_PRESET: usize = 1500;
pub(super) const HOVER_GROW_MINUS: usize = 1505;
pub(super) const HOVER_GROW_PLUS: usize = 1506;
pub(super) const HOVER_LIFT_MINUS: usize = 1507;
pub(super) const HOVER_LIFT_PLUS: usize = 1508;
pub(super) const HOVER_TOOLTIP: usize = 1509;
pub(super) const PLACE_CELL: usize = 1520;
pub(super) const PLACE_FREE: usize = 1529;
pub(super) const PLACE_SNAP: usize = 1530;
pub(super) const PLACE_EDGE_MINUS: usize = 1531;
pub(super) const PLACE_EDGE_PLUS: usize = 1532;
pub(super) const PLACE_MONITOR: usize = 1533;
pub(super) const PLACE_RESET: usize = 1534;
const THEME_TOP: i32 = 184;
const THEME_ROW: i32 = 56;
const THEME_CARD: i32 = 50;
const THEME_BOTTOM: i32 = THEME_TOP + THEME_ROW + THEME_CARD;
thread_local! {
static DIRECTORY:RefCell<String>=Default::default();
static THEME_SCROLL:Cell<i32>=const{Cell::new(0)};
static THEME_HOT:Cell<Option<usize>>=const{Cell::new(None)};
static THEME_DEL_HOT:Cell<Option<usize>>=const{Cell::new(None)};
static THEME_SCROLL_HOT:Cell<bool>=const{Cell::new(false)};
static THEME_DRAG:Cell<Option<i32>>=const{Cell::new(None)};
static HOVER_CFG:RefCell<HoverConfig>=RefCell::new(HoverConfig::default());
static TOOLTIP_CFG:RefCell<TooltipConfig>=RefCell::new(TooltipConfig::default());
static PLACE_CFG:RefCell<DockPlacement>=RefCell::new(DockPlacement::default());
}
struct ThemeArea {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    cell: i32,
    gap: i32,
    row_h: i32,
    card_h: i32,
    bar_left: i32,
    bar_right: i32,
    thumb_h: i32,
    travel: i32,
    max: i32,
    count: usize,
}
fn custom_count() -> usize {
    CUSTOMS.with_borrow(Vec::len)
}
unsafe fn theme_area(h: HWND) -> Option<ThemeArea> {
    let dpi = ui_dpi(h);
    let px = |v| scale(v, dpi);
    let mut r = RECT::default();
    GetClientRect(h, &mut r).ok()?;
    let left = px(CONTENT_LEFT);
    let right = r.right - px(36);
    let top = px(THEME_TOP);
    let gap = px(8);
    let cell = (right - left + gap) / 5;
    let count = PRESETS.len() + custom_count();
    let rows = ((count + 4) / 5) as i32;
    // Keep the theme grid at two rows; additional themes scroll within it.
    let view_rows = 2;
    let view = (view_rows - 1) * px(THEME_ROW) + px(THEME_CARD);
    let bottom = top + view;
    let content = (rows - 1) * px(THEME_ROW) + px(THEME_CARD);
    let max = (content - view).max(0);
    let thumb_h = (view * view / content.max(1)).max(px(24)).min(view);
    Some(ThemeArea {
        left,
        right,
        top,
        bottom,
        cell,
        gap,
        row_h: px(THEME_ROW),
        card_h: px(THEME_CARD),
        bar_left: r.right - px(24),
        bar_right: r.right - px(12),
        thumb_h,
        travel: view - thumb_h,
        max,
        count,
    })
}
unsafe fn theme_thumb(area: &ThemeArea) -> RECT {
    let y = area.top + area.travel * THEME_SCROLL.get().clamp(0, area.max) / area.max.max(1);
    RECT {
        left: area.bar_left,
        right: area.bar_right,
        top: y,
        bottom: y + area.thumb_h,
    }
}
unsafe fn theme_card(area: &ThemeArea, index: usize) -> RECT {
    let x = area.left + (index % 5) as i32 * area.cell;
    let y = area.top + (index / 5) as i32 * area.row_h - THEME_SCROLL.get().clamp(0, area.max);
    RECT {
        left: x,
        top: y,
        right: x + area.cell - area.gap,
        bottom: y + area.card_h,
    }
}
fn theme_del_rect(r: RECT, dpi: u32) -> RECT {
    RECT {
        left: r.right - scale(28, dpi),
        top: r.top + scale(4, dpi),
        right: r.right - scale(4, dpi),
        bottom: r.top + scale(24, dpi),
    }
}
unsafe fn theme_hit(area: &ThemeArea, x: i32, y: i32) -> Option<usize> {
    if x < area.left || x >= area.right || y < area.top || y >= area.bottom {
        return None;
    }
    let index = ((y + THEME_SCROLL.get().clamp(0, area.max) - area.top) / area.row_h) as usize * 5
        + ((x - area.left) / area.cell) as usize;
    if index >= area.count {
        return None;
    }
    let card = theme_card(area, index);
    (x >= card.left && x < card.right && y >= card.top && y < card.bottom).then_some(index)
}
unsafe fn theme_del_hit(area: &ThemeArea, index: usize, x: i32, y: i32, dpi: u32) -> bool {
    if index < PRESETS.len() {
        return false;
    }
    let button = theme_del_rect(theme_card(area, index), dpi);
    x >= button.left && x < button.right && y >= button.top && y < button.bottom
}
unsafe fn theme_scroll_to(h: HWND, offset: i32) {
    let max = theme_area(h).map_or(0, |a| a.max);
    THEME_SCROLL.set(offset.clamp(0, max));
    let _ = InvalidateRect(Some(h), None, false);
}
pub(super) fn set_directory(dir: &Path) {
    DIRECTORY.replace(dir.to_string_lossy().into_owned());
}
unsafe fn hit_test(h: HWND, l: LPARAM, dpi: u32) -> LRESULT {
    let mut rect = RECT::default();
    let _ = GetWindowRect(h, &mut rect);
    let x = low_signed(l.0) - rect.left;
    let y = high_signed(l.0) - rect.top;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let edge = scale(6, dpi);
    if !IsZoomed(h).as_bool() {
        let left = x < edge;
        let right = x >= width - edge;
        let top = y < edge;
        let bottom = y >= height - edge;
        let hit = match (left, right, top, bottom) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, _, _, _) => HTLEFT,
            (_, true, _, _) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            (_, _, _, true) => HTBOTTOM,
            _ => HTCLIENT,
        };
        if hit != HTCLIENT {
            return LRESULT(hit as isize);
        }
    }
    // Integrated caption area: the top band (brand + page heading) is the
    // drag handle. Window buttons are real child HWNDs and keep their own
    // hit-testing, so exclude their rectangle explicitly as well.
    let caption_h = scale(64, dpi);
    let controls_left = width - scale(46 * 3, dpi);
    if y < caption_h && !(x >= controls_left && y < scale(40, dpi)) {
        LRESULT(HTCAPTION as isize)
    } else {
        LRESULT(HTCLIENT as isize)
    }
}
thread_local! {
static PAGE:Cell<usize>=const{Cell::new(0)};
static LOCK:Cell<bool>=const{Cell::new(false)};
static HOT:Cell<usize>=const{Cell::new(0)};
static DEL:Cell<Option<usize>>=const{Cell::new(None)};
static PREVIEW:Cell<Option<(usize,i32)>>=const{Cell::new(None)};
static PANEL_BRUSH:Cell<HBRUSH>=Cell::new(HBRUSH::default());
static MOTION:RefCell<std::collections::HashMap<(usize,u8),Tween>>=Default::default();
}
struct Tween {
    from: f32,
    to: f32,
    start: std::time::Instant,
}
impl Tween {
    fn sample(&self, duration: f32) -> f32 {
        let t = (self.start.elapsed().as_secs_f32() / duration).min(1.);
        self.from + (self.to - self.from) * t * t * (3. - 2. * t)
    }
}
unsafe fn transition(h: HWND, id: usize, kind: u8, enabled: bool, duration: f32) -> f32 {
    let target = if enabled { 1. } else { 0. };
    MOTION.with_borrow_mut(|map| {
        let t = map.entry((id, kind)).or_insert_with(|| Tween {
            from: target,
            to: target,
            start: std::time::Instant::now(),
        });
        if t.to != target {
            t.from = t.sample(duration);
            t.to = target;
            t.start = std::time::Instant::now();
            SetTimer(Some(h), 50 + kind as usize, 16, None);
        }
        t.sample(duration)
    })
}
fn dock_option(id: usize) -> Option<(String, bool)> {
    if (HOVER_PRESET..HOVER_PRESET + 5).contains(&id) {
        let i = id - HOVER_PRESET;
        let names = ["无动画", "仅放大", "轻微浮动", "增强浮动", "自定义"];
        let presets = [
            HoverPreset::Off,
            HoverPreset::GrowOnly,
            HoverPreset::Light,
            HoverPreset::Strong,
            HoverPreset::Custom,
        ];
        let current = HOVER_CFG.with_borrow(|h| h.preset);
        return Some((names[i].into(), current == presets[i]));
    }
    if (PLACE_CELL..PLACE_CELL + 9).contains(&id) {
        let i = id - PLACE_CELL;
        let names = [
            "左上",
            "顶部居中",
            "右上",
            "左侧居中",
            "屏幕中心",
            "右侧居中",
            "左下",
            "底部居中",
            "右下",
        ];
        let h = match i % 3 {
            0 => HorizontalAnchor::Left,
            1 => HorizontalAnchor::Center,
            _ => HorizontalAnchor::Right,
        };
        let v = match i / 3 {
            0 => VerticalAnchor::Top,
            1 => VerticalAnchor::Center,
            _ => VerticalAnchor::Bottom,
        };
        let active = PLACE_CFG.with_borrow(|p| p.horizontal == h && p.vertical == v);
        return Some((names[i].into(), active));
    }
    match id {
        HOVER_GROW_MINUS | HOVER_LIFT_MINUS | PLACE_EDGE_MINUS => Some(("−".into(), false)),
        HOVER_GROW_PLUS | HOVER_LIFT_PLUS | PLACE_EDGE_PLUS => Some(("+".into(), false)),
        HOVER_TOOLTIP => {
            let on = TOOLTIP_CFG.with_borrow(|t| t.enabled);
            Some((
                format!("应用名称提示：{}", if on { "开" } else { "关" }),
                on,
            ))
        }
        PLACE_FREE => {
            let active = PLACE_CFG.with_borrow(|p| {
                p.horizontal == HorizontalAnchor::Free && p.vertical == VerticalAnchor::Free
            });
            Some(("自由定位".into(), active))
        }
        PLACE_SNAP => {
            let on = PLACE_CFG.with_borrow(|p| p.snap);
            Some((format!("智能吸附：{}", if on { "开" } else { "关" }), on))
        }
        PLACE_MONITOR => {
            let monitor = PLACE_CFG.with_borrow(|p| p.monitor.clone());
            let short = monitor.rsplit('\\').next().unwrap_or("自动");
            Some((format!("目标显示器：{short}"), false))
        }
        PLACE_RESET => Some(("恢复底部居中".into(), false)),
        _ => None,
    }
}
fn controls() -> Vec<(usize, &'static str, usize)> {
    let mut v = vec![
        (MENU_ADD, "＋ 添加", 0),
        (ENABLE, "启用 Dock", 2),
        (TOGGLE_STARTUP, "开机自动启动", 2),
        (TOGGLE_HIDE_ON_START, "启动时隐藏桌面图标", 2),
        (MENU_LOCK, "锁定 Dock 位置", 2),
        (OPACITY, "不透明度", 1),
        (RADIUS, "圆角", 1),
        (BORDER, "显示边框", 1),
        (RESET, "恢复当前主题默认值", 1),
    ];
    v.extend([
        (FILL, "背景颜色", 1),
        (EDGE, "边框颜色", 1),
        (SHADOW_ID, "阴影", 1),
        (ICON, "图标尺寸", 1),
        (GAP, "图标间距", 1),
        (PAD, "底座内边距", 1),
        (SAVE, "另存为自定义主题", 1),
        (MINIMIZE, "最小化", 99),
        (MAXIMIZE, "最大化或还原", 99),
        (CLOSE, "关闭", 99),
        (CONFIG, "更改配置目录", 2),
    ]);
    for i in 0..NAV.len() {
        v.push((NAV[i], NAMES[i], 99));
    }
    for i in 0..3 {
        v.push((MODE + i, MODES_TEXT[i], 2));
    }
    for i in 0..5 {
        v.push((
            HOVER_PRESET + i,
            ["无动画", "仅放大", "轻微浮动", "增强浮动", "自定义"][i],
            4,
        ));
    }
    v.extend([
        (HOVER_GROW_MINUS, "减小放大", 4),
        (HOVER_GROW_PLUS, "增大放大", 4),
        (HOVER_LIFT_MINUS, "减小抬升", 4),
        (HOVER_LIFT_PLUS, "增大抬升", 4),
        (HOVER_TOOLTIP, "应用名称提示", 4),
    ]);
    for i in 0..9 {
        v.push((
            PLACE_CELL + i,
            [
                "左上",
                "顶部居中",
                "右上",
                "左侧居中",
                "屏幕中心",
                "右侧居中",
                "左下",
                "底部居中",
                "右下",
            ][i],
            5,
        ));
    }
    v.extend([
        (PLACE_FREE, "自由定位", 5),
        (PLACE_SNAP, "智能吸附", 5),
        (PLACE_EDGE_MINUS, "减小边缘距离", 5),
        (PLACE_EDGE_PLUS, "增大边缘距离", 5),
        (PLACE_MONITOR, "目标显示器", 5),
        (PLACE_RESET, "恢复底部居中", 5),
    ]);
    v
}
unsafe fn apply_palette() {
    let h = window();
    if h.is_invalid() {
        return;
    }
    let dark = DARK_MODE.get() as i32;
    use windows::Win32::Graphics::Dwm::*;
    let _ = DwmSetWindowAttribute(
        h,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        (&dark as *const i32).cast(),
        4,
    );
    let old = PANEL_BRUSH.replace(CreateSolidBrush(COLORREF(colors().panel)));
    if !old.is_invalid() {
        let _ = DeleteObject(old.into());
    }
}
/// Keep WS_THICKFRAME for edge resizing while suppressing the system/DWM
/// non-client border that reappears when focus or DPI changes.
unsafe fn refresh_frame(h: HWND) {
    use windows::Win32::Graphics::Dwm::*;
    let none = DWMWA_COLOR_NONE;
    let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, (&none as *const u32).cast(), 4);
    let _ = SetWindowPos(
        h,
        None,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
    let _ = RedrawWindow(Some(h), None, None, RDW_FRAME | RDW_INVALIDATE);
}

unsafe fn update_page(h: HWND) {
    let page = PAGE.get();
    DragAcceptFiles(h, page == 0);
    for (id, _, section) in controls().into_iter().chain([(LIST as usize, "", 0)]) {
        if let Ok(c) = GetDlgItem(Some(h), id as i32) {
            let visible = (section == 99 || page == section)
                && (id != LIST as usize || ROWS.with_borrow(|r| !r.is_empty()));
            let _ = ShowWindow(c, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
    repaint();
}

unsafe fn repaint() {
    let h = window();
    if h.is_invalid() {
        return;
    }
    let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
}

pub(super) unsafe fn set_preferences(prefs: &Preferences) {
    LOCK.set(prefs.locked);
    apply_palette();
    HIDE_ICONS.set(prefs.hide_icons_on_start);
    SAVE_ERROR.set(false);
    HOVER_CFG.replace(prefs.hover.clone());
    TOOLTIP_CFG.replace(prefs.tooltip.clone());
    PLACE_CFG.replace(prefs.placement.clone().unwrap_or_default());
    repaint();
}

pub(super) unsafe fn themes_changed() {
    THEME_HOT.set(None);
    THEME_DEL_HOT.set(None);
    let h = window();
    if !h.is_invalid() {
        theme_scroll_to(h, THEME_SCROLL.get());
    }
}
/// Re-clamp the theme grid offset after a size/DPI or theme-count change.
unsafe fn theme_clamp(h: HWND) {
    let max = theme_area(h).map_or(0, |area| area.max);
    if THEME_SCROLL.replace(THEME_SCROLL.get().clamp(0, max)) != THEME_SCROLL.get() {
        let _ = InvalidateRect(Some(h), None, false);
    }
    if max == 0 {
        THEME_SCROLL_HOT.set(false);
        THEME_DRAG.set(None);
    }
}

pub(super) unsafe fn set_startup_state(value: Option<bool>) {
    STARTUP.set(value);
    repaint();
}

pub(super) unsafe fn set_save_error() {
    SAVE_ERROR.set(true);
    repaint();
}

unsafe fn list(h: HWND) -> HWND {
    GetDlgItem(Some(h), LIST).unwrap_or_default()
}
pub(super) unsafe fn refresh(items: Vec<DockItem>) {
    let h = window();
    if h.is_invalid() {
        return;
    }
    let l = list(h);
    let n = items.len();
    let icons = items
        .iter()
        .map(|item| shell_app_icon(&item.target, scale(32, ui_dpi(h)) as u32))
        .collect();
    for icon in ROW_ICONS.replace(icons).into_iter().flatten() {
        let _ = DestroyIcon(icon);
    }
    DELETE_PRESSED.set(None);
    SCROLL.set(0);
    ROWS.replace(items);
    SendMessageW(l, LB_RESETCONTENT, None, None);
    for i in 0..n {
        SendMessageW(l, LB_ADDSTRING, None, Some(LPARAM(i as isize)));
    }
    update_page(h);
}
pub(super) unsafe fn widgets_page() {
    PAGE.set(3);
    update_page(window());
    widgets::page(true);
}
pub(super) unsafe fn open(
    items: Vec<DockItem>,
    prefs: &Preferences,
    startup: Option<bool>,
) -> windows::core::Result<()> {
    let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let result = open_window(items);
    widgets::page(PAGE.get() == 3);
    set_preferences(prefs);
    set_startup_state(startup);
    if !previous.0.is_null() {
        SetThreadDpiAwarenessContext(previous);
    }
    result
}

pub(super) fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

unsafe fn ui_dpi(h: HWND) -> u32 {
    GetDpiForWindow(h).max(96)
}

unsafe fn layout(h: HWND) {
    let dpi = ui_dpi(h);
    let px = |n| scale(n, dpi);
    let mut r = RECT::default();
    if GetClientRect(h, &mut r).is_err() {
        return;
    }
    let left = px(CONTENT_LEFT);
    let width = r.right - left - px(24);
    // Keep controls below the visible theme grid at every DPI.
    let base_theme_bottom = px(THEME_BOTTOM);
    let theme_extra = theme_area(h).map_or(0, |area| (area.bottom - base_theme_bottom).max(0));
    let place = |id: usize, x, y, w: i32, height: i32| {
        if let Ok(c) = GetDlgItem(Some(h), id as i32) {
            let _ = SetWindowPos(
                c,
                None,
                x,
                y + px(TITLE_HEIGHT),
                w.max(1),
                height.max(1),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
            );
        }
    };
    for (i, id) in [CLOSE, MAXIMIZE, MINIMIZE].iter().enumerate() {
        place(*id, r.right - px((i as i32 + 1) * 46), 0, px(46), px(38));
    }
    for (i, id) in NAV.iter().enumerate() {
        let nested = i >= 4;
        place(
            *id,
            px(if nested { 30 } else { 12 }),
            px(NAV_Y[i]),
            px(if nested { SIDEBAR - 42 } else { SIDEBAR - 24 }),
            px(if nested { 32 } else { 40 }),
        );
    }
    place(
        LIST as usize,
        left,
        px(104),
        width - px(12),
        r.bottom - px(200 + TITLE_HEIGHT),
    );
    place(
        MENU_ADD,
        r.right - px(150 + 12 + 88),
        px(14),
        px(88),
        px(32),
    );
    for (i, id) in [TOGGLE_STARTUP, TOGGLE_HIDE_ON_START, MENU_LOCK]
        .iter()
        .enumerate()
    {
        place(*id, left, px([204, 280, 396][i]), width, px(68));
    }
    let step = (width + px(SPACE)) / 3;
    for i in 0..3 {
        place(
            MODE + i as usize,
            left + step * i,
            px(116),
            step - px(SPACE),
            px(40),
        );
    }
    place(ENABLE, left, px(472), width, px(68));
    place(CONFIG, left + width - px(136), px(580), px(136), px(36));
    let col = (width - px(12)) / 2;
    for (i, id) in [
        FILL, EDGE, OPACITY, RADIUS, BORDER, SHADOW_ID, ICON, GAP, PAD,
    ]
    .iter()
    .enumerate()
    {
        place(
            *id,
            left + (i as i32 % 2) * (col + px(12)),
            px(372 + 36 * (i as i32 / 2)) + theme_extra,
            col,
            px(34),
        );
    }
    place(SAVE, left, px(556) + theme_extra, px(152), px(36));
    place(
        RESET,
        left + width - px(144),
        px(556) + theme_extra,
        px(144),
        px(36),
    );
    let five = ((width - 4 * px(SPACE)) / 5).max(1);
    for i in 0..5 {
        place(
            HOVER_PRESET + i,
            left + i as i32 * (five + px(SPACE)),
            px(100),
            five,
            px(38),
        );
    }
    place(HOVER_GROW_MINUS, left + px(194), px(168), px(32), px(32));
    place(HOVER_GROW_PLUS, left + px(234), px(168), px(32), px(32));
    place(HOVER_LIFT_MINUS, left + px(194), px(214), px(32), px(32));
    place(HOVER_LIFT_PLUS, left + px(234), px(214), px(32), px(32));
    place(HOVER_TOOLTIP, left, px(264), width, px(40));
    let cell_w = (width - 2 * px(6)) / 3;
    for i in 0..9 {
        let col = i as i32 % 3;
        let row = i as i32 / 3;
        place(
            PLACE_CELL + i,
            left + col * (cell_w + px(6)),
            px(96 + row * 48),
            cell_w,
            px(42),
        );
    }
    let gy = 96 + 3 * 48;
    let half_w = (width - px(8)) / 2;
    place(PLACE_FREE, left, px(gy + 12), half_w, px(36));
    place(
        PLACE_RESET,
        left + half_w + px(8),
        px(gy + 12),
        half_w,
        px(36),
    );
    place(PLACE_MONITOR, left, px(gy + 58), width, px(36));
    place(PLACE_SNAP, left, px(gy + 104), width, px(36));
    place(
        PLACE_EDGE_MINUS,
        left + px(194),
        px(gy + 160),
        px(32),
        px(32),
    );
    place(
        PLACE_EDGE_PLUS,
        left + px(234),
        px(gy + 160),
        px(32),
        px(32),
    );
    SendMessageW(
        list(h),
        LB_SETITEMHEIGHT,
        None,
        Some(LPARAM(px(60) as isize)),
    );
    let _ = RedrawWindow(
        Some(h),
        None,
        None,
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
    );
    theme_clamp(h);
}

unsafe fn open_window(items: Vec<DockItem>) -> windows::core::Result<()> {
    let mut h = window();
    if h.is_invalid() {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("YminSettings");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as *const u16)).unwrap_or_default(),
            ..Default::default()
        });
        let style = WS_CLIPCHILDREN
            | WS_POPUP
            | WS_SYSMENU
            | WS_MINIMIZEBOX
            | WS_MAXIMIZEBOX
            | WS_THICKFRAME;
        let dpi = GetDpiForSystem();
        let r = RECT {
            right: scale(800, dpi),
            bottom: scale(660, dpi),
            ..Default::default()
        };

        h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Ymin Engine"),
            style,
            (GetSystemMetrics(SM_CXSCREEN) - scale(800, dpi)) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - scale(660, dpi)) / 2,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(instance),
            None,
        )?;

        for (id, cls, title, x, y, width, height, flags) in [
            (
                LIST as usize,
                w!("LISTBOX"),
                w!(""),
                24,
                88,
                536,
                300,
                (LBS_OWNERDRAWFIXED | LBS_NOSEL | LBS_NOINTEGRALHEIGHT) as u32,
            ),
            (
                MENU_ADD,
                w!("BUTTON"),
                w!("＋ 添加"),
                432,
                24,
                128,
                42,
                BS_OWNERDRAW as u32,
            ),
        ] {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                cls,
                title,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(flags),
                x,
                y,
                width,
                height,
                Some(h),
                Some(HMENU(id as _)),
                Some(instance),
                None,
            )?;
        }
        for (id, title, _) in controls() {
            if id == MENU_ADD {
                continue;
            }
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                PCWSTR(wide(title).as_ptr()),
                WS_CHILD | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                0,
                0,
                1,
                1,
                Some(h),
                Some(HMENU(id as _)),
                Some(instance),
                None,
            )?;
        }
        WINDOW.set(h);
        create_tip(h);
        apply_palette();
        refresh_frame(h);
        for (id, _, _) in controls() {
            let c = GetDlgItem(Some(h), id as i32)?;
            let _ = windows::Win32::UI::Shell::SetWindowSubclass(c, Some(component), id, 0);
        }
        let _ = windows::Win32::UI::Shell::SetWindowSubclass(list(h), Some(list_proc), 1, 0);
        layout(h);
        refresh(items);
    }
    let _ = ShowWindow(
        h,
        if IsIconic(h).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    let _ = SetForegroundWindow(h);
    Ok(())
}
pub(super) unsafe fn label(dc: HDC, r: RECT, s: &str, size: i32, color: u32, center: bool) {
    let weight = if size >= scale(20, ui_dpi(window())) {
        700
    } else {
        400
    };
    label_weight(dc, r, s, size, color, center, weight);
}
pub(super) unsafe fn label_weight(
    dc: HDC,
    mut r: RECT,
    s: &str,
    size: i32,
    color: u32,
    center: bool,
    weight: i32,
) {
    if s.is_empty() {
        return;
    }
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        if s.starts_with(|ch: char| ch as u32 >= 0xe000 && ch as u32 <= 0xf8ff) {
            w!("Segoe MDL2 Assets")
        } else if s.is_ascii() {
            w!("Segoe UI")
        } else {
            w!("Microsoft YaHei UI")
        },
    );
    let old = SelectObject(dc, font.into());
    SetTextColor(dc, COLORREF(color));
    SetBkMode(dc, TRANSPARENT);
    let mut text: Vec<u16> = s.encode_utf16().collect();
    DrawTextW(
        dc,
        &mut text,
        &mut r,
        DT_SINGLELINE
            | DT_VCENTER
            | DT_NOPREFIX
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { DT_LEFT },
    );
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
}
pub(super) unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    let brush = CreateSolidBrush(COLORREF(c));
    FillRect(dc, &r, brush);
    let _ = DeleteObject(brush.into());
}

unsafe fn preview_material(dc: HDC, rect: RECT, s: Style, background: u32, diameter: i32) {
    let alpha = s.opacity as f32 / 100.;
    let shade = |color| mix(background, color, alpha);
    if let Some(gradient) = gradient(s) {
        let saved = SaveDC(dc);
        let region = CreateRoundRectRgn(
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            diameter,
            diameter,
        );
        if saved != 0 && !region.is_invalid() {
            let _ = ExtSelectClipRgn(dc, Some(region), RGN_AND);
            let length = if gradient.vertical {
                rect.bottom - rect.top
            } else {
                rect.right - rect.left
            };
            for i in 0..length {
                let t = i as f32 * 2. / length.max(1) as f32;
                let index = (t as usize).min(1);
                let color = shade(mix(
                    gradient.stops[index],
                    gradient.stops[index + 1],
                    t - index as f32,
                ));
                let strip = if gradient.vertical {
                    RECT {
                        top: rect.top + i,
                        bottom: rect.top + i + 1,
                        ..rect
                    }
                } else {
                    RECT {
                        left: rect.left + i,
                        right: rect.left + i + 1,
                        ..rect
                    }
                };
                fill(dc, strip, color);
            }
            let _ = RestoreDC(dc, saved);
            let _ = DeleteObject(region.into());
            return;
        }
        if saved != 0 {
            let _ = RestoreDC(dc, saved);
        }
        if !region.is_invalid() {
            let _ = DeleteObject(region.into());
        }
    }
    if s.opacity > 0 {
        rounded_fill(dc, rect, shade(s.fill), diameter);
    }
}
pub(super) unsafe fn rounded_fill(dc: HDC, rect: RECT, color: u32, diameter: i32) {
    use windows::Win32::Graphics::GdiPlus::*;
    let mut graphics = std::ptr::null_mut();
    if GdipCreateFromHDC(dc, &mut graphics) == Ok {
        let mut path = std::ptr::null_mut();
        let mut brush = std::ptr::null_mut();
        let argb = 0xff000000 | (color.swap_bytes() >> 8);
        let mut painted = false;
        if GdipCreatePath(FillModeAlternate, &mut path) == Ok {
            if GdipCreateSolidFill(argb, &mut brush) == Ok {
                GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
                let d = diameter
                    .min(rect.right - rect.left)
                    .min(rect.bottom - rect.top) as f32;
                let x = rect.left as f32 - 0.5;
                let y = rect.top as f32 - 0.5;
                let right = rect.right as f32 - d - 0.5;
                let bottom = rect.bottom as f32 - d - 0.5;
                for (left, top, angle) in [
                    (x, y, 180.),
                    (right, y, 270.),
                    (right, bottom, 0.),
                    (x, bottom, 90.),
                ] {
                    GdipAddPathArc(path, left, top, d, d, angle, 90.);
                }
                GdipClosePathFigure(path);
                painted = GdipFillPath(graphics, brush.cast(), path) == Ok;
                GdipDeleteBrush(brush.cast());
            }
            GdipDeletePath(path);
        }
        GdipDeleteGraphics(graphics);
        if painted {
            return;
        }
    }
    let brush = CreateSolidBrush(COLORREF(color));
    let old_brush = SelectObject(dc, brush.into());
    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let _ = RoundRect(
        dc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        diameter,
        diameter,
    );
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    let _ = DeleteObject(brush.into());
}

fn delete_rect(mut row: RECT, dpi: u32) -> RECT {
    row.left = row.right - scale(78, dpi);
    row.right -= scale(12, dpi);
    row.top += scale(13, dpi);
    row.bottom -= scale(13, dpi);
    row
}

unsafe fn delete_hit(h: HWND, l: LPARAM) -> Option<usize> {
    let dpi = ui_dpi(h);
    let row_h = scale(60, dpi);
    let mut view = RECT::default();
    GetClientRect(h, &mut view).ok()?;
    let max = scroll_info(window()).map_or(0, |(_, max, _)| max);
    let offset = SCROLL.get().clamp(0, max);
    let (x, y) = (low_signed(l.0), high_signed(l.0));
    let index = ((y + offset) / row_h) as usize;
    if index >= ROWS.with_borrow(Vec::len) {
        return None;
    }
    let row = RECT {
        left: 0,
        top: index as i32 * row_h - offset,
        right: view.right,
        bottom: (index as i32 + 1) * row_h - offset,
    };
    let button = delete_rect(row, dpi);
    (x >= button.left && x < button.right && y >= button.top && y < button.bottom).then_some(index)
}
unsafe fn draw_row(dc: HDC, mut r: RECT, index: usize, dpi: u32) {
    let p = colors();
    let px = |v| scale(v, dpi);
    fill(dc, r, p.panel);
    ROWS.with_borrow(|rows| {
        let Some(item) = rows.get(index) else {
            return;
        };
        let button = delete_rect(r, dpi);
        let hit = DEL.get() == Some(index);
        if hit {
            rounded_fill(dc, button, mix(p.panel, p.error, 0.1), px(CONTROL * 2));
        }
        label(
            dc,
            button,
            "\u{e74d}",
            px(HEADING),
            if hit { p.error } else { p.muted },
            true,
        );
        ROW_ICONS.with_borrow(|icons| {
            if let Some(Some(icon)) = icons.get(index) {
                let side = px(32);
                let _ = DrawIconEx(
                    dc,
                    r.left + px(14),
                    (r.top + r.bottom - side) / 2,
                    *icon,
                    side,
                    side,
                    0,
                    None,
                    DI_NORMAL,
                );
            }
        });
        r.left += px(62);
        r.right = button.left - px(12);
        label(
            dc,
            RECT {
                top: r.top + px(4),
                bottom: r.top + px(33),
                ..r
            },
            &item.name,
            px(HEADING),
            p.text,
            false,
        );
        label(
            dc,
            RECT {
                top: r.top + px(29),
                bottom: r.bottom - px(4),
                ..r
            },
            &item.target,
            px(BODY),
            p.muted,
            false,
        );
    });
}
unsafe fn paint_list(h: HWND, target: HDC) {
    let dpi = ui_dpi(h);
    let mut view = RECT::default();
    if GetClientRect(h, &mut view).is_err() {
        return;
    }
    let width = view.right.max(1);
    let height = view.bottom.max(1);
    let memdc = CreateCompatibleDC(Some(target));
    let bitmap = CreateCompatibleBitmap(target, width, height);
    let old = SelectObject(memdc, bitmap.into());
    fill(memdc, view, colors().panel);
    let row_h = scale(60, dpi);
    let max = scroll_info(window()).map_or(0, |(_, max, _)| max);
    let offset = SCROLL.get().clamp(0, max);
    let first = (offset / row_h) as usize;
    ROWS.with_borrow(|rows| {
        for index in first..rows.len() {
            let top = index as i32 * row_h - offset;
            if top >= height {
                break;
            }
            if top + row_h <= 0 {
                continue;
            }
            draw_row(
                memdc,
                RECT {
                    left: 0,
                    top,
                    right: width,
                    bottom: top + row_h,
                },
                index,
                dpi,
            );
        }
    });
    let _ = BitBlt(target, 0, 0, width, height, Some(memdc), 0, 0, SRCCOPY);
    SelectObject(memdc, old);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(memdc);
}

thread_local! {
    static TIP:Cell<HWND>=Cell::new(HWND::default());
    static TIP_ROW:Cell<Option<usize>>=const{Cell::new(None)};
    static TIP_TEXT:RefCell<Vec<u16>>=Default::default();
}
unsafe fn create_tip(h: HWND) {
    use windows::Win32::UI::Controls::*;
    let Ok(tip) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        TOOLTIPS_CLASSW,
        PCWSTR::null(),
        WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX),
        0,
        0,
        0,
        0,
        Some(h),
        None,
        None,
        None,
    ) else {
        return;
    };
    TIP.set(tip);
    SendMessageW(
        tip,
        TTM_SETMAXTIPWIDTH,
        None,
        Some(LPARAM(scale(520, ui_dpi(h)) as isize)),
    );
    let mut tool = TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_IDISHWND | TTF_SUBCLASS,
        hwnd: h,
        uId: list(h).0 as usize,
        ..Default::default()
    };
    TIP_TEXT.with_borrow_mut(|text| {
        text.push(0);
        tool.lpszText = windows::core::PWSTR(text.as_mut_ptr());
    });
    SendMessageW(
        tip,
        TTM_ADDTOOLW,
        None,
        Some(LPARAM((&tool as *const TTTOOLINFOW) as isize)),
    );
}
unsafe fn tip_row(h: HWND, row: Option<usize>) {
    use windows::Win32::UI::Controls::*;
    if TIP.get().is_invalid() || TIP_ROW.replace(row) == row {
        return;
    }
    let value = ROWS.with_borrow(|items| {
        row.and_then(|i| items.get(i))
            .map_or_else(|| vec![0], |item| wide(&item.target))
    });
    let mut tool = TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_IDISHWND,
        hwnd: window(),
        uId: h.0 as usize,
        ..Default::default()
    };
    let old = TIP_TEXT.replace(value);
    TIP_TEXT.with_borrow_mut(|text| tool.lpszText = windows::core::PWSTR(text.as_mut_ptr()));
    SendMessageW(TIP.get(), TTM_POP, None, None);
    SendMessageW(
        TIP.get(),
        TTM_UPDATETIPTEXTW,
        None,
        Some(LPARAM((&tool as *const TTTOOLINFOW) as isize)),
    );
    drop(old);
}
thread_local! {
static SCROLL_DRAG:Cell<Option<i32>>=const{Cell::new(None)};
static SCROLL_HOT:Cell<bool>=const{Cell::new(false)};
static SCROLL:Cell<i32>=const{Cell::new(0)};
}
/// Returns the scrollbar thumb rectangle (in parent client coordinates),
/// the maximum scroll offset in pixels, and the thumb travel in pixels.
unsafe fn scroll_info(h: HWND) -> Option<(RECT, i32, i32)> {
    let dpi = ui_dpi(h);
    let mut r = RECT::default();
    GetClientRect(h, &mut r).ok()?;
    let height = r.bottom - scale(200 + TITLE_HEIGHT, dpi);
    let row = scale(60, dpi);
    let count = ROWS.with_borrow(Vec::len) as i32;
    let content = count * row;
    let max = content - height;
    if max <= 0 || height <= 0 {
        return None;
    }
    let thumb = (height * height / content.max(1))
        .max(scale(24, dpi))
        .min(height);
    let travel = height - thumb;
    let offset = SCROLL.get().clamp(0, max);
    let y = scale(104 + TITLE_HEIGHT, dpi) + travel * offset / max;
    let right = r.right - scale(24, dpi);
    Some((
        RECT {
            left: right - scale(12, dpi),
            right,
            top: y,
            bottom: y + thumb,
        },
        max,
        travel,
    ))
}
unsafe fn scroll_to(h: HWND, offset: i32) {
    let max = scroll_info(h).map_or(0, |(_, max, _)| max);
    SCROLL.set(offset.clamp(0, max));
    let _ = InvalidateRect(Some(list(h)), None, false);
    let _ = InvalidateRect(Some(h), None, false);
}
unsafe extern "system" fn list_proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            paint_list(h, dc);
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        WM_PRINTCLIENT => {
            paint_list(h, HDC(w.0 as _));
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let dpi = ui_dpi(h);
            let step = 3 * scale(60, dpi);
            let delta = high_signed(w.0 as isize);
            if let Some((_, max, _)) = scroll_info(window()) {
                let offset = SCROLL.get().clamp(0, max);
                scroll_to(window(), offset - delta * step / 120);
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                ..Default::default()
            };
            let _ = TrackMouseEvent(&mut t);
            let hit = delete_hit(h, l);
            let dpi = ui_dpi(h);
            let row_h = scale(60, dpi);
            let x = low_signed(l.0);
            let y = high_signed(l.0);
            let mut rect = RECT::default();
            let _ = GetClientRect(h, &mut rect);
            let max = scroll_info(window()).map_or(0, |(_, max, _)| max);
            let offset = SCROLL.get().clamp(0, max);
            let index = ((y + offset) / row_h) as usize;
            let row_top = index as i32 * row_h - offset;
            let path = index < ROWS.with_borrow(Vec::len)
                && x >= scale(62, dpi)
                && x < rect.right - scale(90, dpi)
                && y - row_top >= scale(29, dpi);
            tip_row(h, path.then_some(index));
            if DEL.replace(hit) != hit {
                let _ = InvalidateRect(Some(h), None, false);
            }
        }
        WM_MOUSELEAVE_LOCAL => {
            DEL.set(None);
            tip_row(h, None);
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_LBUTTONDOWN => DELETE_PRESSED.set(delete_hit(h, l)),
        WM_LBUTTONUP => {
            let pressed = DELETE_PRESSED.replace(None);
            if let Some(index) = pressed.filter(|&i| delete_hit(h, l) == Some(i)) {
                let dock = engine_window();
                let _ = PostMessageW(
                    Some(dock),
                    WM_COMMAND,
                    WPARAM(MENU_REMOVE_BASE + index),
                    LPARAM(0),
                );
            }
        }
        WM_CAPTURECHANGED => DELETE_PRESSED.set(None),
        _ => {}
    }
    windows::Win32::UI::Shell::DefSubclassProc(h, m, w, l)
}
pub(super) unsafe fn preview_changed() {
    if PAGE.get() == 1 {
        let _ = InvalidateRect(Some(window()), None, false);
    }
}
fn limits(id: usize) -> (i32, i32, i32) {
    theme::limits(STYLE.get(), id)
}
unsafe fn command(id: usize, value: i32) {
    let _ = PostMessageW(
        Some(engine_window()),
        WM_COMMAND,
        WPARAM(id),
        LPARAM(value as isize),
    );
}
unsafe extern "system" fn component(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let slider = slider(id);
    let invalidate = || {
        let _ = InvalidateRect(Some(h), None, false);
    };
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PRINTCLIENT => {
            let mut rect = RECT::default();
            let _ = GetClientRect(h, &mut rect);
            let item = DRAWITEMSTRUCT {
                CtlID: id as u32,
                hwndItem: h,
                hDC: HDC(w.0 as _),
                rcItem: rect,
                ..Default::default()
            };
            draw_button(&item, ui_dpi(h).max(96));
            return LRESULT(1);
        }
        WM_TIMER if (50..=52).contains(&w.0) => {
            let kind = (w.0 - 50) as u8;
            if MOTION.with_borrow(|map| {
                map.get(&(id, kind)).is_none_or(|v| {
                    v.start.elapsed().as_secs_f32() >= MOTION_SECONDS[kind as usize]
                })
            }) {
                let _ = KillTimer(Some(h), w.0);
            }
            invalidate();
            return LRESULT(0);
        }
        WM_GETDLGCODE if slider => return LRESULT(DLGC_WANTARROWS as isize),
        WM_MOUSEMOVE | WM_LBUTTONDOWN => {
            if HOT.replace(id) != id {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut t);
                invalidate();
            }
            if slider && (m == WM_LBUTTONDOWN || PREVIEW.get().is_some_and(|p| p.0 == id)) {
                if m == WM_LBUTTONDOWN {
                    SetCapture(h);
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(h));
                }
                let dpi = ui_dpi(h);
                let mut rect = RECT::default();
                let _ = GetClientRect(h, &mut rect);
                let (min, max, _) = limits(id);
                let len = (rect.right - scale(156, dpi)).max(1);
                let x = (low_signed(l.0) - scale(100, dpi)).clamp(0, len);
                let val = min + ((max - min) * x + len / 2) / len;
                if PREVIEW.replace(Some((id, val))) != Some((id, val)) {
                    invalidate();
                    let _ = PostMessageW(
                        Some(engine_window()),
                        WM_APP + 42,
                        WPARAM(id),
                        LPARAM(val as isize),
                    );
                }
                return LRESULT(0);
            }
        }
        WM_LBUTTONUP if slider => {
            if let Some((_, value)) = PREVIEW.take() {
                command(id, value);
            }
            let _ = ReleaseCapture();
            return LRESULT(0);
        }
        WM_CAPTURECHANGED if slider => {
            if let Some((_, val)) = PREVIEW.take() {
                command(id, val);
            }
        }
        WM_KEYDOWN if slider && matches!(w.0, 37..=40) => {
            let (min, max, val) = limits(id);
            command(
                id,
                (val + if matches!(w.0, 37 | 40) { -1 } else { 1 }).clamp(min, max),
            );
            return LRESULT(0);
        }
        WM_MOUSELEAVE_LOCAL => {
            if HOT.get() == id {
                HOT.set(0);
            }
            invalidate();
        }
        WM_SETFOCUS | WM_KILLFOCUS => invalidate(),
        _ => {}
    }
    windows::Win32::UI::Shell::DefSubclassProc(h, m, w, l)
}
unsafe fn draw_button(d: &DRAWITEMSTRUCT, dpi: u32) {
    let dc = d.hDC;
    let id = d.CtlID as usize;
    let r = d.rcItem;
    let p = colors();
    let px = |v| scale(v, dpi);
    let hot = HOT.get() == id;
    let down = d.itemState.0 & 1 != 0;
    let disabled = id == TOGGLE_STARTUP && STARTUP.get().is_none();
    let nav = NAV.iter().position(|v| *v == id);
    let style = STYLE.get();
    if matches!(id, MINIMIZE | MAXIMIZE | CLOSE) {
        let bg = if hot && id == CLOSE {
            p.error
        } else if hot || down {
            p.hover
        } else {
            p.panel
        };
        fill(dc, r, bg);
        let glyph = match id {
            MINIMIZE => "\u{e921}",
            MAXIMIZE if IsZoomed(window()).as_bool() => "\u{e923}",
            MAXIMIZE => "\u{e922}",
            _ => "\u{e8bb}",
        };
        label(
            dc,
            r,
            glyph,
            px(12),
            if hot && id == CLOSE { p.on } else { p.text },
            true,
        );
        return;
    }
    if let Some((text, active)) = dock_option(id) {
        let bg = if active {
            p.accent
        } else if hot || down {
            p.hover
        } else {
            p.bg
        };
        fill(dc, r, p.panel);
        rounded_fill(dc, r, bg, px(9));
        label(
            dc,
            r,
            &text,
            px(BODY),
            if active { p.on } else { p.text },
            true,
        );
        return;
    }
    let selected =
        nav == Some(PAGE.get()) || (MODE..MODE + 3).contains(&id) && MODES[id - MODE] == style.mode;
    let color = if disabled {
        p.muted
    } else if selected || id == RESET {
        p.accent
    } else {
        p.text
    };
    let bg = surface(down, hot, selected, disabled);
    let focus = d.itemState.0 & 16 != 0 && d.itemState.0 & 512 == 0;
    fill(dc, r, if nav.is_some() { p.bg } else { p.panel });
    let inset = if focus {
        rounded_fill(dc, r, p.accent, px(CONTROL * 2));
        px(1)
    } else {
        0
    };
    let inner = RECT {
        left: r.left + inset,
        top: r.top + inset,
        right: r.right - inset,
        bottom: r.bottom - inset,
    };
    let row = |x, y, right, bottom| RECT {
        left: px(x),
        top: px(y),
        right: r.right - px(right),
        bottom: r.bottom - px(bottom),
    };
    let mid = r.bottom / 2;
    let mut ink = color;
    let surface = if id == MENU_ADD {
        ink = p.on;
        mix(
            p.accent,
            p.text,
            if down {
                0.22
            } else if hot {
                0.12
            } else {
                0.
            },
        )
    } else if nav.is_some() && !selected && !hot && !down {
        p.bg
    } else if bg == p.panel && id != RESET {
        p.bg
    } else {
        bg
    };
    let t = transition(d.hwndItem, id, 0, hot, MOTION_SECONDS[0]);
    let surface = if !selected && !down && !disabled && id != MENU_ADD {
        mix(
            if id == RESET || slider(id) || id == BORDER {
                p.panel
            } else {
                p.bg
            },
            p.hover,
            t,
        )
    } else {
        surface
    };
    let surface = if nav.is_some() && !down {
        mix(
            mix(p.bg, p.hover, t),
            mix(p.panel, p.accent, 0.12),
            transition(d.hwndItem, id, 2, selected, MOTION_SECONDS[2]),
        )
    } else {
        surface
    };
    rounded_fill(dc, inner, surface, px(2 * CONTROL));
    if let Some(i) = nav {
        if selected {
            rounded_fill(
                dc,
                RECT {
                    left: r.left + px(3),
                    top: r.top + px(9),
                    right: r.left + px(6),
                    bottom: r.bottom - px(9),
                },
                p.accent,
                px(3),
            );
        }
        if i >= 4 {
            label(dc, row(20, 0, 4, 0), NAMES[i], px(SMALL), ink, false);
        } else {
            label(
                dc,
                RECT { right: px(44), ..r },
                ["\u{e71d}", "\u{e790}", "\u{e713}", "\u{e80a}"][i],
                px(HEADING),
                ink,
                true,
            );
            label(dc, row(44, 0, 4, 0), NAMES[i], px(BODY), ink, false);
        }
    } else if id == CONFIG {
        label(dc, r, "更改配置目录", px(BODY), p.accent, true);
    } else if id == FILL || id == EDGE {
        let value = if id == FILL { style.fill } else { style.edge };
        label(
            dc,
            row(12, 0, 0, 0),
            if id == FILL {
                "背景颜色"
            } else {
                "边框颜色"
            },
            px(BODY),
            ink,
            false,
        );
        rounded_fill(
            dc,
            RECT {
                left: r.right - px(36),
                ..row(0, 7, 12, 7)
            },
            value,
            px(8),
        );
    } else if id == SAVE {
        label(dc, r, "另存为自定义主题", px(BODY), p.accent, true);
    } else if (MODE..MODE + 3).contains(&id) {
        label(dc, r, MODES_TEXT[id - MODE], px(BODY), ink, true);
    } else if id == MENU_ADD || id == RESET {
        label(
            dc,
            r,
            if id == MENU_ADD {
                "＋ 添加"
            } else {
                "恢复当前主题默认值"
            },
            px(BODY),
            ink,
            true,
        );
    } else if slider(id) {
        let (min, max, val) = limits(id);
        let v = PREVIEW.get().filter(|x| x.0 == id).map_or(val, |x| x.1);
        let a = px(100);
        let b = r.right - px(56);
        let x = a + (b - a) * (v - min) / (max - min);
        label(
            dc,
            row(16, 0, 0, 0),
            match id {
                OPACITY => "不透明度",
                RADIUS => "圆角",
                SHADOW_ID => "阴影",
                ICON => "图标尺寸",
                GAP => "图标间距",
                _ => "底座内边距",
            },
            px(BODY),
            ink,
            false,
        );
        for (end, c) in [(b, p.line), (x, p.accent)] {
            if end > a {
                rounded_fill(
                    dc,
                    RECT {
                        left: a,
                        right: end,
                        top: mid - px(2),
                        bottom: mid + px(2),
                    },
                    c,
                    px(4),
                );
            }
        }
        let s = px(if hot { 8 } else { 7 });
        rounded_fill(
            dc,
            RECT {
                left: x - s,
                right: x + s,
                top: mid - s,
                bottom: mid + s,
            },
            p.accent,
            s * 2,
        );
        label(
            dc,
            RECT {
                left: b + px(8),
                ..r
            },
            &format!(
                "{}{}",
                v,
                if id == OPACITY || id == SHADOW_ID {
                    "%"
                } else {
                    " px"
                }
            ),
            px(SMALL),
            p.muted,
            true,
        );
    } else {
        let (title, help, on) = match id {
            ENABLE => ("启用 Dock", "控制应用启动器模块", dock_enabled()),
            TOGGLE_STARTUP => (
                "开机自动启动",
                "登录 Windows 后运行 Ymin Engine",
                STARTUP.get().unwrap_or(false),
            ),
            TOGGLE_HIDE_ON_START => (
                "启动时隐藏桌面图标",
                "退出时恢复原有桌面图标状态",
                HIDE_ICONS.get(),
            ),
            MENU_LOCK => (
                "锁定 Dock 位置",
                "防止意外移动底座，仍可拖动图标排序",
                LOCK.get(),
            ),
            _ => ("显示边框", "", style.border),
        };
        label(
            dc,
            row(16, 0, 72, if help.is_empty() { 0 } else { 22 }),
            title,
            px(BODY),
            ink,
            false,
        );
        if !help.is_empty() {
            label(dc, row(16, 22, 72, 0), help, px(SMALL), p.muted, false);
        }
        let x = r.right - px(56);
        if disabled {
            label(
                dc,
                RECT {
                    left: x - px(16),
                    ..r
                },
                "不可用",
                px(SMALL),
                p.muted,
                true,
            );
            return;
        }
        let t = transition(d.hwndItem, id, 1, on, MOTION_SECONDS[1]);
        rounded_fill(
            dc,
            RECT {
                left: x,
                right: x + px(40),
                top: mid - px(11),
                bottom: mid + px(11),
            },
            mix(mix(p.line, p.muted, 0.45), p.accent, t),
            px(22),
        );
        let cx = x + px(11) + (px(18) as f32 * t).round() as i32;
        rounded_fill(
            dc,
            RECT {
                left: cx - px(8),
                right: cx + px(8),
                top: mid - px(8),
                bottom: mid + px(8),
            },
            mix(p.panel, p.on, t),
            px(16),
        );
    }
}
unsafe fn draw_theme_card(
    dc: HDC,
    r: RECT,
    index: usize,
    dpi: u32,
    selected: bool,
    hot: bool,
    del_hot: bool,
) {
    let p = colors();
    let px = |v| scale(v, dpi);
    let style = STYLE.get();
    let custom = index >= PRESETS.len();
    let surface = if selected {
        mix(p.panel, p.accent, 0.12)
    } else {
        mix(
            p.bg,
            p.hover,
            transition(window(), 1400 + index, 0, hot, MOTION_SECONDS[0]),
        )
    };
    rounded_fill(dc, r, surface, px(2 * CONTROL));
    let (material, name) = if custom {
        let saved = CUSTOMS.with_borrow(|v| v.get(index - PRESETS.len()).copied());
        let Some(saved) = saved else {
            return;
        };
        (saved, format!("自定义 {}", index - PRESETS.len() + 1))
    } else {
        let preset = &PRESETS[index];
        (select(style, preset), preset.name.to_string())
    };
    let sample = RECT {
        left: r.left + px(12),
        top: r.top + px(6),
        right: r.right - px(12),
        bottom: r.bottom - px(24),
    };
    preview_material(
        dc,
        sample,
        material,
        surface,
        px(material.radius as i32 / 2),
    );
    let center = (r.left + r.right) / 2;
    for i in -1..=1 {
        let x = center + i * px(14);
        rounded_fill(
            dc,
            RECT {
                left: x - px(5),
                top: r.top + px(11),
                right: x + px(5),
                bottom: r.top + px(21),
            },
            [c(0x729ad8), c(0xe4ae65), c(0x66b7a7)][(i + 1) as usize],
            px(5),
        );
    }
    let ink = if selected { p.accent } else { p.text };
    label(
        dc,
        RECT {
            left: r.left + if custom { px(12) } else { 0 },
            top: r.top + px(24),
            right: r.right - if custom { px(28) } else { 0 },
            bottom: r.bottom,
        },
        &name,
        px(SMALL),
        ink,
        true,
    );
    if selected {
        label(
            dc,
            RECT {
                left: r.left + px(2),
                top: r.top + px(2),
                right: r.left + px(22),
                bottom: r.top + px(22),
            },
            "✓",
            px(SMALL),
            p.accent,
            true,
        );
    }
    if custom {
        let button = theme_del_rect(r, dpi);
        if del_hot {
            rounded_fill(dc, button, mix(p.panel, p.error, 0.1), px(CONTROL * 2));
        }
        label(
            dc,
            button,
            "\u{e74d}",
            px(HEADING),
            if del_hot { p.error } else { p.muted },
            true,
        );
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let dpi = ui_dpi(h).max(96);
    let px = |n| scale(n, dpi);
    match m {
        WM_CTLCOLORLISTBOX => {
            let _ = SetBkColor(HDC(w.0 as _), COLORREF(colors().panel));
            return LRESULT(PANEL_BRUSH.get().0 as isize);
        }
        WM_NCCALCSIZE => {
            if IsZoomed(h).as_bool() {
                let rect = &mut *(l.0 as *mut RECT);
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info)
                    .as_bool()
                {
                    *rect = info.rcWork;
                }
            }
            return LRESULT(0);
        }
        WM_NCHITTEST => return hit_test(h, l, dpi),
        WM_NCPAINT => return LRESULT(0),
        WM_NCACTIVATE => return LRESULT(1),
        WM_ACTIVATE | WM_SETFOCUS | WM_KILLFOCUS => {
            refresh_frame(h);
            return LRESULT(0);
        }
        WM_NCLBUTTONDBLCLK if w.0 == HTCAPTION as usize => {
            let _ = ShowWindow(
                h,
                if IsZoomed(h).as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                },
            );
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => layout(h),
        WM_LBUTTONDOWN if PAGE.get() == 3 => {
            widgets::click(
                low_signed(l.0) * 96 / dpi as i32 - CONTENT_LEFT,
                high_signed(l.0) * 96 / dpi as i32 - TITLE_HEIGHT,
            );
        }
        WM_MOUSEMOVE if PAGE.get() == 3 => {
            let x = low_signed(l.0) * 96 / dpi as i32 - CONTENT_LEFT;
            let y = high_signed(l.0) * 96 / dpi as i32 - TITLE_HEIGHT;
            widgets::hover(x, y);
            if w.0 & 1 != 0 {
                widgets::parameter(x, false);
            }
        }
        WM_LBUTTONUP if PAGE.get() == 3 => {
            widgets::parameter(0, true);
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED if PAGE.get() == 3 => widgets::parameter(0, true),
        WM_MOUSEWHEEL if PAGE.get() == 3 => widgets::scroll(high_signed(w.0 as isize) > 0),
        WM_MOUSEMOVE | WM_LBUTTONDOWN if PAGE.get() == 0 => {
            if let Some((thumb, max, travel)) = scroll_info(h) {
                let x = low_signed(l.0);
                let y = high_signed(l.0);
                let hot = x >= thumb.left
                    && x <= thumb.right
                    && y >= px(104 + TITLE_HEIGHT)
                    && y < px(104 + TITLE_HEIGHT) + travel + thumb.bottom - thumb.top;
                if SCROLL_HOT.replace(hot) != hot {
                    let _ = InvalidateRect(Some(h), None, false);
                }
                if hot {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        ..Default::default()
                    };
                    let _ = TrackMouseEvent(&mut track);
                    if m == WM_LBUTTONDOWN {
                        SetCapture(h);
                        SCROLL_DRAG.set(Some(if y >= thumb.top && y <= thumb.bottom {
                            y - thumb.top
                        } else {
                            (thumb.bottom - thumb.top) / 2
                        }));
                    }
                }
                if let Some(grab) = SCROLL_DRAG.get() {
                    let progress = (y - px(104 + TITLE_HEIGHT) - grab).clamp(0, travel);
                    scroll_to(h, progress * max / travel.max(1));
                }
            }
        }
        WM_MOUSEWHEEL if PAGE.get() == 1 => {
            if let Some(area) = theme_area(h) {
                let delta = high_signed(w.0 as isize);
                theme_scroll_to(h, THEME_SCROLL.get() - delta * area.row_h / 120);
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN if PAGE.get() == 1 => {
            if let Some(area) = theme_area(h) {
                let x = low_signed(l.0);
                let y = high_signed(l.0) - px(TITLE_HEIGHT);
                let thumb = theme_thumb(&area);
                let scroll_hot = area.max > 0
                    && x >= thumb.left
                    && x <= thumb.right
                    && y >= area.top
                    && y < area.bottom;
                if THEME_SCROLL_HOT.replace(scroll_hot) != scroll_hot {
                    let _ = InvalidateRect(Some(h), None, false);
                }
                if scroll_hot {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        ..Default::default()
                    };
                    let _ = TrackMouseEvent(&mut track);
                    if m == WM_LBUTTONDOWN {
                        SetCapture(h);
                        THEME_DRAG.set(Some(if y >= thumb.top && y <= thumb.bottom {
                            y - thumb.top
                        } else {
                            area.thumb_h / 2
                        }));
                    }
                }
                if let Some(grab) = THEME_DRAG.get() {
                    let progress = (y - area.top - grab).clamp(0, area.travel);
                    theme_scroll_to(h, progress * area.max / area.travel.max(1));
                } else if m == WM_LBUTTONDOWN {
                    if let Some(index) = theme_hit(&area, x, y) {
                        if theme_del_hit(&area, index, x, y, dpi) {
                            command(theme::CUSTOM_DELETE, (index - PRESETS.len()) as i32);
                        } else if index < PRESETS.len() {
                            command(theme::PRESET + index, 0);
                        } else {
                            command(theme::CUSTOM + index - PRESETS.len(), 0);
                        }
                    }
                } else {
                    let hit = theme_hit(&area, x, y);
                    let del = hit.filter(|&i| theme_del_hit(&area, i, x, y, dpi));
                    if THEME_HOT.replace(hit) != hit || THEME_DEL_HOT.replace(del) != del {
                        let _ = InvalidateRect(Some(h), None, false);
                    }
                }
            }
        }
        WM_LBUTTONUP if SCROLL_DRAG.take().is_some() || THEME_DRAG.take().is_some() => {
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => {
            SCROLL_DRAG.set(None);
            THEME_DRAG.set(None);
        }
        WM_MOUSELEAVE_LOCAL => {
            SCROLL_HOT.set(false);
            THEME_HOT.set(None);
            THEME_DEL_HOT.set(None);
            THEME_SCROLL_HOT.set(false);
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT {
                x: px(720),
                y: px(660),
            };
            let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
            let mut mon = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut mon).as_bool() {
                info.ptMaxPosition = POINT {
                    x: mon.rcWork.left - mon.rcMonitor.left,
                    y: mon.rcWork.top - mon.rcMonitor.top,
                };
                info.ptMaxSize = POINT {
                    x: mon.rcWork.right - mon.rcWork.left,
                    y: mon.rcWork.bottom - mon.rcWork.top,
                };
            }
        }
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(
                h,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(h);
            refresh_frame(h);
            let items = ROWS.with_borrow(Clone::clone);
            refresh(items);
        }
        WM_MEASUREITEM => {
            (*(l.0 as *mut windows::Win32::UI::Controls::MEASUREITEMSTRUCT)).itemHeight =
                px(60) as u32;
            return LRESULT(1);
        }
        WM_DRAWITEM => {
            let original = &*(l.0 as *const DRAWITEMSTRUCT);
            let target = original.hDC;
            let target_rect = original.rcItem;
            let width = (target_rect.right - target_rect.left).max(1);
            let height = (target_rect.bottom - target_rect.top).max(1);
            // Draw the row into an off-screen bitmap first so a repaint is
            // presented in one piece instead of exposing half-drawn rows.
            let memdc = CreateCompatibleDC(Some(target));
            let bitmap = CreateCompatibleBitmap(target, width, height);
            let old = SelectObject(memdc, bitmap.into());
            let mut local = *original;
            local.hDC = memdc;
            local.rcItem = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            let d = &local;
            draw_button(d, dpi);
            let _ = BitBlt(
                target,
                target_rect.left,
                target_rect.top,
                width,
                height,
                Some(memdc),
                0,
                0,
                SRCCOPY,
            );
            SelectObject(memdc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memdc);
            return LRESULT(1);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let target = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let width = r.right.max(1);
            let height = r.bottom.max(1);
            let memdc = CreateCompatibleDC(Some(target));
            let bitmap = CreateCompatibleBitmap(target, width, height);
            let old = SelectObject(memdc, bitmap.into());
            let dc = memdc;
            let p = colors();
            let page = PAGE.get();
            let left = px(CONTENT_LEFT);
            let right = r.right - px(24);
            fill(dc, r, p.panel);
            fill(
                dc,
                RECT {
                    right: px(SIDEBAR),
                    ..r
                },
                p.bg,
            );
            let brand = HICON(GetClassLongPtrW(h, GCLP_HICON) as _);
            let _ = DrawIconEx(
                dc,
                px(20),
                px(22),
                brand,
                px(28),
                px(28),
                0,
                None,
                DI_NORMAL,
            );
            label_weight(
                dc,
                RECT {
                    left: px(58),
                    right: px(SIDEBAR - 8),
                    top: px(17),
                    bottom: px(55),
                },
                "Ymin Engine",
                px(BRAND),
                p.text,
                false,
                600,
            );
            label(
                dc,
                RECT {
                    left,
                    right: r.right - px(150),
                    top: px(14),
                    bottom: px(48),
                },
                if page == 3 {
                    widgets::page_heading().0
                } else {
                    PAGE_TITLES[page]
                },
                px(TITLE),
                p.text,
                false,
            );
            let count = ROWS.with_borrow(Vec::len);
            for (y, name) in [(84, "Dock"), (290, "桌面组件"), (374, "通用")] {
                label(
                    dc,
                    RECT {
                        left: px(20),
                        top: px(y),
                        right: px(SIDEBAR),
                        bottom: px(y + 22),
                    },
                    name,
                    px(SMALL),
                    p.muted,
                    false,
                );
            }
            let line = |y, height, text: &str, size, color| {
                label(
                    dc,
                    RECT {
                        left,
                        right,
                        top: px(y),
                        bottom: px(y + height),
                    },
                    text,
                    px(size),
                    color,
                    false,
                )
            };
            let help = format!("共 {count} 个应用  ·  在 Dock 上拖动图标调整顺序");
            label(
                dc,
                RECT {
                    left,
                    right: r.right - px(150),
                    top: px(49),
                    bottom: px(73),
                },
                if page == 3 {
                    widgets::page_heading().1
                } else {
                    [
                        help.as_str(),
                        "选择材质并实时调整桌面上的 Dock",
                        "管理界面主题、启动方式和桌面行为",
                        "管理桌面上的小组件与外观",
                        "调整 Dock 图标的悬停放大、抬升和名称提示",
                        "选择 Dock 的停靠位置并设置边缘与吸附",
                    ][page]
                },
                px(SMALL),
                p.muted,
                false,
            );
            match page {
                3 => widgets::paint(dc, dpi, left, right),
                0 => {
                    if let Some((mut thumb, _, _)) = scroll_info(h) {
                        thumb.top -= px(TITLE_HEIGHT);
                        thumb.bottom -= px(TITLE_HEIGHT);
                        let side = px(if SCROLL_HOT.get() { 6 } else { 4 });
                        let center = (thumb.left + thumb.right) / 2;
                        rounded_fill(
                            dc,
                            RECT {
                                left: center - side / 2,
                                right: center + (side + 1) / 2,
                                ..thumb
                            },
                            mix(p.line, p.muted, if SCROLL_HOT.get() { 0.8 } else { 0.48 }),
                            side,
                        );
                    }
                    if count == 0 {
                        let center = (px(112) + r.bottom - px(100)) / 2;
                        label(
                            dc,
                            RECT {
                                left,
                                right,
                                top: center - px(34),
                                bottom: center,
                            },
                            "还没有应用",
                            px(HEADING),
                            p.text,
                            true,
                        );
                        label(
                            dc,
                            RECT {
                                left,
                                right,
                                top: center + px(4),
                                bottom: center + px(30),
                            },
                            "点击右上角添加，或将快捷方式拖入下方区域",
                            px(SMALL),
                            p.muted,
                            true,
                        );
                    }
                    let zone = RECT {
                        left,
                        right,
                        top: r.bottom - px(80),
                        bottom: r.bottom - px(24),
                    };
                    rounded_fill(dc, zone, p.bg, px(PANEL * 2));
                    label(
                        dc,
                        zone,
                        "将一个或多个快捷方式拖到这里添加",
                        px(BODY),
                        p.muted,
                        true,
                    );
                }
                1 => {
                    let s = STYLE.get();
                    let area = RECT {
                        left,
                        top: px(88),
                        right,
                        bottom: px(172),
                    };
                    rounded_fill(dc, area, p.bg, px(24));
                    let center = (left + right) / 2;
                    let step = px((s.icon + s.gap) as i32) / 2;
                    let count = ROW_ICONS.with_borrow(|icons| icons.len().min(4)) as i32;
                    let half = step * count.max(1) / 2 + px(s.padding as i32) / 2;
                    let height = px(s.icon as i32 + 20) / 2;
                    let preview = RECT {
                        left: center - half,
                        right: center + half,
                        top: px(130) - height / 2,
                        bottom: px(130) + height / 2,
                    };
                    if s.shadow > 0 {
                        rounded_fill(
                            dc,
                            RECT {
                                top: preview.top + px(2),
                                bottom: preview.bottom + px(2),
                                ..preview
                            },
                            mix(p.bg, 0, s.shadow as f32 / 100.),
                            px(s.radius as i32),
                        );
                    }
                    if s.border {
                        rounded_fill(dc, preview, s.edge, px(s.radius as i32));
                    }
                    let inset = if s.border { 1 } else { 0 };
                    preview_material(
                        dc,
                        RECT {
                            left: preview.left + inset,
                            top: preview.top + inset,
                            right: preview.right - inset,
                            bottom: preview.bottom - inset,
                        },
                        s,
                        p.bg,
                        px(s.radius as i32),
                    );
                    ROW_ICONS.with_borrow(|icons| {
                        for (i, icon) in icons.iter().take(4).enumerate() {
                            if let Some(icon) = icon {
                                let size = px(s.icon as i32) / 2;
                                let x = center + (i as i32 * 2 + 1 - count) * step / 2;
                                let _ = DrawIconEx(
                                    dc,
                                    x - size / 2,
                                    px(130) - size / 2,
                                    *icon,
                                    size,
                                    size,
                                    0,
                                    None,
                                    DI_NORMAL,
                                );
                            }
                        }
                    });
                    let note = if s.custom > 0 {
                        format!("自定义 {}", s.custom)
                    } else if matches!(s.preset, StringId::Frosted | StringId::Obsidian) {
                        "半透明效果".into()
                    } else if s.preset == StringId::Legacy {
                        "原有外观".into()
                    } else {
                        String::new()
                    };
                    label(
                        dc,
                        RECT {
                            left: left + px(12),
                            ..area
                        },
                        &note,
                        px(SMALL),
                        p.muted,
                        false,
                    );
                    if let Some(area) = theme_area(h) {
                        let style = STYLE.get();
                        for i in 0..area.count {
                            let card = theme_card(&area, i);
                            if card.bottom < area.top || card.top > area.bottom {
                                continue;
                            }
                            let selected = if i < PRESETS.len() {
                                style.custom == 0 && PRESETS[i].id == style.preset
                            } else {
                                style.custom as usize == i - PRESETS.len() + 1
                            };
                            draw_theme_card(
                                dc,
                                card,
                                i,
                                dpi,
                                selected,
                                THEME_HOT.get() == Some(i),
                                THEME_DEL_HOT.get() == Some(i),
                            );
                        }
                        if area.max > 0 {
                            let thumb = theme_thumb(&area);
                            let side = px(if THEME_SCROLL_HOT.get() { 6 } else { 4 });
                            let center = (thumb.left + thumb.right) / 2;
                            rounded_fill(
                                dc,
                                RECT {
                                    left: center - side / 2,
                                    right: center + (side + 1) / 2,
                                    ..thumb
                                },
                                mix(
                                    p.line,
                                    p.muted,
                                    if THEME_SCROLL_HOT.get() { 0.8 } else { 0.48 },
                                ),
                                side,
                            );
                        }
                    }
                }
                4 => {
                    let hover = HOVER_CFG.with_borrow(|h| h.clone());
                    let tip_on = TOOLTIP_CFG.with_borrow(|t| t.enabled);
                    line(164, 34, "放大幅度", BODY, p.text);
                    label(
                        dc,
                        RECT {
                            left: left + px(278),
                            top: px(164),
                            right,
                            bottom: px(198),
                        },
                        &format!("{:.0} %", hover.grow * 100.0),
                        px(BODY),
                        p.text,
                        false,
                    );
                    line(210, 34, "抬升距离", BODY, p.text);
                    label(
                        dc,
                        RECT {
                            left: left + px(278),
                            top: px(210),
                            right,
                            bottom: px(244),
                        },
                        &format!("{:.0} DIP", hover.lift),
                        px(BODY),
                        p.text,
                        false,
                    );
                    line(
                        322,
                        26,
                        "切换预设会重置数值；「自定义」时用 − / + 精调。",
                        SMALL,
                        p.muted,
                    );
                    line(
                        354,
                        26,
                        &format!(
                            "进入 {} ms  ·  退出 {} ms  ·  名称提示：{}",
                            hover.enter_ms,
                            hover.exit_ms,
                            if tip_on { "开" } else { "关" }
                        ),
                        SMALL,
                        p.muted,
                    );
                    line(
                        386,
                        26,
                        "放大与抬升会按图标间距限制，避免相邻图标重叠。",
                        SMALL,
                        p.muted,
                    );
                }
                5 => {
                    let pl = PLACE_CFG.with_borrow(|p| p.clone());
                    line(400, 34, "屏幕边缘距离", BODY, p.text);
                    label(
                        dc,
                        RECT {
                            left: left + px(278),
                            top: px(400),
                            right,
                            bottom: px(434),
                        },
                        &format!("{} DIP", pl.edge_margin),
                        px(BODY),
                        p.text,
                        false,
                    );
                    line(
                        440,
                        26,
                        "拖动 Dock 时会吸附到屏幕中心或边缘；按 Alt 临时禁用吸附。",
                        SMALL,
                        p.muted,
                    );
                    line(
                        470,
                        26,
                        "边缘距离用于位置预设；所有定位始终保留 4 DIP 安全边距。",
                        SMALL,
                        p.muted,
                    );
                    let snap = if pl.snap {
                        "智能吸附已启用"
                    } else {
                        "智能吸附已关闭"
                    };
                    let mon = pl
                        .monitor
                        .rsplit('\\')
                        .next()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("自动");
                    line(
                        500,
                        26,
                        &format!("{snap}  ·  目标显示器：{mon}  ·  位置锁定由下方操作管理"),
                        SMALL,
                        p.muted,
                    );
                }
                _ => {
                    line(88, 24, "界面主题", BODY, p.text);
                    line(172, 28, "启动", HEADING, p.text);
                    line(364, 28, "Dock 行为", HEADING, p.text);
                    line(552, 28, "配置目录", HEADING, p.text);
                    DIRECTORY.with_borrow(|dir| {
                        label(
                            dc,
                            RECT {
                                left,
                                top: px(580),
                                right: right - px(144),
                                bottom: px(616),
                            },
                            dir,
                            px(SMALL),
                            p.muted,
                            false,
                        );
                    });
                }
            }
            if SAVE_ERROR.get() {
                let theme_extra = if page == 1 {
                    theme_area(h).map_or(0, |area| (area.bottom - px(THEME_BOTTOM)).max(0))
                } else {
                    0
                };
                line(
                    if page == 1 || page == 2 {
                        596 + theme_extra
                    } else {
                        540
                    },
                    24,
                    "保存失败，请检查配置目录权限",
                    SMALL,
                    p.error,
                );
            }
            let _ = SetViewportOrgEx(dc, 0, 0, None);
            let _ = BitBlt(target, 0, 0, width, height, Some(memdc), 0, 0, SRCCOPY);
            SelectObject(memdc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memdc);
            let _ = EndPaint(h, &ps);
        }
        WM_DROPFILES => {
            let dock = engine_window();
            if PAGE.get() != 0 || !IsWindow(Some(dock)).as_bool() {
                DragFinish(HDROP(w.0 as *mut c_void));
            } else {
                // The Dock consumes the HDROP and persists the entire batch.
                SendMessageW(dock, WM_DROPFILES, Some(w), Some(l));
            }
        }
        WM_COMMAND => {
            let id = w.0 & 65535;
            if let Some(page) = NAV.iter().position(|v| *v == id) {
                if PAGE.get() != page {
                    PAGE.set(page);
                    widgets::page(page == 3);
                    update_page(h);
                }
            } else if matches!(id, MINIMIZE | MAXIMIZE | CLOSE) {
                let action = match id {
                    MINIMIZE => SW_MINIMIZE,
                    MAXIMIZE if IsZoomed(h).as_bool() => SW_RESTORE,
                    MAXIMIZE => SW_MAXIMIZE,
                    _ => SW_HIDE,
                };
                if action == SW_HIDE || action == SW_MINIMIZE {
                    widgets::page(false)
                }
                let _ = ShowWindow(h, action);
            } else if id == FILL || id == EDGE {
                use windows::Win32::UI::Controls::Dialogs::*;
                let mut custom = [COLORREF(0); 16];
                let mut dialog = CHOOSECOLORW {
                    lStructSize: size_of::<CHOOSECOLORW>() as u32,
                    hwndOwner: h,
                    rgbResult: COLORREF(if id == FILL {
                        STYLE.get().fill
                    } else {
                        STYLE.get().edge
                    }),
                    lpCustColors: custom.as_mut_ptr(),
                    Flags: CC_RGBINIT | CC_FULLOPEN,
                    ..Default::default()
                };
                if ChooseColorW(&mut dialog).as_bool() {
                    command(id, dialog.rgbResult.0 as i32);
                }
            } else if !slider(id) && controls().iter().any(|v| v.0 == id) {
                command(id, 0);
            }
        }
        WM_SHOWWINDOW if w.0 == 0 => widgets::page(false),
        WM_CLOSE => {
            widgets::page(false);
            let _ = ShowWindow(h, SW_HIDE);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
