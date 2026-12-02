//! Custom Windows 11 title bar: menus and the model name drawn by egui, native window
//! behaviour (drag, snap, resize, snap layouts) through `WM_NCHITTEST`.
//!
//! winit creates the window undecorated but keeps `WS_CAPTION | WS_SIZEBOX | WS_MAXIMIZEBOX |
//! WS_SYSMENU` for Aero Snap. A window subclass then:
//! - answers `WM_NCCALCSIZE` the way Windows Terminal and Chromium do: only the caption is
//!   removed, the native (invisible) frame stays on the left, right and bottom. Windows 11
//!   shows snap layouts only for windows that keep that frame;
//! - answers `WM_NCHITTEST` from the geometry the UI publishes every frame: caption,
//!   top resize band, maximize button (`HTMAXBUTTON`, for snap layouts).

use crate::app::ViewerApp;
use crate::theme::{self, Palette};
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::UI::Shell::{ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const HEIGHT: f32 = 40.0;
/// Width of a caption button, as in Windows.
pub const BUTTON_W: f32 = 46.0;

/// Where egui windows may go: never under the title bar, whose clicks drag the window.
pub fn below_title_bar(ctx: &egui::Context) -> Rect {
    let mut r = ctx.content_rect();
    r.min.y += HEIGHT;
    r
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn to_px(r: Rect, ppp: f32) -> PxRect {
    let f = |v: f32| (v * ppp).round() as i32;
    PxRect { l: f(r.min.x), t: f(r.min.y), r: f(r.max.x), b: f(r.max.y) }
}

/// Windows-style 10 pt caption glyph with whole-pixel strokes.
fn paint_glyph(painter: &egui::Painter, center: Pos2, glyph: Glyph, color: Color32) {
    let ppp = painter.pixels_per_point();
    let s = Stroke::new(ppp.round().max(1.0) / ppp, color);
    let snap = |x: f32| painter.round_to_pixel_center(x);
    let p = |dx: f32, dy: f32| pos2(snap(center.x + dx), snap(center.y + dy));
    let h = 5.0;
    match glyph {
        Glyph::Minimize => {
            painter.line_segment([p(-h, 0.0), p(h, 0.0)], s);
        }
        Glyph::Maximize => {
            painter.rect_stroke(Rect::from_min_max(p(-h, -h), p(h, h)), 1.0, s, StrokeKind::Middle);
        }
        Glyph::Restore => {
            painter.rect_stroke(Rect::from_min_max(p(-h, -h + 2.0), p(h - 2.0, h)), 1.0, s, StrokeKind::Middle);
            painter.add(egui::Shape::line(vec![p(-h + 2.0, -h + 2.0), p(-h + 2.0, -h), p(h, -h), p(h, h - 2.0), p(h - 2.0, h - 2.0)], s));
        }
        Glyph::Close => {
            painter.line_segment([pos2(center.x - h, center.y - h), pos2(center.x + h, center.y + h)], s);
            painter.line_segment([pos2(center.x + h, center.y - h), pos2(center.x - h, center.y + h)], s);
        }
    }
}

/// Paints one caption button; `close` gets the red hover of Windows.
fn paint_caption(ui: &egui::Ui, rect: Rect, glyph: Glyph, hovered: bool, pressed: bool, fg: Color32, p: &Palette) {
    let close = glyph == Glyph::Close;
    let (fill, color) = match (close, hovered, pressed) {
        (true, true, true) => (Color32::from_rgba_unmultiplied(0xC4, 0x2B, 0x1C, 0xE6), Color32::WHITE),
        (true, true, false) => (p.close_hover, Color32::WHITE),
        (false, _, true) => (p.subtle_pressed, p.text_secondary),
        (false, true, false) => (p.subtle_hover, fg),
        _ => (Color32::TRANSPARENT, fg),
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    paint_glyph(ui.painter(), rect.center(), glyph, color);
}

impl ViewerApp {
    /// The window's title bar: icon, menus, model name, caption buttons.
    pub fn title_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = theme::palette_of(ctx);
        egui::Panel::top("title_bar")
            .exact_size(HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(p.bg_base))
            .show(ui, |ui| self.title_bar_contents(ui, ctx, &p));
    }

    fn title_bar_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let bar = ui.max_rect();
        let ppp = ctx.pixels_per_point();
        let (focused, maximized, fullscreen) = ctx.input(|i| {
            let v = i.viewport();
            (v.focused.unwrap_or(true), v.maximized.unwrap_or(false), v.fullscreen.unwrap_or(false))
        });
        let fg = if focused { p.text } else { p.text_tertiary };
        let mut layout = HitLayout { bar: to_px(bar, ppp), ..Default::default() };

        let icon_cell = Rect::from_min_size(bar.min, vec2(HEIGHT, HEIGHT));
        if let Some(tex) = &self.app_icon {
            egui::Image::new((tex.id(), vec2(16.0, 16.0))).paint_at(ui, Rect::from_center_size(icon_cell.center(), vec2(16.0, 16.0)));
        }
        layout.sys_menu = to_px(icon_cell, ppp);

        // Full screen (F11) has no window to minimize, maximize or drag: no caption buttons.
        let buttons_w = if fullscreen { 0.0 } else { 3.0 * BUTTON_W };
        let buttons_left = bar.max.x - buttons_w;
        if !fullscreen {
            Self::caption_buttons(ui, ctx, bar, maximized, fg, p, &mut layout);
        }

        let menu_area = Rect::from_min_max(pos2(icon_cell.max.x, bar.min.y), pos2(buttons_left, bar.max.y));
        let menus_right = ui
            .scope_builder(egui::UiBuilder::new().max_rect(menu_area).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                egui::MenuBar::new()
                    .ui(ui, |ui| {
                        self.menu_file(ui, ctx);
                        self.menu_view(ui);
                        self.menu_help(ui, ctx);
                        ui.cursor().min.x - ui.spacing().item_spacing.x
                    })
                    .inner
            })
            .inner;
        layout.interactive.push(to_px(Rect::from_min_max(menu_area.min, pos2(menus_right, bar.max.y)), ppp));

        let text = title_for(self.current_path().as_deref(), self.is_loading().map(|(p, _)| p));
        let font = egui::FontId::proportional(12.0);
        let full_w = ui.painter().layout_no_wrap(text.clone(), font.clone(), fg).size().x;
        let (x, w) = place_title(bar.width(), full_w, menus_right + 12.0, buttons_left - 12.0);
        if w > 0.0 {
            let mut job = egui::text::LayoutJob::simple_singleline(text, font, fg);
            job.wrap = egui::text::TextWrapping { max_width: w, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(pos2(x, bar.center().y - galley.size().y * 0.5), galley, fg);
        }

        // Open menus, dialogs and tooltips over the bar take clicks instead of dragging the window.
        ctx.memory(|m| {
            for layer in m.areas().visible_layer_ids() {
                if layer.order != egui::Order::Background
                    && let Some(r) = m.area_rect(layer.id)
                    && r.intersects(bar)
                {
                    layout.interactive.push(to_px(r.intersect(bar), ppp));
                }
            }
        });
        publish(layout);
    }

    /// Minimize, maximize / restore and close at the right end of the bar.
    fn caption_buttons(
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        bar: Rect,
        maximized: bool,
        fg: Color32,
        p: &Palette,
        layout: &mut HitLayout,
    ) {
        let ppp = ctx.pixels_per_point();
        let close = Rect::from_min_max(pos2(bar.max.x - BUTTON_W, bar.min.y), bar.max);
        let max = close.translate(vec2(-BUTTON_W, 0.0));
        let min = max.translate(vec2(-BUTTON_W, 0.0));
        let r_min = ui.interact(min, egui::Id::unique("caption_min"), egui::Sense::click());
        let r_max = ui.interact(max, egui::Id::unique("caption_max"), egui::Sense::click());
        let r_close = ui.interact(close, egui::Id::unique("caption_close"), egui::Sense::click());
        paint_caption(ui, min, Glyph::Minimize, r_min.hovered(), r_min.is_pointer_button_down_on(), fg, p);
        let max_glyph = if maximized { Glyph::Restore } else { Glyph::Maximize };
        let (max_hover, max_down) = (max_hovered() || r_max.hovered(), max_pressed() || r_max.is_pointer_button_down_on());
        paint_caption(ui, max, max_glyph, max_hover, max_down, fg, p);
        paint_caption(ui, close, Glyph::Close, r_close.hovered(), r_close.is_pointer_button_down_on(), fg, p);
        if r_min.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        // Normally the subclass handles this button natively; this covers a missing subclass.
        if r_max.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        if r_close.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        layout.max_button = to_px(max, ppp);
        layout.interactive.extend([to_px(min, ppp), to_px(close, ppp)]);
    }
}

/// Rectangle in physical client pixels, right and bottom exclusive.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct PxRect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl PxRect {
    const EMPTY: PxRect = PxRect { l: 0, t: 0, r: 0, b: 0 };

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }
}

