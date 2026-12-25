use super::*;
use windows::Win32::Graphics::Gdi::*;
// Keep native menu metrics and system colors. Only the icon bitmaps are supplied.
pub(super) unsafe fn icons(menu: HMENU, dpi: u32, locked: bool) -> Vec<HBITMAP> {
    let mut icons = Vec::new();
    let side = manager::scale(20, dpi.max(96));
    let dc = CreateCompatibleDC(None);
    if dc.is_invalid() {
        return icons;
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = side;
    info.bmiHeader.biHeight = -side;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let ink = GetSysColor(COLOR_MENUTEXT);
    for i in 0..GetMenuItemCount(Some(menu)) {
        let id = GetMenuItemID(menu, i);
        let glyph = match id as usize {
            SETTINGS => "\u{e713}",
            MENU_LOCK if locked => "\u{e785}",
            MENU_LOCK => "\u{e72e}",
            MENU_DESKTOP_ICONS => "\u{e7f4}",
            MENU_EXIT => "\u{e8bb}",
            _ if (1600..=1607).contains(&(id as usize)) => continue,
            _ if !GetSubMenu(menu, i).is_invalid() => "\u{e790}",
            _ if id == u32::MAX => continue,
            _ => "\u{e74d}",
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            continue;
        };
        let old = SelectObject(dc, bmp.into());
        std::ptr::write_bytes(bits.cast::<u32>(), 0, (side * side) as usize);
        manager::label(
            dc,
            RECT {
                right: side,
                bottom: side,
                ..Default::default()
            },
            glyph,
            manager::scale(15, dpi),
            0xffffff,
            true,
        );
        let _ = GdiFlush();
        SelectObject(dc, old);
        for v in std::slice::from_raw_parts_mut(bits.cast::<u32>(), (side * side) as usize) {
            let a = (*v >> 8) & 255;
            *v = (a << 24) | (theme::mix(0, ink, a as f32 / 255.).swap_bytes() >> 8);
        }
        let item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_BITMAP,
            hbmpItem: bmp,
            ..Default::default()
        };
        let _ = SetMenuItemInfoW(menu, i as u32, true, &item);
        icons.push(bmp);
    }
    let _ = DeleteDC(dc);
    icons
}
