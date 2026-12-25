#![allow(unsafe_op_in_unsafe_fn)]

use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ROUNDED_RECT,
    D2D1CreateDevice, ID2D1DeviceContext, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGIOutput, IDXGISurface,
    IDXGISwapChain1,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FileOpenDialog, IFileOpenDialog,
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, SIGDN_FILESYSPATH,
    Shell_NotifyIconW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, SetWindowPos,
    TranslateMessage,
};
use windows::core::{Interface, PCWSTR};

#[path = "audio.rs"]
mod audio;
#[path = "color_picker.rs"]
mod color_picker;
#[path = "config.rs"]
mod config;
#[path = "manager.rs"]
mod manager;
#[path = "menu.rs"]
mod menu;
#[path = "dock_placement.rs"]
mod placement;
#[path = "running.rs"]
mod running;
#[path = "theme.rs"]
mod theme;
#[path = "widgets.rs"]
mod widgets;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, FOS_NODEREFERENCELINKS, HDROP,
};
const SETTINGS: usize = 1000;
const DOCK: usize = 510;
const ENABLE: usize = 513;
thread_local! {static DOCK_STATE:std::cell::Cell<(bool,bool)>=const{std::cell::Cell::new((true,false))};}
fn dock_enabled() -> bool {
    DOCK_STATE.get().0
}
fn dock_visible() -> bool {
    let (enabled, hidden) = DOCK_STATE.get();
    enabled && !hidden
}
unsafe fn toggle_dock(state: &mut AppState, command: usize) {
    let old = DOCK_STATE.get();
    let (enabled, hidden) = old;
    let next = if command == ENABLE {
        (!enabled, false)
    } else if !enabled {
        (true, false)
    } else {
        (true, !hidden)
    };
    DOCK_STATE.set(next);
    if dock_visible() {
        if dock_window().is_invalid()
            && let Err(e) = start_dock(state)
        {
            stop_dock(state);
            DOCK_STATE.set(old);
            show_error(&format!("Dock 初始化失败 {e}"));
            return;
        }
    } else {
        stop_dock(state)
    }
    if config::save(state).is_err() {
        manager::set_save_error()
    }
    manager::preview_changed();
}
const TOGGLE_STARTUP: usize = 1010;
const TOGGLE_HIDE_ON_START: usize = 1011;
const WINDOW_WIDTH: i32 = 1080;
const WINDOW_HEIGHT: i32 = 114;
const BASE_TOP: f32 = 46.0;
const BASE_BOTTOM: f32 = 106.0;
#[derive(Clone, Copy)]
struct DockMetrics {
    icon: f32,
    gap: f32,
    padding: f32,
}
thread_local! {
    static DOCK_METRICS: std::cell::Cell<DockMetrics> = const {
        std::cell::Cell::new(DockMetrics {
            icon: 40.0,
            gap: 20.0,
            padding: 12.0,
        })
    };
}
fn metrics() -> DockMetrics {
    DOCK_METRICS.with(|m| m.get())
}
fn padding() -> f32 {
    metrics().padding
}

const TRAY_CALLBACK: u32 = WM_APP + 21;
const TIMER_ID: usize = 1;
const MENU_ADD: usize = 1001;
const MENU_LOCK: usize = 1002;
const MENU_DESKTOP_ICONS: usize = 1004;
const MENU_EXIT: usize = 1003;
const MENU_REMOVE_BASE: usize = 2000;
const WM_MOUSELEAVE_LOCAL: u32 = 0x02A3;
#[cfg(not(target_env = "msvc"))]
const EMBEDDED_ICO: &[u8] = include_bytes!("../assets/icons/ymin-dock.ico");