/// What the title bar looks like this frame, in physical client pixels.
#[derive(Clone, Default, Debug)]
pub struct HitLayout {
    /// The whole title bar; what is not covered by the rects below drags the window.
    pub bar: PxRect,
    /// App icon: click opens the system menu, double-click closes, as in any Windows app.
    pub sys_menu: PxRect,
    /// Maximize button: reported as `HTMAXBUTTON` so Windows 11 shows snap layouts.
    pub max_button: PxRect,
    /// Menus and the other caption buttons, handled by egui.
    pub interactive: Vec<PxRect>,
}

/// How the window is shown, as far as hit testing cares.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Frame {
    Normal,
    Maximized,
    /// F11: winit drops the frame styles, the window covers the monitor.
    Fullscreen,
}

/// Windows hit-test code for a point in client coordinates. Points left of, right of or
/// below the client area are on the native frame; `border` is the resize band that
/// replaces the missing top frame (and the size of the corner zones).
pub fn hit_test(x: i32, y: i32, w: i32, h: i32, border: i32, frame: Frame, l: &HitLayout) -> u32 {
    if frame == Frame::Fullscreen {
        return HTCLIENT;
    }
    if frame == Frame::Normal {
        let corner = 2 * border;
        let (top, near_t, near_b) = (y < border, y < corner, y >= h - corner);
        let (near_l, near_r) = (x < corner, x >= w - corner);
        if x < 0 {
            return if near_t {
                HTTOPLEFT
            } else if near_b {
                HTBOTTOMLEFT
            } else {
                HTLEFT
            };
        }
        if x >= w {
            return if near_t {
                HTTOPRIGHT
            } else if near_b {
                HTBOTTOMRIGHT
            } else {
                HTRIGHT
            };
        }
        if y >= h {
            return if near_l {
                HTBOTTOMLEFT
            } else if near_r {
                HTBOTTOMRIGHT
            } else {
                HTBOTTOM
            };
        }
        if top {
            return if near_l {
                HTTOPLEFT
            } else if near_r {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
    }
    if l.max_button.contains(x, y) {
        HTMAXBUTTON
    } else if l.sys_menu.contains(x, y) {
        HTSYSMENU
    } else if l.interactive.iter().any(|r| r.contains(x, y)) {
        HTCLIENT
    } else if l.bar.contains(x, y) {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

/// Text in the middle of the title bar.
pub fn title_for(open: Option<&std::path::Path>, loading: Option<&std::path::Path>) -> String {
    let name = |p: &std::path::Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match (loading, open) {
        (Some(p), _) => format!("{} {}…", crate::i18n::tr("Загрузка", "Loading"), name(p)),
        (None, Some(p)) => name(p),
        (None, None) => "3DViewer".into(),
    }
}

/// Left edge and width for the title: centred on the window, pushed inside
/// `left..right` when it would touch the menus or the buttons, cut to fit when too long.
pub fn place_title(window_w: f32, text_w: f32, left: f32, right: f32) -> (f32, f32) {
    let avail = (right - left).max(0.0);
    if text_w >= avail {
        return (left, avail);
    }
    (((window_w - text_w) * 0.5).clamp(left, right - text_w), text_w)
}

static LAYOUT: Mutex<HitLayout> =
    Mutex::new(HitLayout { bar: PxRect::EMPTY, sys_menu: PxRect::EMPTY, max_button: PxRect::EMPTY, interactive: Vec::new() });
static MAX_HOVERED: AtomicBool = AtomicBool::new(false);
static MAX_PRESSED: AtomicBool = AtomicBool::new(false);
static CTX: OnceLock<egui::Context> = OnceLock::new();

pub fn publish(l: HitLayout) {
    *LAYOUT.lock().unwrap_or_else(|e| e.into_inner()) = l;
}

/// The pointer is over the maximize button (it gets non-client messages, not egui events).
pub fn max_hovered() -> bool {
    MAX_HOVERED.load(Ordering::Relaxed)
}

pub fn max_pressed() -> bool {
    MAX_PRESSED.load(Ordering::Relaxed)
}

fn frame_size(hwnd: HWND) -> (i32, i32) {
    // SAFETY: plain Win32 calls.
    unsafe {
        let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd);
        let metric = |m| windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi(m, dpi);
        let pad = metric(SM_CXPADDEDBORDER);
        (metric(SM_CXSIZEFRAME) + pad, metric(SM_CYSIZEFRAME) + pad)
    }
}

/// Window size that gives back the native frame (both sides and the bottom; the top frame
/// is removed) without changing the client size.
pub fn grown_size(w: i32, h: i32, (fx, fy): (i32, i32)) -> (i32, i32) {
    (w + 2 * fx, h + fy)
}

/// A maximized window over an auto-hide taskbar would cover the whole monitor and the shell
/// would take it for a full-screen app and never pop the taskbar up. Windows Terminal and
/// Chromium leave the taskbar's edge free; `edges` is indexed by `ABE_LEFT..ABE_BOTTOM`.
pub fn autohide_inset(mut rc: RECT, edges: [bool; 4]) -> RECT {
    const GAP: i32 = 2;
    if edges[ABE_LEFT as usize] {
        rc.left += GAP;
    }
    if edges[ABE_TOP as usize] {
        rc.top += GAP;
    }
    if edges[ABE_RIGHT as usize] {
        rc.right -= GAP;
    }
    if edges[ABE_BOTTOM as usize] {
        rc.bottom -= GAP;
    }
    rc
}

/// Edges of `hwnd`'s monitor that have an auto-hide taskbar.
fn autohide_edges(hwnd: HWND) -> [bool; 4] {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows_sys::Win32::UI::Shell::{ABM_GETAUTOHIDEBAREX, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
    let mut edges = [false; 4];
    // SAFETY: plain Win32 calls with properly sized structs.
    unsafe {
        let mut abd: APPBARDATA = std::mem::zeroed();
        abd.cbSize = size_of::<APPBARDATA>() as u32;
        if SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32 & ABS_AUTOHIDE == 0 {
            return edges;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return edges;
        }
        for edge in [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM] {
            abd.uEdge = edge;
            abd.rc = mi.rcMonitor;
            edges[edge as usize] = SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut abd) != 0;
        }
    }
    edges
}

/// The window has its frame styles, i.e. it is not in winit's borderless full screen.
fn has_frame(hwnd: HWND) -> bool {
    // SAFETY: plain Win32 call.
    unsafe { GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0 }
}

/// winit sizes the window as if it had no frame (outer = wanted inner size); grow it by the
/// frame so the client gets the size winit meant.
fn give_back_frame(hwnd: HWND, flags: SET_WINDOW_POS_FLAGS) {
    // SAFETY: plain Win32 calls on our own window.
    unsafe {
        let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(hwnd, &mut wr);
        let (w, h) = grown_size(wr.right - wr.left, wr.bottom - wr.top, frame_size(hwnd));
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, w, h, flags | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Hooks the window procedure of the main window and gives it back its native frame.
pub fn install(ctx: &egui::Context, hwnd: isize) {
    let _ = CTX.set(ctx.clone());
    let hwnd = hwnd as HWND;
    // SAFETY: plain Win32 calls on the window this thread owns.
    unsafe {
        windows_sys::Win32::UI::Shell::SetWindowSubclass(hwnd, Some(subclass_proc), 1, 0);
        // winit sized the window as if it had no frame (outer = requested inner size), and
        // eframe restores the outer position and the inner size. Growing the window by the
        // frame keeps both, so neither drifts from run to run.
        if IsZoomed(hwnd) != 0 {
            let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
            wp.length = size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(hwnd, &mut wp) != 0 {
                let n = wp.rcNormalPosition;
                let (w, h) = grown_size(n.right - n.left, n.bottom - n.top, frame_size(hwnd));
                wp.rcNormalPosition.right = n.left + w;
                wp.rcNormalPosition.bottom = n.top + h;
                SetWindowPlacement(hwnd, &wp);
            }
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        } else {
            give_back_frame(hwnd, SWP_FRAMECHANGED);
        }
    }
}

fn repaint() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

/// `"ImmersiveColorSet"`, NUL-terminated.
fn immersive_color_set() -> &'static [u16] {
    static S: OnceLock<Vec<u16>> = OnceLock::new();
    S.get_or_init(|| "ImmersiveColorSet".encode_utf16().chain([0]).collect())
}

/// The `WM_SETTINGCHANGE` that Windows sends when light / dark mode changes.
///
/// # Safety
/// `p` is null or points to a NUL-terminated UTF-16 string.
unsafe fn is_immersive_color_set(p: *const u16) -> bool {
    if p.is_null() {
        return false;
    }
    let want = immersive_color_set();
    // SAFETY: stops at the first mismatch, so it never reads past the string's NUL.
    want.iter().enumerate().all(|(i, &c)| unsafe { *p.add(i) } == c)
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    // SAFETY: everything below is plain Win32 on our own window, called from its window procedure.
    unsafe {
        match msg {
            // Full screen: no frame at all, the client covers the monitor.
            WM_NCCALCSIZE if wparam != 0 && !has_frame(hwnd) => DefWindowProcW(hwnd, msg, wparam, lparam),
            // Remove only the caption: the default frame stays on the other three sides.
            WM_NCCALCSIZE if wparam != 0 => {
                let params = lparam as *mut NCCALCSIZE_PARAMS;
                let top = (*params).rgrc[0].top;
                DefWindowProcW(hwnd, msg, wparam, lparam);
                // A maximized window hangs over the screen edges by the frame width.
                if IsZoomed(hwnd) != 0 {
                    (*params).rgrc[0].top = top + frame_size(hwnd).1;
                    (*params).rgrc[0] = autohide_inset((*params).rgrc[0], autohide_edges(hwnd));
                } else {
                    (*params).rgrc[0].top = top;
                }
                0
            }
            // winit resizes for the new scale as if the window had no frame; give it back.
            WM_DPICHANGED => {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                if has_frame(hwnd) && IsZoomed(hwnd) == 0 {
                    give_back_frame(hwnd, 0);
                }
                r
            }
            WM_NCHITTEST => {
                let mut p = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut p);
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(hwnd, &mut rc);
                let frame = match (has_frame(hwnd), IsZoomed(hwnd) != 0) {
                    (false, _) => Frame::Fullscreen,
                    (true, true) => Frame::Maximized,
                    (true, false) => Frame::Normal,
                };
                let layout = LAYOUT.lock().unwrap_or_else(|e| e.into_inner());
                hit_test(p.x, p.y, rc.right, rc.bottom, frame_size(hwnd).1, frame, &layout) as LRESULT
            }
            WM_NCMOUSEMOVE => {
                let over = wparam as u32 == HTMAXBUTTON;
                if MAX_HOVERED.swap(over, Ordering::Relaxed) != over {
                    repaint();
                }
                // Ask for WM_NCMOUSELEAVE so the hover clears even on fast moves.
                if over {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut t);
                }
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            // Light / dark switch: the app re-reads it from the registry (see `theme::preference`).
            WM_SETTINGCHANGE => {
                if is_immersive_color_set(lparam as *const u16) {
                    crate::theme::notify_system_theme_changed();
                    repaint();
                }
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            WM_NCMOUSELEAVE => {
                MAX_HOVERED.store(false, Ordering::Relaxed);
                MAX_PRESSED.store(false, Ordering::Relaxed);
                repaint();
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            // The default handling would draw a classic caption button.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam as u32 == HTMAXBUTTON => {
                MAX_PRESSED.store(true, Ordering::Relaxed);
                repaint();
                0
            }
            WM_NCLBUTTONUP if wparam as u32 == HTMAXBUTTON => {
                if MAX_PRESSED.swap(false, Ordering::Relaxed) {
                    ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
                }
                repaint();
                0
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(l: i32, t: i32, rr: i32, b: i32) -> PxRect {
        PxRect { l, t, r: rr, b }
    }

    fn layout() -> HitLayout {
        HitLayout {
            bar: r(0, 0, 1000, 40),
            sys_menu: r(8, 8, 32, 32),
            max_button: r(908, 0, 954, 40),
            interactive: vec![r(40, 0, 200, 40), r(862, 0, 908, 40), r(954, 0, 1000, 40)],
        }
    }

    fn hit(x: i32, y: i32, frame: Frame) -> u32 {
        hit_test(x, y, 1000, 700, 8, frame, &layout())
    }

    #[test]
    fn title_text() {
        use std::path::Path;
        assert_eq!(title_for(None, None), "3DViewer");
        assert_eq!(title_for(Some(Path::new("C:/m/tower.glb")), None), "tower.glb");
        // The language is a global another test flips, so accept either.
        let t = title_for(Some(Path::new("C:/m/old.glb")), Some(Path::new("C:/m/new.fbx")));
        assert!(t == "Loading new.fbx…" || t == "Загрузка new.fbx…", "{t}");
    }

    #[test]
    fn recognises_theme_change_notification() {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let theme = wide("ImmersiveColorSet");
        let other = wide("Policy");
        let longer = wide("ImmersiveColorSetX");
        // SAFETY: NUL-terminated buffers that outlive the calls.
        unsafe {
            assert!(is_immersive_color_set(theme.as_ptr()));
            assert!(!is_immersive_color_set(other.as_ptr()));
            assert!(!is_immersive_color_set(longer.as_ptr()));
            assert!(!is_immersive_color_set(std::ptr::null()));
        }
    }

    #[test]
    fn title_is_centred_when_it_fits() {
        assert_eq!(place_title(1000.0, 100.0, 200.0, 860.0), (450.0, 100.0));
    }

    #[test]
    fn title_shifts_away_from_menus() {
        assert_eq!(place_title(1000.0, 300.0, 400.0, 860.0), (400.0, 300.0));
        assert_eq!(place_title(1000.0, 300.0, 100.0, 600.0), (300.0, 300.0));
    }

    #[test]
    fn long_title_takes_the_free_space() {
        assert_eq!(place_title(1000.0, 800.0, 200.0, 860.0), (200.0, 660.0));
        assert_eq!(place_title(480.0, 300.0, 300.0, 250.0), (300.0, 0.0));
    }

    #[test]
    fn title_bar_areas() {
        assert_eq!(hit(500, 20, Frame::Normal), HTCAPTION);
        assert_eq!(hit(100, 20, Frame::Normal), HTCLIENT);
        assert_eq!(hit(930, 20, Frame::Normal), HTMAXBUTTON);
        assert_eq!(hit(20, 20, Frame::Normal), HTSYSMENU);
        assert_eq!(hit(500, 300, Frame::Normal), HTCLIENT);
    }

    /// Sides and bottom resize from the native frame outside the client area;
    /// the top frame is gone, so a band inside the title bar takes its place.
    #[test]
    fn resize_edges() {
        assert_eq!(hit(500, 3, Frame::Normal), HTTOP);
        assert_eq!(hit(930, 3, Frame::Normal), HTTOP);
        assert_eq!(hit(3, 3, Frame::Normal), HTTOPLEFT);
        assert_eq!(hit(-3, 5, Frame::Normal), HTTOPLEFT);
        assert_eq!(hit(1003, 5, Frame::Normal), HTTOPRIGHT);
        assert_eq!(hit(-3, 300, Frame::Normal), HTLEFT);
        assert_eq!(hit(1003, 300, Frame::Normal), HTRIGHT);
        assert_eq!(hit(500, 703, Frame::Normal), HTBOTTOM);
        assert_eq!(hit(-3, 703, Frame::Normal), HTBOTTOMLEFT);
        assert_eq!(hit(1003, 703, Frame::Normal), HTBOTTOMRIGHT);
    }

    #[test]
    fn client_edges_are_not_resize_zones() {
        assert_eq!(hit(3, 300, Frame::Normal), HTCLIENT);
        assert_eq!(hit(997, 300, Frame::Normal), HTCLIENT);
        assert_eq!(hit(500, 697, Frame::Normal), HTCLIENT);
    }

    /// F11: winit drops the frame styles; nothing may drag or resize the window.
    #[test]
    fn fullscreen_is_all_client() {
        assert_eq!(hit(500, 3, Frame::Fullscreen), HTCLIENT);
        assert_eq!(hit(500, 20, Frame::Fullscreen), HTCLIENT);
        assert_eq!(hit(930, 20, Frame::Fullscreen), HTCLIENT);
        assert_eq!(hit(-3, 300, Frame::Fullscreen), HTCLIENT);
    }

    /// Maximized over an auto-hide taskbar: leave it 2 px on its edge so it can still pop up.
    #[test]
    fn autohide_taskbar_edges_are_kept_free() {
        let rc = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
        let none = [false; 4];
        assert!(rect_eq(autohide_inset(rc, none), rc));
        let mut bottom = none;
        bottom[ABE_BOTTOM as usize] = true;
        assert!(rect_eq(autohide_inset(rc, bottom), RECT { bottom: 1438, ..rc }));
        let mut left_top = none;
        left_top[ABE_LEFT as usize] = true;
        left_top[ABE_TOP as usize] = true;
        assert!(rect_eq(autohide_inset(rc, left_top), RECT { left: 2, top: 2, ..rc }));
    }

    fn rect_eq(a: RECT, b: RECT) -> bool {
        (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
    }

    /// The window is grown by both side frames and the bottom frame (the top one is removed).
    #[test]
    fn growing_by_the_frame_keeps_the_client_size() {
        assert_eq!(grown_size(1300, 800, (8, 8)), (1316, 808));
        assert_eq!(grown_size(1950, 1200, (11, 12)), (1972, 1212));
    }

    #[test]
    fn maximized_has_no_resize_border() {
        assert_eq!(hit(500, 3, Frame::Maximized), HTCAPTION);
        assert_eq!(hit(930, 3, Frame::Maximized), HTMAXBUTTON);
        assert_eq!(hit(3, 300, Frame::Maximized), HTCLIENT);
    }
}
