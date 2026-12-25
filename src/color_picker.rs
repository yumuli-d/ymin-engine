//! Small native HSV colour picker used by the sound-wave palette editor.
//! It is fully self-drawn (DIB gradients + GDI) and contains no extra runtime.
use super::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE};
use windows::core::w;

thread_local! {
    static PICKER: std::cell::Cell<*mut Picker> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

struct Picker {
    hwnd: HWND,
    rgb: (u8, u8, u8),
    h: f32,
    s: f32,
    v: f32,
    alpha: u8,
    drag: u8,
    updating: bool,
    hex: HWND,
    edits: [HWND; 4],
    result: Option<(u32, u8)>,
}

fn sc(v: i32, dpi: i32) -> i32 {
    v * dpi / 96
}
fn boxed(x: i32, y: i32, w: i32, h: i32, dpi: i32) -> RECT {
    RECT {
        left: sc(x, dpi),
        top: sc(y, dpi),
        right: sc(x + w, dpi),
        bottom: sc(y + h, dpi),
    }
}
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let hp = h / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let f = |q: f32| ((q + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    (f(r1), f(g1), f(b1))
}
fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let mut h = if d <= 1e-6 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if h < 0.0 {
        h += 360.0;
    }
    let s = if mx <= 1e-6 { 0.0 } else { d / mx };
    (h, s, mx)
}
fn pack(rgb: (u8, u8, u8)) -> u32 {
    (rgb.0 as u32) | ((rgb.1 as u32) << 8) | ((rgb.2 as u32) << 16)
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    theme::mix(a, b, t)
}
fn get_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}
fn set_text(hwnd: HWND, text: &str) {
    unsafe {
        let w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = SetWindowTextW(hwnd, windows::core::PCWSTR(w.as_ptr()));
    }
}
unsafe fn sync_edits(st: &mut Picker) {
    if st.updating {
        return;
    }
    st.updating = true;
    let (r, g, b) = st.rgb;
    set_text(st.hex, &format!("#{:02X}{:02X}{:02X}", r, g, b));
    for (i, h) in st.edits.iter().enumerate() {
        let v = match i {
            0 => r,
            1 => g,
            2 => b,
            _ => st.alpha,
        };
        set_text(*h, &v.to_string());
    }
    st.updating = false;
}
unsafe fn sync_color_from_hsv(st: &mut Picker) {
    let (r, g, b) = hsv_to_rgb(st.h, st.s, st.v);
    st.rgb = (r, g, b);
    unsafe { sync_edits(st) };
}
fn blit_dib(hdc: HDC, left: i32, top: i32, w: i32, h: i32, pixels: &[u32]) {
    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        SetDIBitsToDevice(
            hdc,
            left,
            top,
            w as u32,
            h as u32,
            0,
            0,
            0,
            h as u32,
            pixels.as_ptr() as *const c_void,
            &bmi,
            DIB_RGB_COLORS,
        );
    }
}
fn checker(x: i32, y: i32) -> u32 {
    if ((x / 8) + (y / 8)) % 2 == 0 {
        0x00555555
    } else {
        0x00444444
    }
}
unsafe fn paint_picker(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let p = theme::colors();
    let mut cr = RECT::default();
    let _ = GetClientRect(hwnd, &mut cr);
    let bg = CreateSolidBrush(COLORREF(p.panel));
    FillRect(hdc, &cr, bg);
    let _ = DeleteObject(bg.into());
    let st = PICKER.with(|c| c.get());
    if st.is_null() {
        let _ = EndPaint(hwnd, &ps);
        return;
    }
    let st = &*st;
    let sv = boxed(24, 24, 240, 170, dpi);
    let hue = boxed(280, 24, 20, 170, dpi);
    let alpha = boxed(312, 24, 20, 170, dpi);
    let w = sv.right - sv.left;
    let h = sv.bottom - sv.top;
    // Saturation (x) / value (y) square for the current hue.
    let mut px = vec![0u32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let (r, g, b) = hsv_to_rgb(
                st.h,
                x as f32 / (w - 1).max(1) as f32,
                1.0 - y as f32 / (h - 1).max(1) as f32,
            );
            px[(y * w + x) as usize] =
                0xFF000000 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
        }
    }
    blit_dib(hdc, sv.left, sv.top, w, h, &px);
    // Hue bar.
    let hw = (hue.right - hue.left).max(1);
    let hh = (hue.bottom - hue.top).max(1);
    let mut hp = vec![0u32; (hw * hh) as usize];
    for y in 0..hh {
        let (r, g, b) = hsv_to_rgb(y as f32 / (hh - 1).max(1) as f32 * 360.0, 1.0, 1.0);
        let c = 0xFF000000 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
        for x in 0..hw {
            hp[(y * hw + x) as usize] = c;
        }
    }
    blit_dib(hdc, hue.left, hue.top, hw, hh, &hp);
    // Alpha bar (checker composited with the current colour).
    let aw = (alpha.right - alpha.left).max(1);
    let ah = (alpha.bottom - alpha.top).max(1);
    let mut ap = vec![0u32; (aw * ah) as usize];
    let rgb = pack(st.rgb);
    for y in 0..ah {
        let a = if ah <= 1 {
            1.0
        } else {
            1.0 - y as f32 / (ah - 1) as f32
        };
        for x in 0..aw {
            let c = blend(checker(x + alpha.left, y + alpha.top), rgb, a);
            ap[(y * aw + x) as usize] =
                0xFF000000 | ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff);
        }
    }
    blit_dib(hdc, alpha.left, alpha.top, aw, ah, &ap);
    // Preview swatch.
    let preview = boxed(24, 206, 240, 44, dpi);
    let shown = blend(p.panel, rgb, st.alpha as f32 / 255.0);
    manager::rounded_fill(hdc, preview, shown, sc(9, dpi));
    let label = |r: RECT, text: &str, color: u32, center: bool| {
        manager::label(hdc, r, text, sc(12, dpi), color, center);
    };
    label(boxed(24, 254, 48, 24, dpi), "HEX", p.text, false);
    label(boxed(24, 296, 18, 24, dpi), "R", p.text, false);
    label(boxed(96, 296, 18, 24, dpi), "G", p.text, false);
    label(boxed(168, 296, 18, 24, dpi), "B", p.text, false);
    label(boxed(240, 296, 18, 24, dpi), "A", p.text, false);
    label(
        boxed(24, 332, 450, 20, dpi),
        "点击色板与色相条取色，或直接编辑 HEX / RGB / A（0–255）",
        p.muted,
        false,
    );
    let marker = |x: i32, y: i32| {
        let pen = CreatePen(PS_SOLID, 2, COLORREF(0x00ffffff));
        if !pen.is_invalid() {
            let old = SelectObject(hdc, pen.into());
            let _ = Ellipse(hdc, x - 5, y - 5, x + 5, y + 5);
            SelectObject(hdc, old);
            let _ = DeleteObject(pen.into());
        }
    };
    marker(
        sv.left + (st.s * (w - 1) as f32).round() as i32,
        sv.top + ((1.0 - st.v) * (h - 1) as f32).round() as i32,
    );
    marker(
        (hue.left + hue.right) / 2,
        hue.top + (st.h / 360.0 * (hh - 1) as f32).round() as i32,
    );
    marker(
        (alpha.left + alpha.right) / 2,
        alpha.top + ((1.0 - st.alpha as f32 / 255.0) * (ah - 1) as f32).round() as i32,
    );
    let _ = EndPaint(hwnd, &ps);
}
unsafe extern "system" fn picker_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            unsafe { paint_picker(hwnd) };
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let x = (lparam.0 & 0xffff) as i32 * 96 / dpi;
            let y = ((lparam.0 >> 16) & 0xffff) as i32 * 96 / dpi;
            let st = PICKER.with(|c| c.get());
            if !st.is_null() {
                let st = &mut *st;
                let hit = if (24..264).contains(&x) && (24..194).contains(&y) {
                    1
                } else if (280..300).contains(&x) && (24..194).contains(&y) {
                    2
                } else if (312..332).contains(&x) && (24..194).contains(&y) {
                    3
                } else {
                    0
                };
                st.drag = hit;
                if hit != 0 {
                    let _ = SetCapture(hwnd);
                }
            }
            picker_proc(hwnd, WM_MOUSEMOVE, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let st = PICKER.with(|c| c.get());
            if !st.is_null() {
                let st = &mut *st;
                if st.drag != 0 {
                    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                    let x = (lparam.0 & 0xffff) as i32 * 96 / dpi;
                    let y = ((lparam.0 >> 16) & 0xffff) as i32 * 96 / dpi;
                    match st.drag {
                        1 => {
                            st.s = ((x - 24) as f32 / 240.0).clamp(0.0, 1.0);
                            st.v = (1.0 - (y - 24) as f32 / 170.0).clamp(0.0, 1.0);
                            unsafe { sync_color_from_hsv(st) };
                        }
                        2 => {
                            st.h = ((y - 24) as f32 / 170.0 * 360.0).clamp(0.0, 359.999);
                            unsafe { sync_color_from_hsv(st) };
                        }
                        _ => {
                            st.alpha = ((1.0 - (y - 24) as f32 / 170.0) * 255.0)
                                .clamp(0.0, 255.0)
                                .round() as u8;
                            unsafe { sync_edits(st) };
                        }
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let st = PICKER.with(|c| c.get());
            if !st.is_null() {
                (*st).drag = 0;
            }
            let _ = ReleaseCapture();
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 as u32) & 0xffff;
            let st = PICKER.with(|c| c.get());
            if st.is_null() {
                return LRESULT(0);
            }
            if id == 100 {
                let st = &mut *st;
                st.result = Some((pack(st.rgb), st.alpha));
                let _ = DestroyWindow(hwnd);
            } else if id == 101 {
                let _ = DestroyWindow(hwnd);
            } else if id >= 110 && id <= 114 {
                let edit = HWND(lparam.0 as *mut c_void);
                let st = &mut *st;
                if st.updating {
                    return LRESULT(0);
                }
                let text = get_text(edit).trim().to_string();
                let mut changed = false;
                if id == 110 {
                    if let Some(rgb) = parse_hex(&text) {
                        st.rgb = rgb;
                        let (h, s, v) = rgb_to_hsv(rgb.0, rgb.1, rgb.2);
                        st.h = h;
                        st.s = s;
                        st.v = v;
                        changed = true;
                    }
                } else {
                    if let Ok(v) = text.parse::<u32>() {
                        if v <= 255 {
                            let v = v as u8;
                            match id {
                                111 => st.rgb.0 = v,
                                112 => st.rgb.1 = v,
                                113 => st.rgb.2 = v,
                                _ => st.alpha = v,
                            }
                            if id != 114 {
                                let (h, s, v) = rgb_to_hsv(st.rgb.0, st.rgb.1, st.rgb.2);
                                st.h = h;
                                st.s = s;
                                st.v = v;
                            }
                            changed = true;
                        }
                    }
                }
                if changed {
                    st.updating = true;
                    let (r, g, b) = st.rgb;
                    if id != 110 {
                        let w: Vec<u16> = format!("#{:02X}{:02X}{:02X}", r, g, b)
                            .encode_utf16()
                            .chain(std::iter::once(0))
                            .collect();
                        let _ = SetWindowTextW(st.hex, windows::core::PCWSTR(w.as_ptr()));
                    }
                    for (i, h) in st.edits.iter().enumerate() {
                        if *h != edit {
                            let val = match i {
                                0 => r,
                                1 => g,
                                2 => b,
                                _ => st.alpha,
                            };
                            set_text(*h, &val.to_string());
                        }
                    }
                    st.updating = false;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}
fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
    let s = text.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
unsafe fn make_edit(parent: HWND, x: i32, y: i32, w: i32, h: i32, dpi: i32, id: usize) -> HWND {
    let instance = GetModuleHandleW(None).unwrap_or_default();
    let r = boxed(x, y, w, h, dpi);
    CreateWindowExW(
        WS_EX_CLIENTEDGE,
        w!("EDIT"),
        w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x0080),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        Some(parent),
        Some(HMENU(id as *mut c_void)),
        Some(instance.into()),
        None,
    )
    .unwrap_or_default()
}
unsafe fn make_button(
    parent: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: i32,
    id: usize,
    text: PCWSTR,
    style: u32,
) -> HWND {
    let instance = GetModuleHandleW(None).unwrap_or_default();
    let r = boxed(x, y, w, h, dpi);
    CreateWindowExW(
        WINDOW_EX_STYLE(0),
        w!("BUTTON"),
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(style),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        Some(parent),
        Some(HMENU(id as *mut c_void)),
        Some(instance.into()),
        None,
    )
    .unwrap_or_default()
}
pub(super) unsafe fn pick_color(owner: HWND, color: u32, alpha_percent: u32) -> Option<(u32, u8)> {
    let rgb = (color as u8, (color >> 8) as u8, (color >> 16) as u8);
    let (h, s, v) = rgb_to_hsv(rgb.0, rgb.1, rgb.2);
    let dpi = GetDpiForWindow(owner).max(96) as i32;
    let instance = GetModuleHandleW(None).unwrap_or_default();
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(picker_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance.into(),
        hIcon: Default::default(),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: Default::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: w!("YminEngineColorPicker"),
    };
    let _ = RegisterClassW(&wc);
    let win_w = sc(500, dpi);
    let win_h = sc(440, dpi);
    let mut ow = RECT::default();
    let _ = GetWindowRect(owner, &mut ow);
    let x = ow.left + ((ow.right - ow.left) - win_w).max(0) / 2;
    let y = ow.top + ((ow.bottom - ow.top) - win_h).max(0) / 2;
    let boxed_state = Box::new(Picker {
        hwnd: HWND::default(),
        rgb,
        h,
        s,
        v,
        alpha: (alpha_percent.clamp(0, 100) as f32 / 100.0 * 255.0).round() as u8,
        drag: 0,
        updating: false,
        hex: HWND::default(),
        edits: [HWND::default(); 4],
        result: None,
    });
    let raw = Box::into_raw(boxed_state);
    PICKER.with(|c| c.set(raw));
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        w!("YminEngineColorPicker"),
        w!("选择颜色"),
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        x,
        y,
        win_w,
        win_h,
        Some(owner),
        None,
        Some(instance.into()),
        None,
    )
    .unwrap_or_default();
    if hwnd.0.is_null() {
        PICKER.with(|c| c.set(std::ptr::null_mut()));
        drop(Box::from_raw(raw));
        return None;
    }
    (*raw).hwnd = hwnd;
    let st = &mut *raw;
    st.hex = make_edit(hwnd, 76, 254, 132, 26, dpi, 110);
    st.edits[0] = make_edit(hwnd, 44, 294, 44, 26, dpi, 111);
    st.edits[1] = make_edit(hwnd, 116, 294, 44, 26, dpi, 112);
    st.edits[2] = make_edit(hwnd, 188, 294, 44, 26, dpi, 113);
    st.edits[3] = make_edit(hwnd, 260, 294, 44, 26, dpi, 114);
    sync_edits(st);
    make_button(hwnd, 306, 360, 82, 30, dpi, 101, w!("取消"), 0);
    make_button(hwnd, 394, 360, 82, 30, dpi, 100, w!("确定"), 1);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(st.hex));
    let _ = InvalidateRect(Some(hwnd), None, false);
    let _ = UpdateWindow(hwnd);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE.0 as usize {
            let _ = DestroyWindow(hwnd);
            continue;
        }
        if !IsDialogMessageW(hwnd, &mut msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let st = Box::from_raw(raw);
    PICKER.with(|c| c.set(std::ptr::null_mut()));
    if st.result.is_some() { st.result } else { None }
}