static DOCK_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DockItem {
    name: String,
    target: String,
    #[serde(default)]
    icon: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Preferences {
    #[serde(default)]
    schema_version: u32,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    position: Option<[f32; 2]>,
    #[serde(default = "hide_icons_default")]
    hide_icons_on_start: bool,
    #[serde(default)]
    style: theme::Style,
    #[serde(default)]
    hover: HoverConfig,
    #[serde(default)]
    tooltip: TooltipConfig,
    #[serde(default)]
    placement: Option<DockPlacement>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
enum HoverPreset {
    Off,
    GrowOnly,
    #[default]
    Light,
    Strong,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct HoverConfig {
    preset: HoverPreset,
    grow: f32,
    lift: f32,
    enter_ms: u32,
    exit_ms: u32,
}

impl Default for HoverConfig {
    fn default() -> Self {
        Self {
            preset: HoverPreset::Light,
            grow: 0.15,
            lift: 6.0,
            enter_ms: 150,
            exit_ms: 200,
        }
    }
}

impl HoverConfig {
    fn preset_values(preset: HoverPreset) -> Option<(f32, f32)> {
        match preset {
            HoverPreset::Off => Some((0.0, 0.0)),
            HoverPreset::GrowOnly => Some((0.15, 0.0)),
            HoverPreset::Light => Some((0.15, 6.0)),
            HoverPreset::Strong => Some((0.25, 12.0)),
            HoverPreset::Custom => None,
        }
    }

    fn set_preset(&mut self, preset: HoverPreset) {
        if let Some((grow, lift)) = Self::preset_values(preset) {
            self.preset = preset;
            self.grow = grow;
            self.lift = lift;
        } else {
            self.preset = HoverPreset::Custom;
        }
    }

    fn validate(&mut self) {
        if let Some((grow, lift)) = Self::preset_values(self.preset) {
            self.grow = grow;
            self.lift = lift;
        }
        self.grow = if self.grow.is_finite() {
            self.grow.clamp(0.0, 0.35)
        } else {
            0.15
        };
        self.lift = if self.lift.is_finite() {
            self.lift.clamp(0.0, 16.0)
        } else {
            6.0
        };
        self.enter_ms = self.enter_ms.clamp(20, 1000);
        self.exit_ms = self.exit_ms.clamp(20, 1500);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct TooltipConfig {
    enabled: bool,
    delay_ms: u32,
    max_width: i32,
}

impl Default for TooltipConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            delay_ms: 180,
            max_width: 360,
        }
    }
}

impl TooltipConfig {
    fn validate(&mut self) {
        self.delay_ms = self.delay_ms.min(2000);
        self.max_width = self.max_width.clamp(120, 800);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum HorizontalAnchor {
    Left,
    Center,
    Right,
    Free,
}

impl Default for HorizontalAnchor {
    fn default() -> Self {
        Self::Center
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum VerticalAnchor {
    Top,
    Center,
    Bottom,
    Free,
}

impl Default for VerticalAnchor {
    fn default() -> Self {
        Self::Bottom
    }
}

/// Durable dock placement. Anchored axes are resolved against the target
/// monitor's rcWork; `free_x` / `free_y` are the visible-base top-left in DIP
/// screen coordinates used by the free axes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct DockPlacement {
    monitor: String,
    horizontal: HorizontalAnchor,
    vertical: VerticalAnchor,
    offset_x: i32,
    offset_y: i32,
    edge_margin: i32,
    snap: bool,
    free_x: f32,
    free_y: f32,
}

impl Default for DockPlacement {
    fn default() -> Self {
        Self {
            monitor: String::new(),
            horizontal: HorizontalAnchor::Center,
            vertical: VerticalAnchor::Bottom,
            offset_x: 0,
            offset_y: 0,
            edge_margin: 12,
            snap: true,
            free_x: 0.0,
            free_y: 0.0,
        }
    }
}

impl DockPlacement {
    fn validate(&mut self) {
        self.offset_x = self.offset_x.clamp(-4000, 4000);
        self.offset_y = self.offset_y.clamp(-4000, 4000);
        self.edge_margin = self.edge_margin.clamp(0, 120);
        if !self.free_x.is_finite() || !self.free_y.is_finite() {
            self.free_x = 0.0;
            self.free_y = 0.0;
        }
    }
}

fn hide_icons_default() -> bool {
    true
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            locked: false,
            position: None,
            hide_icons_on_start: hide_icons_default(),
            style: Default::default(),
            hover: HoverConfig::default(),
            tooltip: TooltipConfig::default(),
            placement: None,
            schema_version: 2,
        }
    }
}

thread_local! {static DEVICE:std::cell::RefCell<Option<windows::Win32::Graphics::Direct3D11::ID3D11Device>>=const{std::cell::RefCell::new(None)};}
thread_local! {static D2D:std::cell::RefCell<Option<windows::Win32::Graphics::Direct2D::ID2D1Device>>=const{std::cell::RefCell::new(None)};}
thread_local! {static FONT_FACTORY:std::cell::RefCell<Option<IDWriteFactory>>=const{std::cell::RefCell::new(None)};}
fn release_devices() {
    FONT_FACTORY.with_borrow_mut(|v| *v = None);
    D2D.with_borrow_mut(|v| *v = None);
    DEVICE.with_borrow_mut(|v| *v = None);
}
struct Renderer {
    write_factory: IDWriteFactory,
    gradient_cache: std::cell::RefCell<
        Option<(
            D2D_RECT_F,
            windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush,
        )>,
    >,
    scale: f32,
    icons: std::cell::RefCell<
        std::collections::HashMap<String, Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1>>,
    >,
    swap_chain: IDXGISwapChain1,
    context: ID2D1DeviceContext,
    _composition: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    background: ID2D1SolidColorBrush,
    hover_shadow: ID2D1SolidColorBrush,
    hover_card: ID2D1SolidColorBrush,
    hover_outline: ID2D1SolidColorBrush,
    palette: Vec<ID2D1SolidColorBrush>,
    white: ID2D1SolidColorBrush,
    caption: ID2D1SolidColorBrush,
    label_format: IDWriteTextFormat,
    tile_format: IDWriteTextFormat,
}

impl Renderer {
    unsafe fn bind_target(
        context: &ID2D1DeviceContext,
        swap_chain: &IDXGISwapChain1,
        dpi: f32,
    ) -> windows::core::Result<()> {
        let surface: IDXGISurface = swap_chain.GetBuffer(0)?;
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let bitmap = context.CreateBitmapFromDxgiSurface(&surface, Some(&properties))?;
        context.SetTarget(&bitmap);
        context.SetDpi(dpi, dpi);
        context.SetTextAntialiasMode(
            windows::Win32::Graphics::Direct2D::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
        );

        Ok(())
    }
    unsafe fn resize(&mut self, width: i32, height: i32, dpi: u32) -> windows::core::Result<()> {
        let scale = dpi as f32 / 96.;
        self.context
            .SetTarget(None::<&windows::Win32::Graphics::Direct2D::ID2D1Image>);
        self.swap_chain.ResizeBuffers(
            0,
            (width as f32 * scale).round() as u32,
            (height as f32 * scale).round() as u32,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_SWAP_CHAIN_FLAG(0),
        )?;
        Self::bind_target(&self.context, &self.swap_chain, dpi as f32)?;
        self.scale = scale;
        Ok(())
    }
    unsafe fn sized(hwnd: HWND, width: i32, height: i32) -> windows::core::Result<Self> {
        let mut d3d_device;
        let mut d3d_context = None;
        let create_device = |driver,
                             device: &mut Option<
            windows::Win32::Graphics::Direct3D11::ID3D11Device,
        >,
                             context: &mut Option<
            windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
        >| unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HINSTANCE::default().into(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(device),
                None,
                Some(context),
            )
        };

        d3d_device = DEVICE.with_borrow(Clone::clone);
        if d3d_device.is_none()
            && create_device(D3D_DRIVER_TYPE_HARDWARE, &mut d3d_device, &mut d3d_context).is_err()
        {
            create_device(D3D_DRIVER_TYPE_WARP, &mut d3d_device, &mut d3d_context)?;
        }
        let d3d_device = d3d_device.expect("D3D11CreateDevice returned no device");
        DEVICE.with(|cell| {
            cell.replace(Some(d3d_device.clone()));
        });
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let factory: IDXGIFactory2 =
            CreateDXGIFactory2::<IDXGIFactory2>(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        let scale = dpi / 96.;
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: (width as f32 * scale).round() as u32,
            Height: (height as f32 * scale).round() as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swap_chain = factory.CreateSwapChainForComposition(
            &d3d_device,
            &description,
            None::<&IDXGIOutput>,
        )?;

        let d2d_device = D2D.with(|cell| -> windows::core::Result<_> {
            if let Some(device) = cell.borrow().as_ref() {
                return Ok(device.clone());
            }
            let device = D2D1CreateDevice(&dxgi_device, None)?;
            cell.replace(Some(device.clone()));
            Ok(device)
        })?;
        let context = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        Self::bind_target(&context, &swap_chain, dpi)?;
        let composition: IDCompositionDevice =
            DCompositionCreateDevice::<_, IDCompositionDevice>(&dxgi_device)?;
        let target = composition.CreateTargetForHwnd(hwnd, false)?;
        let visual = composition.CreateVisual()?;
        visual.SetContent(&swap_chain)?;
        target.SetRoot(&visual)?;
        composition.Commit()?;

        let palette_colors = theme::dock_colors();
        let background = context.CreateSolidColorBrush(
            &theme::brush_color(
                palette_colors.bg,
                theme::STYLE.get().opacity.min(100) as f32 / 100.,
            ),
            None,
        )?;
        let white =
            context.CreateSolidColorBrush(&theme::brush_color(palette_colors.on, 1.0), None)?;
        let colors = [theme::brush_color(palette_colors.accent, 1.0)];
        let mut palette = Vec::with_capacity(colors.len());
        for color in colors {
            palette.push(context.CreateSolidColorBrush(&color, None)?);
        }

        let write_factory = FONT_FACTORY.with(|f| -> windows::core::Result<IDWriteFactory> {
            if let Some(factory) = f.borrow().as_ref() {
                return Ok(factory.clone());
            }
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            f.replace(Some(factory.clone()));
            Ok(factory)
        })?;
        let family = wide("Microsoft YaHei UI");
        let locale = wide("zh-CN");
        let label_format = write_factory.CreateTextFormat(
            PCWSTR(family.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            theme::SMALL as f32,
            PCWSTR(locale.as_ptr()),
        )?;
        label_format
            .SetWordWrapping(windows::Win32::Graphics::DirectWrite::DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let ellipsis = write_factory.CreateEllipsisTrimmingSign(&label_format)?;
        label_format.SetTrimming(
            &windows::Win32::Graphics::DirectWrite::DWRITE_TRIMMING {
                granularity:
                    windows::Win32::Graphics::DirectWrite::DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                ..Default::default()
            },
            &ellipsis,
        )?;
        label_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        label_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let tile_format = write_factory.CreateTextFormat(
            PCWSTR(family.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            theme::TILE as f32,
            PCWSTR(locale.as_ptr()),
        )?;
        tile_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        tile_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;

        let hover_shadow = context.CreateSolidColorBrush(
            &theme::brush_color(palette_colors.shadow, theme::SHADOW_TINT),
            None,
        )?;
        let hover_card =
            context.CreateSolidColorBrush(&theme::brush_color(palette_colors.text, 1.0), None)?;
        let hover_outline =
            context.CreateSolidColorBrush(&theme::brush_color(palette_colors.line, 1.0), None)?;
        let caption =
            context.CreateSolidColorBrush(&theme::brush_color(palette_colors.text, 1.0), None)?;
        Ok(Self {
            scale,
            icons: Default::default(),
            gradient_cache: Default::default(),
            swap_chain,
            context,
            _composition: composition,
            _target: target,
            _visual: visual,
            background,
            hover_shadow,
            hover_card,
            hover_outline,
            palette,
            caption,
            white,
            write_factory,
            label_format,
            tile_format,
        })
    }

    unsafe fn load_icon(
        &self,
        target: &str,
    ) -> Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1> {
        use windows::Win32::Graphics::Imaging::*;
        let icon = shell_app_icon(target, (60.0 * self.scale).ceil() as u32)?;
        let bitmap = (|| {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let bitmap = factory.CreateBitmapFromHICON(icon).ok()?;
            let converter = factory.CreateFormatConverter().ok()?;
            converter
                .Initialize(
                    &bitmap,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None::<&IWICPalette>,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;
            let mut width = 0;
            let mut height = 0;
            converter.GetSize(&mut width, &mut height).ok()?;
            if width > 0 && height > 0 && width <= 1024 && height <= 1024 {
                let mut pixels = vec![0; (width * height * 4) as usize];
                if converter
                    .CopyPixels(std::ptr::null(), width * 4, &mut pixels)
                    .is_ok()
                {
                    let mut left = width;
                    let mut right = 0;
                    let mut top = height;
                    let mut bottom = 0;
                    for (index, pixel) in pixels.chunks_exact(4).enumerate() {
                        if pixel[3] < 5 {
                            continue;
                        }
                        let x = index as u32 % width;
                        let y = index as u32 / width;
                        left = left.min(x);
                        right = right.max(x + 1);
                        top = top.min(y);
                        bottom = bottom.max(y + 1);
                    }
                    if right > left && bottom > top {
                        let pad = (width.max(height) / 32).max(1);
                        left = left.saturating_sub(pad);
                        top = top.saturating_sub(pad);
                        right = (right + pad).min(width);
                        bottom = (bottom + pad).min(height);
                        let crop = WICRect {
                            X: left as i32,
                            Y: top as i32,
                            Width: (right - left) as i32,
                            Height: (bottom - top) as i32,
                        };
                        if let Ok(clip) = factory.CreateBitmapClipper() {
                            if clip.Initialize(&converter, &crop).is_ok() {
                                return self.context.CreateBitmapFromWicBitmap(&clip, None).ok();
                            }
                        }
                    }
                }
            }
            self.context
                .CreateBitmapFromWicBitmap(&converter, None)
                .ok()
        })();
        let _ = DestroyIcon(icon);
        bitmap
    }

    unsafe fn gradient(
        &self,
        base: D2D_RECT_F,
    ) -> Option<windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush> {
        use windows::Win32::Graphics::Direct2D::*;
        let s = theme::STYLE.get();
        let p = theme::gradient(s)?;
        if let Some((rect, brush)) = self.gradient_cache.borrow().as_ref() {
            if *rect == base {
                return Some(brush.clone());
            }
        }
        let stops = std::array::from_fn::<_, 3, _>(|i| Common::D2D1_GRADIENT_STOP {
            position: i as f32 * 0.5,
            color: theme::brush_color(p.stops[i], s.opacity as f32 / 100.),
        });
        let target: ID2D1RenderTarget = self.context.cast().ok()?;
        let collection = target
            .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            .ok()?;
        let mut props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
        props.startPoint.X = base.left;
        props.startPoint.Y = base.top;
        props.endPoint = props.startPoint;
        if p.vertical {
            props.endPoint.Y = base.bottom;
        } else {
            props.endPoint.X = base.right;
        }
        let brush = target
            .CreateLinearGradientBrush(&props, None, &collection)
            .ok()?;
        self.gradient_cache.replace(Some((base, brush.clone())));
        Some(brush)
    }
    unsafe fn apply_theme(&self) {
        self.gradient_cache.replace(None);
        let p = theme::dock_colors();
        self.background.SetColor(&theme::brush_color(
            p.bg,
            theme::STYLE.get().opacity.min(100) as f32 / 100.,
        ));
        self.hover_outline.SetColor(&theme::brush_color(
            p.line,
            theme::preset(theme::STYLE.get()).map_or(1., |p| {
                if p.edge_alpha == 0 {
                    0.35
                } else {
                    p.edge_alpha as f32 / 100.
                }
            }),
        ));
        self.hover_card.SetColor(&theme::brush_color(p.text, 1.0));
        self.caption.SetColor(&theme::brush_color(p.text, 1.0));
        self.white.SetColor(&theme::brush_color(p.on, 1.0));
        self.hover_shadow
            .SetColor(&theme::brush_color(p.shadow, theme::SHADOW_TINT));
        if let Some(accent) = self.palette.first() {
            accent.SetColor(&theme::brush_color(p.accent, 1.0));
        }
    }

    unsafe fn draw(
        &self,
        items: &[DockItem],
        width: i32,
        hover_progress: &[f32],
        _hovered: Option<usize>,
        dragging: Option<(usize, f32)>,
        hover_cfg: &HoverConfig,
    ) -> windows::core::Result<()> {
        let mut icons = self.icons.borrow_mut();
        if icons.len() != items.len() || items.iter().any(|item| !icons.contains_key(&item.target))
        {
            icons.retain(|target, _| items.iter().any(|item| &item.target == target));
            for item in items {
                icons
                    .entry(item.target.clone())
                    .or_insert_with(|| self.load_icon(&item.target));
            }
        }
        self.context.BeginDraw();
        let transparent = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        self.context.Clear(Some(&transparent));
        let (slot_width, left) = item_layout(items.len(), width);
        let base = base_rect(items.len(), width);
        let base_left = base.left;
        let base_width = base.right - base.left;
        let dock_radius = theme::dock_radius(base.bottom - base.top);
        let dock = D2D1_ROUNDED_RECT {
            rect: base,
            radiusX: dock_radius,
            radiusY: dock_radius,
        };
        for offset in 1..=if theme::STYLE.get().shadow > 0 {
            theme::SHADOW_LAYERS
        } else {
            0
        } {
            let mut shade = dock;
            shade.rect.top += offset as f32 * theme::SHADOW_STEP;
            shade.rect.bottom += offset as f32 * theme::SHADOW_STEP;
            self.hover_shadow
                .SetOpacity(theme::STYLE.get().shadow as f32 / 100.);
            self.context
                .FillRoundedRectangle(&shade, &self.hover_shadow);
        }
        if let Some(brush) = self.gradient(base) {
            self.context.FillRoundedRectangle(&dock, &brush);
        } else {
            self.context.FillRoundedRectangle(&dock, &self.background);
        }
        self.hover_outline
            .SetOpacity(if theme::STYLE.get().border { 1. } else { 0. });
        self.context
            .DrawRoundedRectangle(&dock, &self.hover_outline, 1. / self.scale, None);

        self.caption.SetOpacity(1.);
        if items.is_empty() {
            let hint: Vec<u16> = "右键托盘图标添加应用".encode_utf16().collect();
            let rect = D2D_RECT_F {
                left: base_left + padding(),
                top: BASE_TOP,
                right: base_left + base_width - padding(),
                bottom: BASE_BOTTOM,
            };
            self.context.DrawText(
                &hint,
                &self.label_format,
                &rect,
                &self.caption,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        } else {
            let dragged_index = dragging.map(|(index, _)| index);
            for index in (0..items.len())
                .filter(|i| Some(*i) != dragged_index)
                .chain(dragged_index)
            {
                let item = &items[index];
                let center = dragging
                    .filter(|(i, _)| *i == index)
                    .map(|(_, x)| x)
                    .unwrap_or(left + slot_width * (index as f32 + 0.5));
                let t = hover_progress.get(index).copied().unwrap_or(0.0);
                let progress = 1.0 - (1.0 - t) * (1.0 - t);
                let align = |v: f32| {
                    if t == 0.0 || t == 1.0 {
                        (v * self.scale).round() / self.scale
                    } else {
                        v
                    }
                };
                let breathing = metrics().gap * 0.35;
                let base_icon = metrics().icon;
                // Never let the hover growth overlap the next stable slot.
                let max_grow = if base_icon > 1.0 {
                    ((slot_width - 1.0) / base_icon - 1.0).max(0.0)
                } else {
                    0.0
                };
                let grow = hover_cfg.grow.clamp(0.0, 0.35).min(max_grow);
                let lift = hover_cfg
                    .lift
                    .clamp(0.0, 16.0)
                    .min((base.top - 1.0).max(0.0));
                let tile_size = align(
                    base_icon.min((slot_width - breathing).max(6.0)) * (1.0 + grow * progress),
                )
                .max(1.0);
                let tile_top =
                    align((base.top + base.bottom) * 0.5 - tile_size * 0.5 - lift * progress);
                let tile_left = align(center - tile_size * 0.5);
                let tile = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: tile_left,
                        top: tile_top,
                        right: tile_left + tile_size,
                        bottom: tile_top + tile_size,
                    },
                    radiusX: theme::DOCK_TILE_RADIUS,
                    radiusY: theme::DOCK_TILE_RADIUS,
                };
                if running::active(&item.target) && progress < 0.15 {
                    self.hover_card.SetOpacity(1. - progress / 0.15);
                    self.context.FillEllipse(
                        &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                            point: {
                                let mut e =
                                    windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE::default();
                                e.point.X = center;
                                e.point.Y = BASE_BOTTOM - 5.;
                                e.point
                            },
                            radiusX: theme::DOCK_DOT_RADIUS,
                            radiusY: theme::DOCK_DOT_RADIUS,
                        },
                        &self.hover_card,
                    );
                }
                if let Some(Some(icon)) = icons.get(&item.target) {
                    let size = icon.GetPixelSize();
                    let factor = tile_size / size.width.max(size.height).max(1) as f32;
                    let w = size.width as f32 * factor;
                    let h = size.height as f32 * factor;
                    let x = align(center - w / 2.);
                    let y = align(tile_top + (tile_size - h) / 2.);
                    let rect = D2D_RECT_F {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    };
                    self.context.DrawBitmap(icon, Some(&rect), 1.0, windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
                } else {
                    self.context
                        .FillRoundedRectangle(&tile, &self.palette[index % self.palette.len()]);

                    let initial = item.name.chars().next().unwrap_or('•');
                    let mut glyph_buffer = [0u16; 2];
                    let glyph: Vec<u16> = initial.encode_utf16(&mut glyph_buffer).to_vec();
                    let glyph_rect = D2D_RECT_F {
                        left: center - tile_size * 0.5,
                        top: tile_top,
                        right: center + tile_size * 0.5,
                        bottom: tile_top + tile_size,
                    };
                    self.context.DrawText(
                        &glyph,
                        &self.tile_format,
                        &glyph_rect,
                        &self.white,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        }
        self.context.EndDraw(None, None)?;
        self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()
    }
}

struct AppState {
    hooks: Option<(HWINEVENTHOOK, HWINEVENTHOOK)>,
    items: Vec<DockItem>,
    preferences: Preferences,
    config_dir: PathBuf,
    renderer: Option<Renderer>,
    menu_owner: HWND,
    tray_icon: windows::Win32::UI::WindowsAndMessaging::HICON,
    owns_tray_icon: bool,
    width: i32,
    mouse_down: bool,
    drag_from_base: bool,
    drag_cursor: Option<f32>,
    dragged: bool,
    tracking_mouse: bool,
    down_point: POINT,
    window_start: POINT,
    pressed_item: Option<usize>,
    previous_click: Option<usize>,
    double_click: bool,
    hover_item: Option<usize>,
    hover_progress: Vec<f32>,
    last_frame: std::time::Instant,
    dirty: bool,
    snap_h: bool,
    snap_v: bool,
}

impl AppState {
    unsafe fn request_frame(&mut self, hwnd: HWND) {
        if !self.dirty && !hwnd.is_invalid() && self.renderer.is_some() {
            self.dirty = true;
            self.last_frame = std::time::Instant::now();
            SetTimer(Some(hwnd), TIMER_ID, 16, None);
        }
    }
}

fn set_metrics_from_style(style: theme::Style) {
    DOCK_METRICS.with(|c| {
        c.set(DockMetrics {
            icon: style.icon as f32,
            gap: style.gap as f32,
            padding: style.padding as f32,
        })
    });
}

/// Migrate the old window-centre position to an explicit free placement while
/// preserving it. Configs without a position get the new bottom-centre default.
unsafe fn normalize_preferences(p: &mut Preferences, count: usize) {
    p.hover.validate();
    p.tooltip.validate();
    if p.placement.is_none() {
        let mut pl = DockPlacement::default();
        if let Some(pos) = p.position {
            let old_scale = GetDpiForSystem().max(96) as f32 / 96.0;
            let old_base = base_rect(count, WINDOW_WIDTH);
            let old_left = pos[0] + old_base.left * old_scale;
            let old_top = pos[1] + old_base.top * old_scale;
            let primary = placement::monitor_details(placement::primary_monitor());
            let (width, m) = placement::compute_layout(
                count,
                &p.style,
                (primary.work.right - primary.work.left).max(1),
                primary.dpi,
            );
            DOCK_METRICS.with(|c| c.set(m));
            let new_base = base_rect(count, width);
            let new_scale = primary.dpi.max(48) as f32 / 96.0;
            pl.horizontal = HorizontalAnchor::Free;
            pl.vertical = VerticalAnchor::Free;
            // Preserve the visible base position across the migration, not
            // just the transparent window's top-left corner.
            pl.free_x = old_left / new_scale;
            pl.free_y = old_top / new_scale;
            let _ = new_base;
        }
        p.placement = Some(pl);
    }
    if let Some(pl) = &mut p.placement {
        pl.validate();
    }
}

/// Single positioning entry point: target monitor → work area/DPI → adaptive
/// width & metrics → anchor/free position → clamp → window rect.
unsafe fn relayout_dock(state: &mut AppState, hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    if state.preferences.placement.is_none() {
        state.preferences.placement = Some(DockPlacement::default());
    }
    let count = state.items.len();
    let style = state.preferences.style;
    let mut details = {
        let pl = state.preferences.placement.as_ref().unwrap();
        placement::monitor_details(placement::monitor_for(hwnd, pl))
    };
    if details.name.is_empty() {
        details = placement::monitor_details(placement::primary_monitor());
    }
    let work_width = (details.work.right - details.work.left).max(1);
    let (width, m) = placement::compute_layout(count, &style, work_width, details.dpi);
    state.width = width;
    DOCK_METRICS.with(|c| c.set(m));
    let base = base_rect(count, width);
    let (x, y) = {
        let pl = state.preferences.placement.as_mut().unwrap();
        if placement::find_monitor(&pl.monitor).is_none() {
            pl.monitor = details.name.clone();
        }
        placement::snap_to(pl, &details, base)
    };
    let scale = details.dpi as f32 / 96.0;
    let wp = ((width as f32) * scale).round().max(1.0) as i32;
    let hp = ((WINDOW_HEIGHT as f32) * scale).round().max(1.0) as i32;
    let _ = SetWindowPos(
        hwnd,
        None,
        x,
        y,
        wp,
        hp,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
    );
    if let Some(renderer) = &mut state.renderer {
        let _ = renderer.resize(width, WINDOW_HEIGHT, details.dpi);
    }
    {
        let pl = state.preferences.placement.as_mut().unwrap();
        if pl.horizontal == HorizontalAnchor::Free {
            pl.free_x = (x as f32 + base.left * scale) * 96.0 / details.dpi as f32;
        }
        if pl.vertical == VerticalAnchor::Free {
            pl.free_y = (y as f32 + base.top * scale) * 96.0 / details.dpi as f32;
        }
    }
    // Keep the legacy field roughly in sync so older builds still open nearby.
    state.preferences.position = Some([x as f32, y as f32]);
    state.request_frame(hwnd);
}

pub fn run() -> windows::core::Result<()> {
    unsafe {
        use windows::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
        };
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        use windows::Win32::Graphics::GdiPlus::{
            GdiplusShutdown, GdiplusStartup, GdiplusStartupInput,
        };
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let started = GdiplusStartup(&mut token, &input, std::ptr::null_mut()).0 == 0;
        let result = run_inner();
        if started {
            GdiplusShutdown(token);
        }
        CoUninitialize();
        result
    }
}

unsafe fn run_inner() -> windows::core::Result<()> {
    let class_name = wide("YminEngineWindow");
    let _instance_guard = windows::Win32::System::Threading::CreateMutexW(
        None,
        false,
        windows::core::w!("Local\\YminEngine"),
    )?;
    if windows::Win32::Foundation::GetLastError()
        == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
    {
        if let Ok(host) = FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null()) {
            let _ = PostMessageW(Some(host), WM_COMMAND, WPARAM(SETTINGS), LPARAM(0));
        }
        return Ok(());
    }
    if FindWindowW(windows::core::w!("YminDockNativeWindow"), PCWSTR::null()).is_ok() {
        show_error("Ymin Engine 或旧版已在运行。");
        return Ok(());
    }
    if FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null()).is_ok() {
        show_error("Ymin Engine 已在运行。请从系统托盘退出当前版本，再启动此文件。");
        return Ok(());
    }
    let config_dir = config_directory()?;
    migrate_startup()?;
    manager::set_directory(&config_dir);
    let (items, mut preferences) = config::load(&config_dir)?;
    theme::apply(preferences.style);
    set_metrics_from_style(preferences.style);
    normalize_preferences(&mut preferences, items.len());
    let (tray_icon, owns_tray_icon) = load_tray_icon();
    // A separate hidden top-level window takes foreground focus for modal UI.
    let menu_owner = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        windows::core::w!("STATIC"),
        windows::core::w!("Ymin Engine Menu"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        None,
        None,
        Some(GetModuleHandleW(None)?.into()),
        None,
    )?;
    let mut state = Box::new(AppState {
        hooks: None,
        menu_owner,
        items,
        preferences,
        config_dir,
        renderer: None,
        tray_icon,
        owns_tray_icon,
        width: WINDOW_WIDTH,
        mouse_down: false,
        drag_from_base: false,
        drag_cursor: None,
        dragged: false,
        tracking_mouse: false,
        down_point: POINT::default(),
        window_start: POINT::default(),
        pressed_item: None,
        previous_click: None,
        double_click: false,
        hover_item: None,
        hover_progress: Vec::new(),
        last_frame: std::time::Instant::now(),
        dirty: false,
        snap_h: false,
        snap_v: false,
    });

    let instance = GetModuleHandleW(None)?;
    let wndclass = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(window_proc),
        hInstance: HINSTANCE(instance.0),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    RegisterClassW(&wndclass);
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        PCWSTR(class_name.as_ptr()),
        windows::core::w!("Ymin Engine"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        None,
        None,
        Some(instance.into()),
        Some((&mut *state as *mut AppState).cast()),
    )?;
    ENGINE_HWND.store(hwnd.0 as isize, Ordering::Release);
    let dock_class = WNDCLASSW {
        lpszClassName: windows::core::w!("YminEngineDock"),
        ..wndclass
    };
    RegisterClassW(&dock_class);
    if dock_visible()
        && let Err(e) = start_dock(&mut state)
    {
        stop_dock(&mut state);
        show_error(&format!("Dock 初始化失败 {e}"));
    }
    if dock_visible() {
        let dock = dock_window();
        if !dock.is_invalid() {
            SetTimer(Some(dock), 2, 250, None);
        }
    }
    if add_tray_icon(hwnd, state.tray_icon).is_err() {
        if !dock_visible() && widgets::snapshot().is_empty() {
            let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(SETTINGS), LPARAM(0));
        }
    }
    let original_hidden = state
        .preferences
        .hide_icons_on_start
        .then(|| {
            desktop_icons(true)
                .map(|changed| !changed)
                .map_err(|e| {
                    show_error(&format!("无法隐藏桌面图标 {e}"));
                })
                .ok()
        })
        .flatten();
    widgets::start(hwnd);

    let mut message = MSG::default();
    while GetMessageW(&mut message, None, 0, 0).0 > 0 {
        let settings = manager::window();
        if !settings.is_invalid()
            && message.message == WM_KEYDOWN
            && message.wParam.0 == 9
            && IsWindowVisible(settings).as_bool()
            && IsDialogMessageW(settings, &message).as_bool()
        {
            continue;
        }
        let _ = TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    widgets::shutdown();
    let settings = manager::window();
    if !settings.is_invalid() {
        let _ = DestroyWindow(settings);
    }
    if let Some(hidden) = original_hidden {
        let _ = desktop_icons(hidden);
    }
    stop_dock(&mut state);
    let _ = DestroyWindow(menu_owner);
    release_devices();
    if state.owns_tray_icon {
        let _ = DestroyIcon(state.tray_icon);
    }
    Ok(())
}

static ENGINE_HWND: AtomicIsize = AtomicIsize::new(0);
fn engine_window() -> HWND {
    HWND(ENGINE_HWND.load(Ordering::Acquire) as _)
}
fn dock_window() -> HWND {
    HWND(DOCK_HWND.load(Ordering::Acquire) as _)
}
unsafe fn start_dock(state: &mut AppState) -> windows::core::Result<()> {
    let instance = GetModuleHandleW(None)?;
    let dpi = GetDpiForSystem().max(96) as i32;
    let width = (WINDOW_WIDTH * dpi + 48) / 96;
    let height = (WINDOW_HEIGHT * dpi + 48) / 96;
    let mut screen_w = GetSystemMetrics(SM_CXSCREEN);
    let mut screen_h = GetSystemMetrics(SM_CYSCREEN);
    if screen_w <= 0 {
        screen_w = 1920;
    }
    if screen_h <= 0 {
        screen_h = 1080;
    }
    let title = wide("Ymin Engine · Dock");
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
        windows::core::w!("YminEngineDock"),
        PCWSTR(title.as_ptr()),
        WS_POPUP | WS_VISIBLE,
        ((screen_w - width) / 2).max(0),
        (screen_h - height - 56).max(0),
        width,
        height,
        None,
        None,
        Some(HINSTANCE(instance.0)),
        Some((state as *mut AppState).cast::<c_void>()),
    )?;
    DOCK_HWND.store(hwnd.0 as isize, Ordering::Release);
    attach_to_desktop(hwnd);
    relayout_dock(state, hwnd);
    keep_at_bottom(hwnd);
    state.renderer = Some(Renderer::sized(hwnd, state.width, WINDOW_HEIGHT)?);
    if let Some(renderer) = state.renderer.as_ref() {
        renderer.apply_theme();
        renderer.draw(
            &state.items,
            state.width,
            &[],
            None,
            None,
            &state.preferences.hover,
        )?;
    }
    DragAcceptFiles(hwnd, true);
    let hook = SetWinEventHook(
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_FOREGROUND,
        None,
        Some(foreground_changed),
        0,
        0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
    );
    let visibility = SetWinEventHook(
        EVENT_OBJECT_SHOW,
        EVENT_OBJECT_HIDE,
        None,
        Some(visibility_changed),
        0,
        0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
    );

    state.hooks = Some((hook, visibility));
    let _ = config::save(state);
    Ok(())
}
unsafe fn stop_dock(state: &mut AppState) {
    let hwnd = dock_window();
    if let Some((hook, visibility)) = state.hooks.take() {
        if !visibility.is_invalid() {
            let _ = UnhookWinEvent(visibility);
        }
        if !hook.is_invalid() {
            let _ = UnhookWinEvent(hook);
        }
        DOCK_HWND.store(0, Ordering::Release);
    }
    DOCK_HWND.store(0, Ordering::Release);
    state.renderer = None;
    state.dirty = false;
    state.mouse_down = false;
    state.hover_item = None;
    state.pressed_item = None;
    state.hover_progress.clear();
    if !hwnd.is_invalid() {
        let _ = DestroyWindow(hwnd);
    }
    destroy_dock_tip();
    destroy_dock_guides();
}

struct DockTipData {
    text: String,
    alpha: i32,
    target: i32,
}
thread_local! {
    static DOCK_TIP: std::cell::RefCell<DockTipData> = const {
        std::cell::RefCell::new(DockTipData {
            text: String::new(),
            alpha: 0,
            target: 0,
        })
    };
}
static DOCK_TIP_HWND: AtomicIsize = AtomicIsize::new(0);
static DOCK_TIP_FONT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(16);

fn dock_tip_hwnd() -> HWND {
    HWND(DOCK_TIP_HWND.load(Ordering::Acquire) as _)
}

unsafe fn ensure_dock_tip() -> HWND {
    let existing = dock_tip_hwnd();
    if !existing.is_invalid() && IsWindow(Some(existing)).as_bool() {
        return existing;
    }
    let Ok(instance) = GetModuleHandleW(None) else {
        return HWND::default();
    };
    let class = windows::core::w!("YminEngineDockTip");
    let _ = RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(tip_proc),
        hInstance: instance.into(),
        lpszClassName: class,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    });
    let tip = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST,
        class,
        windows::core::w!(""),
        WS_POPUP,
        0,
        0,
        16,
        16,
        None,
        None,
        Some(instance.into()),
        None,
    )
    .unwrap_or_default();
    if !tip.is_invalid() {
        DOCK_TIP_HWND.store(tip.0 as isize, Ordering::Release);
    }
    tip
}

unsafe fn hide_dock_tip() {
    let tip = dock_tip_hwnd();
    if tip.is_invalid() {
        return;
    }
    let need_fade = DOCK_TIP.with_borrow_mut(|t| {
        if t.target == 0 && t.alpha == 0 {
            false
        } else {
            t.target = 0;
            true
        }
    });
    if need_fade {
        let _ = SetTimer(Some(tip), 5, 16, None);
    }
}

unsafe fn destroy_dock_tip() {
    let tip = dock_tip_hwnd();
    if !tip.is_invalid() {
        let _ = DestroyWindow(tip);
        DOCK_TIP_HWND.store(0, Ordering::Release);
    }
    DOCK_TIP.with_borrow_mut(|t| {
        t.alpha = 0;
        t.target = 0;
        t.text.clear();
    });
}

unsafe extern "system" fn tip_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    use windows::Win32::Graphics::Gdi::*;
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let p = theme::colors();
            let brush = CreateSolidBrush(COLORREF(p.panel));
            FillRect(dc, &r, brush);
            let _ = DeleteObject(brush.into());
            let size = DOCK_TIP_FONT.load(Ordering::Relaxed).max(9);
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                windows::core::w!("Microsoft YaHei UI"),
            );
            let old = SelectObject(dc, font.into());
            SetTextColor(dc, COLORREF(p.text));
            SetBkMode(dc, TRANSPARENT);
            let pad_x = (12.0 * size as f32 / 13.0).round() as i32;
            let pad_y = (7.0 * size as f32 / 13.0).round() as i32;
            let mut text: Vec<u16> = DOCK_TIP.with_borrow(|t| t.text.encode_utf16().collect());
            let mut tr = RECT {
                left: pad_x,
                top: pad_y,
                right: r.right - pad_x,
                bottom: r.bottom - pad_y,
            };
            DrawTextW(
                dc,
                &mut text,
                &mut tr,
                DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_EDITCONTROL,
            );
            SelectObject(dc, old);
            let _ = DeleteObject(font.into());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == 5 => {
            let (alpha, target, finished) = DOCK_TIP.with_borrow_mut(|t| {
                if t.target > t.alpha {
                    t.alpha = (t.alpha + 32).min(t.target);
                } else if t.target < t.alpha {
                    t.alpha = (t.alpha - 38).max(t.target);
                }
                (t.alpha, t.target, t.alpha == t.target)
            });
            let _ =
                SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha.clamp(0, 255) as u8, LWA_ALPHA);
            if finished {
                let _ = KillTimer(Some(hwnd), 5);
                if target == 0 {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Measure (with real GDI text metrics) and show the tooltip for an item.
unsafe fn show_dock_tip(state: &AppState, index: usize) {
    use windows::Win32::Graphics::Gdi::*;
    let Some(item) = state.items.get(index) else {
        return;
    };
    if item.name.is_empty() {
        return;
    }
    let dock = dock_window();
    if dock.is_invalid() {
        return;
    }
    let tip = ensure_dock_tip();
    if tip.is_invalid() {
        return;
    }
    let mut wr = RECT::default();
    if GetWindowRect(dock, &mut wr).is_err() {
        return;
    }
    let dpi = GetDpiForWindow(dock).max(96) as f32;
    let scale = dpi / 96.0;
    let max_w = (state.preferences.tooltip.max_width.clamp(120, 800) as f32 * scale).round() as i32;
    let pad_x = (12.0 * scale).round() as i32;
    let pad_y = (7.0 * scale).round() as i32;
    let font_px = (13.0 * scale).round().max(10.0) as i32;
    DOCK_TIP_FONT.store(font_px, Ordering::Relaxed);
    let dc = GetDC(Some(tip));
    let font = CreateFontW(
        -font_px,
        0,
        0,
        0,
        500,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        windows::core::w!("Microsoft YaHei UI"),
    );
    let old = SelectObject(dc, font.into());
    let mut wide: Vec<u16> = item.name.encode_utf16().collect();
    let mut measured = RECT {
        left: 0,
        top: 0,
        right: (max_w - 2 * pad_x).max(40),
        bottom: 0,
    };
    DrawTextW(
        dc,
        &mut wide,
        &mut measured,
        DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
    );
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
    let _ = ReleaseDC(Some(tip), dc);
    let text_w = measured.right.max(1);
    let text_h = measured.bottom.max(1);
    let w = (text_w + 2 * pad_x).clamp(40, max_w);
    let h = (text_h + 2 * pad_y).max((28.0 * scale).round() as i32);
    let count = state.items.len();
    let (slot, left) = item_layout(count, state.width);
    let base = base_rect(count, state.width);
    let m = metrics();
    let hover = &state.preferences.hover;
    let base_icon = m.icon;
    let grow = hover.grow.clamp(0.0, 0.35).min(if base_icon > 1.0 {
        ((slot - 1.0) / base_icon - 1.0).max(0.0)
    } else {
        0.0
    });
    let lift = hover.lift.clamp(0.0, 16.0).min((base.top - 1.0).max(0.0));
    let tile_size = base_icon.min((slot - m.gap * 0.35).max(6.0)) * (1.0 + grow);
    let top_dip = ((base.top + base.bottom) * 0.5 - tile_size * 0.5 - lift).max(0.0);
    let center_dip = left + slot * (index as f32 + 0.5);
    let center_px = wr.left + (center_dip * scale).round() as i32;
    let mut x = center_px - w / 2;
    let mut y = wr.top + (top_dip * scale).round() as i32 - (8.0 * scale).round() as i32 - h;
    let details = placement::monitor_details(windows::Win32::Graphics::Gdi::MonitorFromWindow(
        dock,
        MONITOR_DEFAULTTONEAREST,
    ));
    let work = details.work;
    if x < work.left {
        x = work.left;
    }
    if x + w > work.right {
        x = (work.right - w).max(work.left);
    }
    if y < work.top {
        let below = wr.bottom + (8.0 * scale).round() as i32;
        if below + h <= work.bottom {
            y = below;
        } else {
            y = work.top;
        }
    }
    if y + h > work.bottom {
        y = (work.bottom - h).max(work.top);
    }
    DOCK_TIP.with_borrow_mut(|t| {
        t.text = item.name.clone();
        if t.target <= 0 {
            t.alpha = 0;
        }
        t.target = 245;
    });
    let _ = SetWindowPos(
        tip,
        Some(HWND_TOPMOST),
        x,
        y,
        w,
        h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    let radius = (8.0 * scale).round() as i32;
    let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius * 2, radius * 2);
    let _ = SetWindowRgn(tip, Some(region), true);
    DOCK_TIP.with_borrow(|t| {
        let _ =
            SetLayeredWindowAttributes(tip, COLORREF(0), t.alpha.clamp(0, 255) as u8, LWA_ALPHA);
    });
    let _ = SetTimer(Some(tip), 5, 16, None);
    let _ = InvalidateRect(Some(tip), None, true);
    let _ = ShowWindow(tip, SW_SHOWNOACTIVATE);
    DOCK_TIP.with_borrow(|t| {
        let _ =
            SetLayeredWindowAttributes(tip, COLORREF(0), t.alpha.clamp(0, 255) as u8, LWA_ALPHA);
    });
}

static GUIDE_V_HWND: AtomicIsize = AtomicIsize::new(0);
static GUIDE_H_HWND: AtomicIsize = AtomicIsize::new(0);

unsafe fn ensure_dock_guides() -> (HWND, HWND) {
    let v = HWND(GUIDE_V_HWND.load(Ordering::Acquire) as _);
    let h = HWND(GUIDE_H_HWND.load(Ordering::Acquire) as _);
    if !v.is_invalid() && IsWindow(Some(v)).as_bool() {
        return (v, h);
    }
    let Ok(instance) = GetModuleHandleW(None) else {
        return (HWND::default(), HWND::default());
    };
    let class = windows::core::w!("YminEngineDockGuide");
    let _ = RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(guide_proc),
        hInstance: instance.into(),
        lpszClassName: class,
        ..Default::default()
    });
    let style =
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    let make = || -> HWND {
        let w = CreateWindowExW(
            style,
            class,
            windows::core::w!(""),
            WS_POPUP,
            0,
            0,
            2,
            2,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .unwrap_or_default();
        if !w.is_invalid() {
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 205, LWA_ALPHA);
        }
        w
    };
    let v = make();
    let h = make();
    GUIDE_V_HWND.store(v.0 as isize, Ordering::Release);
    GUIDE_H_HWND.store(h.0 as isize, Ordering::Release);
    (v, h)
}

unsafe extern "system" fn guide_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    use windows::Win32::Graphics::Gdi::*;
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let brush = CreateSolidBrush(COLORREF(theme::colors().accent));
            FillRect(dc, &r, brush);
            let _ = DeleteObject(brush.into());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn clear_dock_guides() {
    let v = HWND(GUIDE_V_HWND.load(Ordering::Acquire) as _);
    let h = HWND(GUIDE_H_HWND.load(Ordering::Acquire) as _);
    if !v.is_invalid() {
        let _ = ShowWindow(v, SW_HIDE);
    }
    if !h.is_invalid() {
        let _ = ShowWindow(h, SW_HIDE);
    }
}

unsafe fn destroy_dock_guides() {
    clear_dock_guides();
    let v = HWND(GUIDE_V_HWND.load(Ordering::Acquire) as _);
    let h = HWND(GUIDE_H_HWND.load(Ordering::Acquire) as _);
    if !v.is_invalid() {
        let _ = DestroyWindow(v);
    }
    if !h.is_invalid() {
        let _ = DestroyWindow(h);
    }
    GUIDE_V_HWND.store(0, Ordering::Release);
    GUIDE_H_HWND.store(0, Ordering::Release);
}

unsafe fn update_dock_guides(state: &AppState, details: &placement::MonitorDetails) {
    let Some(pl) = state.preferences.placement.as_ref() else {
        clear_dock_guides();
        return;
    };
    let (v, h) = ensure_dock_guides();
    let work = details.work;
    if state.snap_h && !v.is_invalid() {
        let x = match pl.horizontal {
            HorizontalAnchor::Left => work.left,
            HorizontalAnchor::Center => (work.left + work.right) / 2,
            HorizontalAnchor::Right => work.right,
            HorizontalAnchor::Free => work.left,
        };
        let _ = SetWindowPos(
            v,
            Some(HWND_TOPMOST),
            x - 1,
            work.top,
            2,
            (work.bottom - work.top).max(1),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    } else if !v.is_invalid() {
        let _ = ShowWindow(v, SW_HIDE);
    }
    if state.snap_v && !h.is_invalid() {
        let y = match pl.vertical {
            VerticalAnchor::Top => work.top,
            VerticalAnchor::Center => (work.top + work.bottom) / 2,
            VerticalAnchor::Bottom => work.bottom,
            VerticalAnchor::Free => work.top,
        };
        let _ = SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            work.left,
            y - 1,
            (work.right - work.left).max(1),
            2,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    } else if !h.is_invalid() {
        let _ = ShowWindow(h, SW_HIDE);
    }
}

unsafe extern "system" fn visibility_changed(
    _: HWINEVENTHOOK,
    _: u32,
    h: HWND,
    obj: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if obj == 0 && !h.is_invalid() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD.0 == 0 {
        let raw = DOCK_HWND.load(Ordering::Acquire);
        if raw != 0 && IsWindowVisible(HWND(raw as _)).as_bool() {
            SetTimer(Some(HWND(raw as _)), 2, 250, None);
        }
    }
}
unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    foreground: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let raw = DOCK_HWND.load(Ordering::Acquire);
    if raw == 0 || foreground.is_invalid() || !IsWindowVisible(foreground).as_bool() {
        return;
    }
    let dock = HWND(raw as *mut c_void);
    if !IsWindowVisible(dock).as_bool() {
        return;
    }
    SetTimer(Some(dock), 2, 250, None);
    // Foreground changes (especially tray menus) normally leave the desktop
    // stack intact. Only repair it if the activated app is actually below us.
    if GetWindow(dock, GW_OWNER).ok() == Some(foreground)
        || GetShellWindow() == foreground
        || GetDesktopWindow() == foreground
    {
        return;
    }
    let mut cursor = dock;
    for _ in 0..256 {
        let Ok(next) = GetWindow(cursor, GW_HWNDNEXT) else {
            break;
        };
        if next == GetShellWindow() {
            break;
        }
        if next == foreground {
            keep_at_bottom(dock);
            break;
        }
        cursor = next;
    }
}

fn taskbar_message() -> u32 {
    static TASKBAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *TASKBAR.get_or_init(|| unsafe { RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) })
}
const DOCK_POS_BOTTOM_CENTER: usize = 1600;
const DOCK_POS_TOP_CENTER: usize = 1601;
const DOCK_POS_LEFT_CENTER: usize = 1602;
const DOCK_POS_RIGHT_CENTER: usize = 1603;
const DOCK_POS_SCREEN_CENTER: usize = 1604;
const DOCK_POS_FREE: usize = 1605;
const DOCK_POS_SNAP: usize = 1606;
const DOCK_POS_RESET: usize = 1607;
const HOVER_PRESET_END: usize = manager::HOVER_PRESET + 4;
const PLACE_CELL_END: usize = manager::PLACE_CELL + 8;

unsafe fn dock_ui_command(state: &mut AppState, id: usize, _value: isize) -> bool {
    let mut next = state.preferences.clone();
    let set_anchor = |next: &mut Preferences, h: HorizontalAnchor, v: VerticalAnchor| {
        if let Some(pl) = next.placement.as_mut() {
            pl.horizontal = h;
            pl.vertical = v;
            pl.offset_x = 0;
            pl.offset_y = 0;
        }
    };
    match id {
        manager::HOVER_PRESET..=HOVER_PRESET_END => {
            let preset = [
                HoverPreset::Off,
                HoverPreset::GrowOnly,
                HoverPreset::Light,
                HoverPreset::Strong,
                HoverPreset::Custom,
            ][id - manager::HOVER_PRESET];
            next.hover.set_preset(preset);
        }
        manager::HOVER_GROW_MINUS => {
            let g = (next.hover.grow * 100.0).round() as i32;
            next.hover.grow = g.saturating_sub(1).max(0) as f32 / 100.0;
            next.hover.preset = HoverPreset::Custom;
        }
        manager::HOVER_GROW_PLUS => {
            let g = (next.hover.grow * 100.0).round() as i32;
            next.hover.grow = g.saturating_add(1).min(35) as f32 / 100.0;
            next.hover.preset = HoverPreset::Custom;
        }
        manager::HOVER_LIFT_MINUS => {
            next.hover.lift = (next.hover.lift.round() - 1.0).max(0.0);
            next.hover.preset = HoverPreset::Custom;
        }
        manager::HOVER_LIFT_PLUS => {
            next.hover.lift = (next.hover.lift.round() + 1.0).min(16.0);
            next.hover.preset = HoverPreset::Custom;
        }
        manager::HOVER_TOOLTIP => next.tooltip.enabled = !next.tooltip.enabled,
        manager::PLACE_CELL..=PLACE_CELL_END => {
            let i = id - manager::PLACE_CELL;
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
            set_anchor(&mut next, h, v);
        }
        manager::PLACE_FREE | DOCK_POS_FREE => {
            let dock = dock_window();
            if !dock.is_invalid() {
                let mut rect = RECT::default();
                let _ = GetWindowRect(dock, &mut rect);
                let dpi = GetDpiForWindow(dock).max(96) as f32;
                let scale = dpi / 96.0;
                let base = base_rect(state.items.len(), state.width);
                if let Some(pl) = next.placement.as_mut() {
                    pl.horizontal = HorizontalAnchor::Free;
                    pl.vertical = VerticalAnchor::Free;
                    pl.offset_x = 0;
                    pl.offset_y = 0;
                    pl.free_x = (rect.left as f32 + base.left * scale) * 96.0 / dpi;
                    pl.free_y = (rect.top as f32 + base.top * scale) * 96.0 / dpi;
                }
            }
        }
        manager::PLACE_SNAP | DOCK_POS_SNAP => {
            if let Some(pl) = next.placement.as_mut() {
                pl.snap = !pl.snap;
            }
        }
        manager::PLACE_EDGE_MINUS => {
            if let Some(pl) = next.placement.as_mut() {
                pl.edge_margin = (pl.edge_margin - 2).max(0);
            }
        }
        manager::PLACE_EDGE_PLUS => {
            if let Some(pl) = next.placement.as_mut() {
                pl.edge_margin = (pl.edge_margin + 2).min(80);
            }
        }
        manager::PLACE_MONITOR => {
            let names = placement::monitor_names();
            if !names.is_empty()
                && let Some(pl) = next.placement.as_mut()
            {
                let idx = names.iter().position(|n| *n == pl.monitor).unwrap_or(0);
                pl.monitor = names[(idx + 1) % names.len()].clone();
            }
        }
        manager::PLACE_RESET | DOCK_POS_RESET => {
            let monitor = next
                .placement
                .as_ref()
                .map(|p| p.monitor.clone())
                .unwrap_or_default();
            let mut pl = DockPlacement::default();
            pl.monitor = monitor;
            next.placement = Some(pl);
        }
        DOCK_POS_BOTTOM_CENTER => {
            set_anchor(&mut next, HorizontalAnchor::Center, VerticalAnchor::Bottom)
        }
        DOCK_POS_TOP_CENTER => set_anchor(&mut next, HorizontalAnchor::Center, VerticalAnchor::Top),
        DOCK_POS_LEFT_CENTER => {
            set_anchor(&mut next, HorizontalAnchor::Left, VerticalAnchor::Center)
        }
        DOCK_POS_RIGHT_CENTER => {
            set_anchor(&mut next, HorizontalAnchor::Right, VerticalAnchor::Center)
        }
        DOCK_POS_SCREEN_CENTER => {
            set_anchor(&mut next, HorizontalAnchor::Center, VerticalAnchor::Center)
        }
        _ => return false,
    }
    next.hover.validate();
    next.tooltip.validate();
    if let Some(pl) = next.placement.as_mut() {
        pl.validate();
    }
    update_preferences(state, next);
    true
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let create = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, message, wparam, lparam);
    }
    if message == WM_CLOSE && hwnd != engine_window() {
        let _ = PostMessageW(
            Some(engine_window()),
            WM_COMMAND,
            WPARAM(MENU_EXIT),
            LPARAM(0),
        );
        return LRESULT(0);
    }
    if message == WM_DESTROY && hwnd != engine_window() {
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        return DefWindowProcW(hwnd, message, wparam, lparam);
    }
    if message == taskbar_message() {
        if hwnd == engine_window() {
            let _ = add_tray_icon(hwnd, (*state_ptr).tray_icon);
        }
        if hwnd != engine_window() {
            attach_to_desktop(hwnd);
            keep_at_bottom(hwnd);
            relayout_dock(&mut *state_ptr, hwnd);
            return LRESULT(0);
        }
        widgets::restore();
        return LRESULT(0);
    }
    if hwnd != engine_window() && message == WM_DPICHANGED && (*state_ptr).renderer.is_some() {
        relayout_dock(&mut *state_ptr, hwnd);
        if let Some(renderer) = &(*state_ptr).renderer {
            renderer.apply_theme();
        }
        (*state_ptr).request_frame(hwnd);
        return LRESULT(0);
    }
    let logical = |x: i32, y: i32| {
        let scale = 96. / GetDpiForWindow(hwnd).max(96) as f32;
        POINT {
            x: (x as f32 * scale).round() as i32,
            y: (y as f32 * scale).round() as i32,
        }
    };
    // Menus and file dialogs pump messages. Borrow state only outside their modal loops.
    if (message == TRAY_CALLBACK && lparam.0 as u32 == WM_LBUTTONDBLCLK)
        || (message == WM_COMMAND && wparam.0 == SETTINGS)
    {
        let items = (*state_ptr).items.clone();
        let preferences = (*state_ptr).preferences.clone();
        if let Err(e) = manager::open(items, &preferences, startup_enabled().ok()) {
            show_error(&e.to_string());
        }
        return LRESULT(0);
    }
    if message == TRAY_CALLBACK && matches!(lparam.0 as u32, WM_CONTEXTMENU | WM_RBUTTONUP) {
        let owner = (*state_ptr).menu_owner;
        let locked = (*state_ptr).preferences.locked;
        if let Some(menu) = build_menu(locked) {
            show_tray_menu(owner, menu, hwnd, locked);
        }
        return LRESULT(0);
    }
    if message == WM_RBUTTONUP && hwnd != engine_window() {
        let _ = KillTimer(Some(hwnd), 3);
        hide_dock_tip();
        let state = &*state_ptr;
        let point = logical(low_signed(lparam.0), high_signed(lparam.0));
        if let Some(index) = hit_item(point, state.items.len(), state.width) {
            if let Ok(menu) = CreatePopupMenu() {
                let label = wide("从 Dock 删除");
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    MENU_REMOVE_BASE + index,
                    PCWSTR(label.as_ptr()),
                );
                show_tray_menu(state.menu_owner, menu, hwnd, false);
            }
        } else if let Some(menu) = build_dock_menu(
            state.preferences.locked,
            state.preferences.placement.as_ref(),
        ) {
            show_tray_menu(state.menu_owner, menu, hwnd, state.preferences.locked)
        }
        return LRESULT(0);
    }
    if message == WM_COMMAND && wparam.0 == CONFIG {
        match choose_directory(manager::window()) {
            Ok(Some(dir)) => {
                if let Err(e) = change_directory(&mut *state_ptr, dir) {
                    show_error(&format!("无法更改配置目录 {e}"));
                } else {
                    manager::set_preferences(&(*state_ptr).preferences);
                }
            }
            Ok(None) => {}
            Err(e) => show_error(&e.to_string()),
        }
        return LRESULT(0);
    }
    if message == WM_COMMAND && wparam.0 == MENU_DESKTOP_ICONS {
        if let Err(e) = toggle_desktop_icons() {
            show_error(&format!("无法切换桌面图标 {e}"));
        }
        return LRESULT(0);
    }
    if message == WM_COMMAND && wparam.0 == TOGGLE_STARTUP {
        if let Err(e) = startup_enabled().and_then(|enabled| set_startup(!enabled)) {
            show_error(&format!("无法修改开机自启\n{e}"));
        }
        manager::set_startup_state(startup_enabled().ok());
        let _ = config::save(&*state_ptr);
        return LRESULT(0);
    }
    let mut paths = Vec::new();
    if message == WM_DROPFILES {
        let drop = HDROP(wparam.0 as *mut c_void);
        for i in 0..DragQueryFileW(drop, u32::MAX, None) {
            let mut buf = vec![0; DragQueryFileW(drop, i, None) as usize + 1];
            let n = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
            let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
            if path.is_file()
                && matches!(
                    path.extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str(),
                    "lnk" | "url" | "exe" | "appref-ms"
                )
            {
                paths.push(path);
            }
        }
        DragFinish(drop);
    } else if message == WM_COMMAND && wparam.0 == MENU_ADD {
        if let Ok(Some(path)) = pick_shortcut(manager::window()) {
            paths.push(path);
        }
    }
    let state = &mut *state_ptr;
    if hwnd == engine_window() {
        if message == WM_COMMAND && matches!(wparam.0, DOCK | ENABLE) {
            toggle_dock(state, wparam.0);
            return LRESULT(0);
        }
        if widgets::event(hwnd, message, wparam, lparam, state) {
            return LRESULT(0);
        }
        if message == WM_COMMAND && wparam.0 == MENU_EXIT {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        if !matches!(
            message,
            WM_COMMAND
                | WM_DROPFILES
                | WM_SETTINGCHANGE
                | WM_THEMECHANGED
                | WM_DISPLAYCHANGE
                | WM_DESTROY
        ) && message != WM_APP + 42
        {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
    }
    let hwnd = if hwnd == engine_window() && message != WM_DESTROY {
        dock_window()
    } else {
        hwnd
    };
    match message {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
            let point = logical(
                low_signed(lparam.0) - rect.left,
                high_signed(lparam.0) - rect.top,
            );
            // Keep the raised icons reachable while leaving the surrounding empty space transparent.
            if inside_base(point, state.items.len(), state.width)
                || hit_item(point, state.items.len(), state.width).is_some_and(|index| {
                    state.hover_progress.get(index).is_some_and(|&p| p > 0.0)
                        && point.y < BASE_TOP as i32
                })
            {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTTRANSPARENT as isize)
            }
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            theme::apply(state.preferences.style);
            relayout_dock(state, hwnd);
            manager::set_preferences(&state.preferences);
            widgets::restore();
            state.request_frame(hwnd);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            relayout_dock(state, hwnd);
            state.request_frame(hwnd);
            LRESULT(0)
        }
        msg if msg == WM_APP + 42 => {
            let mut style = state.preferences.style;
            theme::adjust(&mut style, wparam.0, lparam.0);
            theme::STYLE.set(style);
            manager::preview_changed();
            if let Some(r) = &state.renderer {
                r.apply_theme();
            }
            state.request_frame(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == 2 => {
            let _ = KillTimer(Some(hwnd), 2);
            if running::refresh(&state.items) {
                state.request_frame(hwnd);
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == 3 => {
            let _ = KillTimer(Some(hwnd), 3);
            if !state.mouse_down
                && state.preferences.tooltip.enabled
                && state.renderer.is_some()
                && let Some(index) = state.hover_item
                && index < state.items.len()
            {
                show_dock_tip(state, index);
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_ID => {
            if !state.dirty {
                return LRESULT(0);
            }
            let mut animating = false;
            let now = std::time::Instant::now();
            let dt = (now - state.last_frame).as_secs_f32().min(0.05);
            state.last_frame = now;
            state.hover_progress.resize(state.items.len(), 0.0);
            for (index, progress) in state.hover_progress.iter_mut().enumerate() {
                let enter = state.preferences.hover.enter_ms.max(20) as f32 / 1000.0;
                let exit = state.preferences.hover.exit_ms.max(20) as f32 / 1000.0;
                let direction = if state.hover_item == Some(index) {
                    dt / enter
                } else {
                    -dt / exit
                };
                *progress = (*progress + direction).clamp(0.0, 1.0);
                animating |= *progress > 0.0 && *progress < 1.0;
            }
            if let Some(renderer) = state.renderer.as_ref() {
                let dragging = state.pressed_item.zip(state.drag_cursor);
                let hovered = if dragging.is_some() {
                    None
                } else {
                    state.hover_item
                };
                if renderer
                    .draw(
                        &state.items,
                        state.width,
                        &state.hover_progress,
                        hovered,
                        dragging,
                        &state.preferences.hover,
                    )
                    .is_err()
                {
                    animating = true;
                }
            }
            if !animating {
                state.dirty = false;
                let _ = KillTimer(Some(hwnd), TIMER_ID);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let point = logical(low_signed(lparam.0), high_signed(lparam.0));
            let hovered = hit_item(point, state.items.len(), state.width);
            if state.hover_item != hovered {
                state.hover_item = hovered;
                state.request_frame(hwnd);
                let _ = KillTimer(Some(hwnd), 3);
                hide_dock_tip();
                if hovered.is_some() && state.preferences.tooltip.enabled {
                    SetTimer(
                        Some(hwnd),
                        3,
                        state.preferences.tooltip.delay_ms.max(20),
                        None,
                    );
                }
            }
            if !state.tracking_mouse {
                let mut tracking = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tracking);
                state.tracking_mouse = true;
            }
            let moving_window =
                state.drag_from_base && state.pressed_item.is_none() && !state.preferences.locked;
            if state.mouse_down && (state.pressed_item.is_some() || moving_window) {
                let mut current = POINT::default();
                if GetCursorPos(&mut current).is_ok() {
                    let dx = current.x - state.down_point.x;
                    let dy = current.y - state.down_point.y;
                    if dx.abs() > 4 || dy.abs() > 4 {
                        state.dragged = true;
                    }
                    if state.dragged {
                        let _ = KillTimer(Some(hwnd), 3);
                        hide_dock_tip();
                    }
                    if state.dragged && moving_window {
                        let mut cursor = POINT::default();
                        let _ = GetCursorPos(&mut cursor);
                        let target_mon = windows::Win32::Graphics::Gdi::MonitorFromPoint(
                            cursor,
                            windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                        );
                        let mut details = placement::monitor_details(target_mon);
                        if details.name.is_empty() {
                            details = placement::monitor_details(placement::primary_monitor());
                        }
                        let dpi_now = GetDpiForWindow(hwnd).max(96) as f32;
                        let scale = dpi_now / 96.0;
                        let count = state.items.len();
                        let base = base_rect(count, state.width);
                        let bw = (base.right - base.left) * scale;
                        let bh = (base.bottom - base.top) * scale;
                        let work = details.work;
                        let edge = state
                            .preferences
                            .placement
                            .as_ref()
                            .map_or(12, |p| p.edge_margin.max(4))
                            as f32
                            * scale;
                        let want_x = state.window_start.x as f32 + dx as f32 + base.left * scale;
                        let want_y = state.window_start.y as f32 + dy as f32 + base.top * scale;
                        let candidates_x = [
                            work.left as f32 + edge,
                            (work.left + work.right) as f32 * 0.5 - bw * 0.5,
                            work.right as f32 - bw - edge,
                        ];
                        let candidates_y = [
                            work.top as f32 + edge,
                            (work.top + work.bottom) as f32 * 0.5 - bh * 0.5,
                            work.bottom as f32 - bh - edge,
                        ];
                        let alt = (windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(
                            windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0 as i32,
                        ) as u16
                            & 0x8000)
                            != 0;
                        let pl = state
                            .preferences
                            .placement
                            .get_or_insert_with(DockPlacement::default);
                        if !details.name.is_empty() {
                            pl.monitor = details.name.clone();
                        }
                        let hsel = if pl.snap && !alt {
                            placement::snap_axis_index(want_x, candidates_x, state.snap_h, scale)
                        } else {
                            None
                        };
                        let vsel = if pl.snap && !alt {
                            placement::snap_axis_index(want_y, candidates_y, state.snap_v, scale)
                        } else {
                            None
                        };
                        state.snap_h = hsel.is_some();
                        state.snap_v = vsel.is_some();
                        if let Some(i) = hsel {
                            pl.horizontal = [
                                HorizontalAnchor::Left,
                                HorizontalAnchor::Center,
                                HorizontalAnchor::Right,
                            ][i];
                            pl.offset_x = 0;
                        } else {
                            pl.horizontal = HorizontalAnchor::Free;
                            pl.free_x = want_x * 96.0 / dpi_now;
                        }
                        if let Some(i) = vsel {
                            pl.vertical = [
                                VerticalAnchor::Top,
                                VerticalAnchor::Center,
                                VerticalAnchor::Bottom,
                            ][i];
                            pl.offset_y = 0;
                        } else {
                            pl.vertical = VerticalAnchor::Free;
                            pl.free_y = want_y * 96.0 / dpi_now;
                        }
                        let scaled = placement::MonitorDetails {
                            name: details.name.clone(),
                            work: details.work,
                            bounds: details.bounds,
                            dpi: dpi_now as u32,
                        };
                        let (x, y) = placement::snap_to(pl, &scaled, base);
                        state.preferences.position = Some([x as f32, y as f32]);
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                        );
                        update_dock_guides(state, &scaled);
                    } else if state.dragged
                        && let Some(from) = state.pressed_item
                    {
                        let base = base_rect(state.items.len(), state.width);
                        state.request_frame(hwnd);
                        state.drag_cursor = Some(
                            (point.x as f32).clamp(base.left + padding(), base.right - padding()),
                        );
                        if let Some(to) = state.hover_item
                            && from != to
                            && from < state.items.len()
                        {
                            let item = state.items.remove(from);
                            state.items.insert(to, item);
                            state.hover_progress.resize(state.items.len(), 0.0);
                            let progress = state.hover_progress.remove(from);
                            state.hover_progress.insert(to, progress);
                            state.pressed_item = Some(to);
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_LOCAL => {
            let _ = KillTimer(Some(hwnd), 3);
            hide_dock_tip();
            state.hover_item = None;
            state.request_frame(hwnd);
            state.tracking_mouse = false;
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let _ = KillTimer(Some(hwnd), 3);
            hide_dock_tip();
            let point = logical(low_signed(lparam.0), high_signed(lparam.0));
            let from_base = inside_base(point, state.items.len(), state.width);
            let pressed_item = (point.y <= 97)
                .then(|| hit_item(point, state.items.len(), state.width))
                .flatten();
            let raised_icon = pressed_item.is_some_and(|index| {
                point.y < BASE_TOP as i32
                    && state.hover_progress.get(index).is_some_and(|&p| p > 0.0)
            });
            if !from_base && !raised_icon {
                return LRESULT(0);
            }
            state.mouse_down = true;
            state.drag_from_base = from_base;
            state.dragged = false;
            state.snap_h = false;
            state.snap_v = false;
            clear_dock_guides();
            state.pressed_item = pressed_item;
            state.double_click =
                message == WM_LBUTTONDBLCLK && pressed_item == state.previous_click;
            state.previous_click = None;
            let _ = GetCursorPos(&mut state.down_point);
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                state.window_start = POINT {
                    x: rect.left,
                    y: rect.top,
                };
            }
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let clicked = state.pressed_item;
            let release = logical(low_signed(lparam.0), high_signed(lparam.0));
            let completed_click = state.mouse_down
                && !state.dragged
                && clicked == hit_item(release, state.items.len(), state.width);
            let should_launch = completed_click && state.double_click;
            state.previous_click = if completed_click && !state.double_click {
                clicked
            } else {
                None
            };
            state.mouse_down = false;
            state.pressed_item = None;
            state.snap_h = false;
            state.snap_v = false;
            clear_dock_guides();
            if state.drag_cursor.take().is_some() {
                state.request_frame(hwnd);
            }
            let _ = ReleaseCapture();
            if state.hover_item.is_some() && state.preferences.tooltip.enabled {
                SetTimer(
                    Some(hwnd),
                    3,
                    state.preferences.tooltip.delay_ms.max(20),
                    None,
                );
            }
            if state.dragged {
                if clicked.is_some() {
                    save_items(state);
                } else {
                    relayout_dock(state, hwnd);
                    save_preferences(state);
                }
            } else if should_launch {
                if let Some(index) = clicked {
                    if let Some(item) = state.items.get(index) {
                        launch(&item.target);
                    }
                }
            }
            LRESULT(0)
        }
        WM_COMMAND | WM_DROPFILES => {
            if message == WM_COMMAND && dock_ui_command(state, wparam.0 & 0xffff, lparam.0) {
                return LRESULT(0);
            }
            match if message == WM_DROPFILES {
                MENU_ADD
            } else {
                wparam.0 & 0xffff
            } {
                MENU_ADD => {
                    let before = state.items.len();
                    for path in paths {
                        let target = path.to_string_lossy().to_string();
                        if !state
                            .items
                            .iter()
                            .any(|item| item.target.eq_ignore_ascii_case(&target))
                        {
                            let name = Path::new(&target)
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string();
                            state.items.push(DockItem {
                                name,
                                target,
                                icon: String::new(),
                            });
                        }
                    }
                    if before != state.items.len() {
                        relayout_dock(state, hwnd);
                        state.request_frame(hwnd);
                        save_items(state);
                    }
                }
                MENU_LOCK => {
                    let mut next = state.preferences.clone();
                    next.locked = !next.locked;
                    update_preferences(state, next);
                }
                TOGGLE_HIDE_ON_START => {
                    let mut next = state.preferences.clone();
                    next.hide_icons_on_start = !next.hide_icons_on_start;
                    update_preferences(state, next);
                }
                theme::CUSTOM_DELETE => {
                    let index = lparam.0 as usize;
                    let mut list = CUSTOMS.with_borrow(Clone::clone);
                    if index >= list.len() {
                        return LRESULT(0);
                    }
                    list.remove(index);
                    let mut next = state.preferences.clone();
                    let s = &mut next.style;
                    if s.custom as usize == index + 1 {
                        let preset = theme::preset(*s).unwrap_or(&theme::PRESETS[0]);
                        *s = theme::select(*s, preset);
                    } else if s.custom > 0 && s.custom as usize > index + 1 {
                        s.custom -= 1;
                    }
                    CUSTOMS.replace(list);
                    update_preferences(state, next);
                    state.request_frame(hwnd);
                    manager::themes_changed();
                }
                id @ (theme::MODE..=theme::RESET
                | theme::PRESET..=theme::SAVE
                | theme::CUSTOM..=65535) => {
                    let mut next = state.preferences.clone();
                    let s = &mut next.style;
                    match id {
                        theme::BORDER => s.border = !s.border,
                        theme::RESET => {
                            let original = if s.custom > 0 {
                                CUSTOMS.with_borrow(|v| v.get(s.custom as usize - 1).copied())
                            } else {
                                None
                            };
                            *s = if let Some(saved) = original {
                                theme::Style {
                                    mode: s.mode,

                                    ..saved
                                }
                            } else if let Some(p) = theme::preset(*s) {
                                theme::select(*s, p)
                            } else {
                                theme::legacy(theme::Style {
                                    mode: s.mode,

                                    ..Default::default()
                                })
                            };
                        }
                        theme::MODE..=1042 => s.mode = theme::MODES[id - theme::MODE],

                        theme::PRESET..=1109 => {
                            *s = theme::select(*s, &theme::PRESETS[id - theme::PRESET])
                        }
                        theme::SAVE => {
                            let mut list = CUSTOMS.with_borrow(Clone::clone);
                            if list.len() >= 65536 - theme::CUSTOM {
                                manager::set_save_error();
                                return LRESULT(0);
                            }
                            s.custom = list.len() as u32 + 1;
                            list.push(*s);
                            if serde_json::to_vec(&list).is_err() {
                                manager::set_save_error();
                                return LRESULT(0);
                            }
                            CUSTOMS.replace(list);
                        }
                        theme::CUSTOM.. => {
                            if let Some(saved) =
                                CUSTOMS.with_borrow(|v| v.get(id - theme::CUSTOM).copied())
                            {
                                *s = theme::Style {
                                    mode: s.mode,

                                    ..saved
                                };
                            }
                        }
                        _ => theme::adjust(s, id, lparam.0),
                    }
                    update_preferences(state, next);
                    if !(theme::MODE..=1042).contains(&id) {
                        state.request_frame(hwnd);
                    }
                    if id == theme::SAVE {
                        manager::themes_changed();
                    }
                }
                MENU_EXIT => {
                    let _ = DestroyWindow(engine_window());
                }
                command if command >= MENU_REMOVE_BASE => {
                    let index = command - MENU_REMOVE_BASE;
                    if index < state.items.len() {
                        state.items.remove(index);
                        if index < state.hover_progress.len() {
                            state.hover_progress.remove(index);
                        }
                        state.hover_item = None;
                        state.previous_click = None;
                        relayout_dock(state, hwnd);
                        state.request_frame(hwnd);
                        save_items(state);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = config::save(state);
            let mut data = tray_data(hwnd, state.tray_icon);
            let _ = Shell_NotifyIconW(NIM_DELETE, &mut data);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn build_dock_menu(locked: bool, placement: Option<&DockPlacement>) -> Option<HMENU> {
    let menu = build_menu(locked)?;
    if let Ok(sub) = CreatePopupMenu() {
        let default = DockPlacement::default();
        let pl = placement.unwrap_or(&default);
        let items: [(usize, &str, bool); 6] = [
            (
                DOCK_POS_BOTTOM_CENTER,
                "底部居中",
                pl.horizontal == HorizontalAnchor::Center && pl.vertical == VerticalAnchor::Bottom,
            ),
            (
                DOCK_POS_TOP_CENTER,
                "顶部居中",
                pl.horizontal == HorizontalAnchor::Center && pl.vertical == VerticalAnchor::Top,
            ),
            (
                DOCK_POS_LEFT_CENTER,
                "左侧居中",
                pl.horizontal == HorizontalAnchor::Left && pl.vertical == VerticalAnchor::Center,
            ),
            (
                DOCK_POS_RIGHT_CENTER,
                "右侧居中",
                pl.horizontal == HorizontalAnchor::Right && pl.vertical == VerticalAnchor::Center,
            ),
            (
                DOCK_POS_SCREEN_CENTER,
                "屏幕中心",
                pl.horizontal == HorizontalAnchor::Center && pl.vertical == VerticalAnchor::Center,
            ),
            (
                DOCK_POS_FREE,
                "自由定位",
                pl.horizontal == HorizontalAnchor::Free && pl.vertical == VerticalAnchor::Free,
            ),
        ];
        for (id, text, checked) in items {
            let flags = if checked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(sub, MF_STRING | flags, id, PCWSTR(wide(text).as_ptr()));
        }
        let _ = AppendMenuW(sub, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            sub,
            MF_STRING | if pl.snap { MF_CHECKED } else { MF_UNCHECKED },
            DOCK_POS_SNAP,
            PCWSTR(wide("智能吸附").as_ptr()),
        );
        let _ = AppendMenuW(sub, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            sub,
            MF_STRING,
            DOCK_POS_RESET,
            PCWSTR(wide("重置位置").as_ptr()),
        );
        let _ = InsertMenuW(
            menu,
            2,
            MF_BYPOSITION | MF_POPUP,
            sub.0 as usize,
            windows::core::w!("Dock 位置"),
        );
    }
    Some(menu)
}

unsafe fn build_menu(locked: bool) -> Option<HMENU> {
    let Ok(menu) = CreatePopupMenu() else {
        return None;
    };
    let icons_hidden = desktop_view().and_then(|view| desktop_icons_hidden(&view));
    let _ = AppendMenuW(menu, MF_STRING, SETTINGS, PCWSTR(wide("设置").as_ptr()));
    if let Ok(sub) = CreatePopupMenu() {
        let s = theme::STYLE.get();
        for (i, p) in theme::PRESETS.iter().enumerate() {
            let flags = if s.custom == 0 && s.preset == p.id {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            let _ = AppendMenuW(sub, flags, theme::PRESET + i, PCWSTR(wide(p.name).as_ptr()));
        }
        CUSTOMS.with_borrow(|v| {
            if !v.is_empty() {
                let _ = AppendMenuW(sub, MF_SEPARATOR, 0, PCWSTR::null());
            }
            for (i, _) in v.iter().enumerate() {
                let _ = AppendMenuW(
                    sub,
                    if s.custom as usize == i + 1 {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
                    theme::CUSTOM + i,
                    PCWSTR(wide(&format!("自定义 {}", i + 1)).as_ptr()),
                );
            }
        });
        let _ = AppendMenuW(
            menu,
            MF_POPUP,
            sub.0 as usize,
            windows::core::w!("Dock 主题"),
        );
    }
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        MENU_LOCK,
        PCWSTR(
            wide(if locked {
                "解锁位置"
            } else {
                "锁定位置"
            })
            .as_ptr(),
        ),
    );
    let (icons_label, icons_flags) = match &icons_hidden {
        Ok(true) => ("显示桌面图标", MF_STRING),
        Ok(false) => ("隐藏桌面图标", MF_STRING),
        Err(_) => ("桌面图标状态不可用", MF_STRING | MF_GRAYED),
    };
    let _ = AppendMenuW(
        menu,
        icons_flags,
        MENU_DESKTOP_ICONS,
        PCWSTR(wide(icons_label).as_ptr()),
    );
    let _ = AppendMenuW(menu, MF_STRING, MENU_EXIT, PCWSTR(wide("退出").as_ptr()));
    Some(menu)
}

unsafe fn show_tray_menu(owner: HWND, menu: HMENU, dock: HWND, locked: bool) {
    let mut point = POINT::default();
    let _ = GetCursorPos(&mut point);
    let _ = SetForegroundWindow(owner);
    let icons = menu::icons(menu, GetDpiForWindow(dock).max(96), locked);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        Some(0),
        owner,
        None,
    )
    .0;
    let _ = DestroyMenu(menu);
    for icon in icons {
        let _ = windows::Win32::Graphics::Gdi::DeleteObject(icon.into());
    }
    let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
    if command > 0 {
        let _ = PostMessageW(
            Some(engine_window()),
            WM_COMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        );
    }
}

const CONFIG: usize = 23;
const FILES: [&str; 4] = ["settings.json", "apps.json", "themes.json", "engine.json"];
fn config_pointer(exe: &Path) -> std::io::Result<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    exe.to_string_lossy().to_lowercase().hash(&mut hash);
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| std::io::Error::other("缺少本地应用数据目录"))?;
    Ok(PathBuf::from(base)
        .join("Ymin Dock")
        .join(format!("{:016x}.json", hash.finish())))
}
fn copy_config(from: &Path, to: &Path) -> std::io::Result<()> {
    if from == to {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for name in FILES {
        if to.join(name).try_exists()? {
            return Err(std::io::Error::other("目标目录已有配置，请选择其他目录"));
        }
    }
    let mut created = Vec::new();
    let result = (|| {
        for name in FILES {
            let source = from.join(name);
            if !source.try_exists()? {
                continue;
            }
            let dest = to.join(name);
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&dest)?;
            created.push(dest);
            std::io::copy(&mut fs::File::open(source)?, &mut file)?;
        }
        Ok(())
    })();
    if result.is_err() {
        for path in created {
            let _ = fs::remove_file(path);
        }
    }
    result
}
fn config_directory() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let root = exe
        .parent()
        .ok_or_else(|| std::io::Error::other("无法定位程序目录"))?;
    let default = root.join(".ymin-dock");
    for candidate in [&exe, &root.join("ymin-dock.exe")] {
        if let Ok(pointer) = config_pointer(candidate) {
            if pointer.try_exists()? {
                let dir: PathBuf = serde_json::from_slice(&fs::read(pointer)?)?;
                if !dir.is_absolute() || !dir.is_dir() {
                    return Err(std::io::Error::other(format!(
                        "配置目录不可用 {}",
                        dir.display()
                    )));
                }
                return Ok(dir);
            }
        }
    }
    if FILES.iter().any(|name| default.join(name).is_file()) {
        return Ok(default);
    }
    let mut candidates = Vec::new();
    if root.file_name().is_some_and(|v| v == "dist") {
        if let Some(parent) = root.parent() {
            candidates.push(parent.join(".ymin-dock"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(".ymin-dock"));
    }
    let old = candidates
        .into_iter()
        .find(|dir| FILES.iter().any(|name| dir.join(name).is_file()));
    let target = if fs::create_dir_all(&default).is_ok() {
        default
    } else {
        let pointer = config_pointer(&exe)?;
        let fallback = pointer.with_extension("data");
        if FILES.iter().any(|name| fallback.join(name).is_file()) {
            return Ok(fallback);
        }
        fs::create_dir_all(&fallback)?;
        fallback
    };
    if let Some(source) = old {
        copy_config(&source, &target)?;
    }
    Ok(target)
}
unsafe fn choose_directory(h: HWND) -> windows::core::Result<Option<PathBuf>> {
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS};
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    dialog.SetTitle(windows::core::w!("选择配置目录的上级文件夹"))?;
    dialog
        .SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR)?;
    if dialog.Show(Some(h)).is_err() {
        return Ok(None);
    }
    let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let value = path.to_string();
    CoTaskMemFree(Some(path.0.cast()));
    Ok(Some(PathBuf::from(value?).join(".ymin-dock")))
}
fn change_directory(state: &mut AppState, dir: PathBuf) -> std::io::Result<()> {
    if dir == state.config_dir {
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let pointer = config_pointer(&exe)?;
    copy_config(&state.config_dir, &dir)?;
    let parent = pointer
        .parent()
        .ok_or_else(|| std::io::Error::other("无法定位路径设置"))?;
    let name = pointer
        .file_name()
        .ok_or_else(|| std::io::Error::other("无法定位路径设置"))?
        .to_string_lossy();
    write_json(parent, &name, &dir)?;
    state.config_dir = dir;
    manager::set_directory(&state.config_dir);
    Ok(())
}
unsafe fn pick_shortcut(hwnd: HWND) -> windows::core::Result<Option<PathBuf>> {
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    let title = wide("选择要添加到 Ymin Engine 的应用或快捷方式");
    dialog.SetTitle(PCWSTR(title.as_ptr()))?;
    dialog.SetOptions(
        FOS_NODEREFERENCELINKS | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR,
    )?;
    if dialog.Show(Some(hwnd)).is_err() {
        return Ok(None);
    }
    let item = dialog.GetResult()?;
    let display = item.GetDisplayName(SIGDN_FILESYSPATH)?;
    let value = display.to_string()?;
    CoTaskMemFree(Some(display.0 as *const c_void));
    Ok(Some(PathBuf::from(value)))
}

unsafe fn launch(target: &str) {
    let operation = wide("open");
    let file = wide(target);
    ShellExecuteW(
        None,
        PCWSTR(operation.as_ptr()),
        PCWSTR(file.as_ptr()),
        PCWSTR::null(),
        PCWSTR::null(),
        SW_SHOWNORMAL,
    );
}

#[cfg(target_env = "msvc")]
unsafe fn load_tray_icon() -> (HICON, bool) {
    let icon = LoadImageW(
        GetModuleHandleW(None).ok().map(Into::into),
        PCWSTR(1 as *const u16),
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_DEFAULTCOLOR,
    );
    match icon {
        Ok(i) => (HICON(i.0), true),
        Err(_) => (LoadIconW(None, IDI_APPLICATION).unwrap_or_default(), false),
    }
}
#[cfg(not(target_env = "msvc"))]
unsafe fn load_tray_icon() -> (windows::Win32::UI::WindowsAndMessaging::HICON, bool) {
    if EMBEDDED_ICO.len() >= 6 {
        let count = u16::from_le_bytes([EMBEDDED_ICO[4], EMBEDDED_ICO[5]]) as usize;
        for index in 0..count {
            let entry = 6 + index * 16;
            if entry + 16 > EMBEDDED_ICO.len() {
                break;
            }
            let size = if EMBEDDED_ICO[entry] == 0 {
                256
            } else {
                EMBEDDED_ICO[entry] as u32
            };
            if size != 32 {
                continue;
            }
            let length = u32::from_le_bytes(EMBEDDED_ICO[entry + 8..entry + 12].try_into().unwrap())
                as usize;
            let offset =
                u32::from_le_bytes(EMBEDDED_ICO[entry + 12..entry + 16].try_into().unwrap())
                    as usize;
            if offset + length <= EMBEDDED_ICO.len() {
                if let Ok(icon) = CreateIconFromResourceEx(
                    &EMBEDDED_ICO[offset..offset + length],
                    true,
                    0x0003_0000,
                    32,
                    32,
                    LR_DEFAULTCOLOR,
                ) {
                    return (icon, true);
                }
            }
        }
    }
    (LoadIconW(None, IDI_APPLICATION).unwrap_or_default(), false)
}

unsafe fn add_tray_icon(
    hwnd: HWND,
    icon: windows::Win32::UI::WindowsAndMessaging::HICON,
) -> windows::core::Result<()> {
    let mut data = tray_data(hwnd, icon);
    Shell_NotifyIconW(NIM_ADD, &mut data).ok()
}

fn tray_data(hwnd: HWND, icon: windows::Win32::UI::WindowsAndMessaging::HICON) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = TRAY_CALLBACK;
    data.hIcon = icon;
    let tip = wide("Ymin Engine");
    for (out, value) in data.szTip.iter_mut().zip(tip.iter()) {
        *out = *value;
    }
    data
}

unsafe fn attach_to_desktop(hwnd: HWND) {
    let progman_name = wide("Progman");
    if let Ok(progman) = FindWindowW(PCWSTR(progman_name.as_ptr()), PCWSTR::null()) {
        SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, progman.0 as isize);
    }
}

unsafe fn keep_at_bottom(hwnd: HWND) {
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_BOTTOM),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
    );
}

fn item_layout(count: usize, width: i32) -> (f32, f32) {
    let width = width as f32;
    let slot =
        ((width - 4.0 * padding()) / count.max(1) as f32).min(metrics().icon + metrics().gap);
    (slot, (width - slot * count as f32) * 0.5)
}

fn base_rect(count: usize, width: i32) -> D2D_RECT_F {
    let (slot, _) = item_layout(count, width);
    let base_width =
        (slot * count as f32 + 2.0 * padding()).max(if count == 0 { 212.0 } else { 112.0 });
    let left = (width as f32 - base_width) * 0.5;
    D2D_RECT_F {
        left,
        top: BASE_BOTTOM - (metrics().icon + 20.0),
        right: left + base_width,
        bottom: BASE_BOTTOM,
    }
}

fn inside_base(point: POINT, count: usize, width: i32) -> bool {
    let rect = base_rect(count, width);
    let (x, y) = (point.x as f32, point.y as f32);
    if x < rect.left || x >= rect.right || y < rect.top || y >= rect.bottom {
        return false;
    }
    let radius = theme::dock_radius(rect.bottom - rect.top);
    let dx = x - x.clamp(rect.left + radius, rect.right - radius);
    let dy = y - y.clamp(rect.top + radius, rect.bottom - radius);
    dx * dx + dy * dy <= radius * radius
}

fn hit_item(point: POINT, count: usize, width: i32) -> Option<usize> {
    if count == 0 || point.y < 4 || point.y > BASE_BOTTOM as i32 {
        return None;
    }
    let (slot_width, left) = item_layout(count, width);
    let index = ((point.x as f32 - left) / slot_width).floor() as isize;
    if index >= 0 && (index as usize) < count {
        Some(index as usize)
    } else {
        None
    }
}

fn low_signed(value: isize) -> i32 {
    (value as u16 as i16) as i32
}
fn high_signed(value: isize) -> i32 {
    ((value >> 16) as u16 as i16) as i32
}

fn default_items() -> Vec<DockItem> {
    vec![
        DockItem {
            name: "文件管理器".into(),
            target: "explorer.exe".into(),
            icon: String::new(),
        },
        DockItem {
            name: "记事本".into(),
            target: "notepad.exe".into(),
            icon: String::new(),
        },
        DockItem {
            name: "Edge".into(),
            target: "msedge.exe".into(),
            icon: String::new(),
        },
    ]
}

fn load_preferences(dir: &Path) -> Preferences {
    let mut pref = match fs::read(dir.join("settings.json")) {
        Ok(bytes) => {
            serde_json::from_slice::<Preferences>(&bytes).unwrap_or_else(|_| Preferences {
                schema_version: u32::MAX,
                ..Default::default()
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Preferences::default(),
        Err(_) => Preferences {
            schema_version: u32::MAX,
            ..Default::default()
        },
    };
    if pref.style.dark.is_none() {
        pref.style = theme::legacy(pref.style);
    }
    if pref.schema_version < 2 {
        pref.schema_version = 2;
    }
    theme::validate(&mut pref.style);
    pref
}
fn write_json(dir: &Path, name: &str, data: &impl Serialize) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{name}.tmp"));
    use std::io::Write;
    let mut file = fs::File::create(&temp)?;
    file.write_all(&serde_json::to_vec_pretty(data)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, dir.join(name))
}
thread_local! {static CUSTOMS:std::cell::RefCell<Vec<theme::Style>>=Default::default();}
fn save_items(state: &AppState) {
    unsafe {
        running::refresh(&state.items);
        manager::refresh(state.items.clone());
    }
    if config::save(state).is_err() {
        unsafe {
            manager::set_save_error();
        }
    }
}

fn save_preferences(state: &AppState) {
    if state.preferences.schema_version == 2 {
        let _ = config::save(state);
    }
}
fn update_preferences(state: &mut AppState, next: Preferences) {
    let result = next.schema_version == 2 && config::commit(state, &next).is_ok();
    if result {
        let dock_changed = state.preferences.style.dock_changed(next.style);
        state.preferences = next;
        theme::apply(state.preferences.style);
        if dock_changed && let Some(renderer) = &state.renderer {
            unsafe {
                renderer.apply_theme();
            }
        }
        unsafe {
            relayout_dock(state, dock_window());
            let _ = KillTimer(Some(dock_window()), 3);
            hide_dock_tip();
            manager::set_preferences(&state.preferences);
            widgets::restore();
        }
    } else {
        unsafe {
            theme::apply(state.preferences.style);
            if let Some(renderer) = &state.renderer {
                renderer.apply_theme();
            }
            manager::set_save_error();
        }
    }
}

unsafe fn startup_shortcut() -> windows::core::Result<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Startup, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    let path = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None)?;
    let result = path.to_string();
    CoTaskMemFree(Some(path.0.cast()));
    Ok(PathBuf::from(result?).join("Ymin Engine.lnk"))
}

unsafe fn migrate_startup() -> windows::core::Result<()> {
    use windows::Win32::System::Com::IPersistFile;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let path = startup_shortcut()?;
    let old = path.with_file_name("Ymin Dock.lnk");
    if !old.exists() || path.exists() {
        return Ok(());
    }
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    let file: IPersistFile = link.cast()?;
    file.Load(
        PCWSTR(wide(&old.to_string_lossy()).as_ptr()),
        windows::Win32::System::Com::STGM_READ,
    )?;
    let mut buffer = [0u16; 1024];
    link.GetPath(&mut buffer, std::ptr::null_mut(), 0)?;
    let target = PathBuf::from(String::from_utf16_lossy(
        &buffer[..buffer.iter().position(|n| *n == 0).unwrap_or(buffer.len())],
    ));
    let exe = std::env::current_exe()?;
    if target != exe.with_file_name("ymin-dock.exe") {
        return Ok(());
    }
    link.SetPath(PCWSTR(wide(&exe.to_string_lossy()).as_ptr()))?;
    file.Save(PCWSTR(wide(&path.to_string_lossy()).as_ptr()), true)?;
    if path.exists() {
        fs::remove_file(old)?
    }
    Ok(())
}
unsafe fn startup_enabled() -> windows::core::Result<bool> {
    Ok(startup_shortcut()?.try_exists()?)
}

unsafe fn set_startup(enabled: bool) -> windows::core::Result<()> {
    use windows::Win32::{
        System::Com::IPersistFile,
        UI::Shell::{IShellLinkW, ShellLink},
    };
    let shortcut = startup_shortcut()?;
    if enabled {
        let exe = std::env::current_exe()?;
        let cwd = exe.parent().unwrap_or(Path::new("."));
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(&exe.to_string_lossy()).as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(wide(&cwd.to_string_lossy()).as_ptr()))?;
        let file: IPersistFile = link.cast()?;
        file.Save(PCWSTR(wide(&shortcut.to_string_lossy()).as_ptr()), true)?;
    } else {
        match fs::remove_file(shortcut) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

pub fn show_error(message: &str) {
    unsafe {
        let title = wide("Ymin Engine");
        let body = wide(message);
        MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_ICONERROR | MB_OK,
        );
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn desktop_view() -> windows::core::Result<windows::Win32::UI::Shell::IFolderView2> {
    use windows::Win32::{
        System::{
            Com::{CLSCTX_LOCAL_SERVER, IServiceProvider},
            Variant::VARIANT,
        },
        UI::Shell::{
            IShellBrowser, IShellWindows, SID_STopLevelBrowser, SWC_DESKTOP, SWFO_NEEDDISPATCH,
            ShellWindows,
        },
    };
    let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
    let empty = VARIANT::default();
    let mut handle = 0;
    let provider: IServiceProvider = shell
        .FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut handle, SWFO_NEEDDISPATCH)?
        .cast()?;
    let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
    browser.QueryActiveShellView()?.cast()
}

const DESKTOP_NO_ICONS: u32 = windows::Win32::UI::Shell::FWF_NOICONS.0 as u32;

unsafe fn desktop_icons_hidden(
    view: &windows::Win32::UI::Shell::IFolderView2,
) -> windows::core::Result<bool> {
    Ok(view.GetCurrentFolderFlags()? & DESKTOP_NO_ICONS != 0)
}

unsafe fn toggle_desktop_icons() -> windows::core::Result<()> {
    let view = desktop_view()?;
    let hidden = desktop_icons_hidden(&view)?;
    view.SetCurrentFolderFlags(DESKTOP_NO_ICONS, if hidden { 0 } else { DESKTOP_NO_ICONS })
}

unsafe fn desktop_icons(hidden: bool) -> windows::core::Result<bool> {
    let view = desktop_view()?;
    if desktop_icons_hidden(&view)? == hidden {
        return Ok(false);
    }
    view.SetCurrentFolderFlags(DESKTOP_NO_ICONS, if hidden { DESKTOP_NO_ICONS } else { 0 })?;
    Ok(true)
}

unsafe fn shell_app_icon(target: &str, pixels: u32) -> Option<HICON> {
    use windows::Win32::UI::Shell::{SHDefExtractIconW, SHGFI_ICONLOCATION};
    use windows::Win32::UI::{
        Controls::{IImageList, ILD_TRANSPARENT},
        Shell::{
            SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX, SHGetFileInfoW,
            SHGetImageList, SHIL_EXTRALARGE,
        },
    };
    let system_path = if target.eq_ignore_ascii_case("msedge.exe") {
        ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|root| PathBuf::from(root).join("Microsoft/Edge/Application/msedge.exe"))
            .find(|path| path.is_file())
    } else {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .into_iter()
            .flat_map(|root| [root.join("System32").join(target), root.join(target)])
            .find(|path| path.is_file())
    };
    let target = system_path
        .as_deref()
        .and_then(std::path::Path::to_str)
        .unwrap_or(target);
    let mut info = SHFILEINFOW::default();
    // Ask Shell for the actual resource, including custom .lnk icon indices.
    // This avoids upscaling the fixed 48px image list on high-DPI monitors.
    let path = wide(target);
    let resource = if target.to_ascii_lowercase().ends_with(".exe") {
        Some((PCWSTR(path.as_ptr()), 0))
    } else if SHGetFileInfoW(
        PCWSTR(path.as_ptr()),
        Default::default(),
        Some(&mut info),
        size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICONLOCATION,
    ) != 0
        && info.szDisplayName[0] != 0
    {
        Some((PCWSTR(info.szDisplayName.as_ptr()), info.iIcon))
    } else {
        None
    };
    if let Some((file, index)) = resource {
        let mut icon = HICON::default();
        if SHDefExtractIconW(file, index, 0, Some(&mut icon), None, pixels).is_ok()
            && !icon.is_invalid()
        {
            return Some(icon);
        }
    }
    info = SHFILEINFOW::default();
    let found = SHGetFileInfoW(
        PCWSTR(wide(target).as_ptr()),
        Default::default(),
        Some(&mut info),
        size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_LARGEICON | SHGFI_SYSICONINDEX,
    );
    let larger_icon = (found != 0)
        .then(|| {
            SHGetImageList::<IImageList>(SHIL_EXTRALARGE as i32)
                .and_then(|list| list.GetIcon(info.iIcon, ILD_TRANSPARENT.0))
                .ok()
        })
        .flatten();
    if let Some(larger_icon) = larger_icon {
        if !info.hIcon.is_invalid() {
            let _ = DestroyIcon(info.hIcon);
        }
        info.hIcon = larger_icon;
    }
    if !info.hIcon.is_invalid() {
        Some(info.hIcon)
    } else {
        CopyIcon(LoadIconW(None, IDI_APPLICATION).ok()?).ok()
    }
}
