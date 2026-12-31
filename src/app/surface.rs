//! Conservation de la même surface pendant toutes les animations des panneaux.
//! La région native ne contient ni les marges transparentes ni la zone fermée.
use super::{main_rect_at, pointer_frame, Layout};
use egui::Rect;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Pixels {
    x: i32,
    y: i32,
    right: i32,
    bottom: i32,
}

impl Pixels {
    fn new(rect: Rect, scale: f32) -> Self {
        Self {
            x: (rect.left() * scale).floor() as i32,
            y: (rect.top() * scale).floor() as i32,
            right: (rect.right() * scale).ceil() as i32,
            bottom: (rect.bottom() * scale).ceil() as i32,
        }
    }
}

fn regions(screen: Rect, layout: Layout, scale: f32) -> Vec<Pixels> {
    let origin = pointer_frame::canvas_origin(screen, layout.viewport_size);
    let main = main_rect_at(origin, layout);
    let mut result = vec![Pixels::new(main, scale)];
    if layout.panel_present {
        let panel = Rect::from_min_size(origin + layout.panel_offset, layout.panel_size);
        result.push(Pixels::new(panel, scale));
    }
    result
}

#[derive(Default)]
pub(super) struct Surface {
    last: Option<(Rect, Layout, f32)>,
    disabled: bool,
    #[cfg(target_os = "linux")]
    connection: Option<x11rb::rust_connection::RustConnection>,
    #[cfg(target_os = "linux")]
    window: u32,
    #[cfg(target_os = "linux")]
    grab: Option<(i32, i32)>,
    #[cfg(target_os = "linux")]
    lift: f32,
}

impl Surface {
    pub(super) fn synchronize(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        layout: Layout,
    ) -> bool {
        if self.disabled {
            return false;
        }
        let screen = ctx.screen_rect();
        let scale = ctx.pixels_per_point();
        let geometry = (screen, layout, scale);
        if self.last == Some(geometry) {
            return true;
        }
        let bounds = regions(screen, layout, scale);
        if let Ok(handle) = frame.window_handle() {
            if self.apply(handle.as_raw(), &bounds) {
                self.last = Some(geometry);
                return true;
            }
        }
        self.disabled = true;
        eprintln!("iWD Strike Counter : région native indisponible, surface dynamique.");
        false
    }

    #[cfg(target_os = "linux")]
    fn apply(&mut self, handle: RawWindowHandle, bounds: &[Pixels]) -> bool {
        use x11rb::protocol::shape::{self, SK, SO};
        use x11rb::protocol::xproto::{ClipOrdering, Rectangle};

        let window = match handle {
            RawWindowHandle::Xlib(h) => h.window as u32,
            RawWindowHandle::Xcb(h) => h.window.get(),
            _ => return false,
        };
        self.window = window;
        if self.connection.is_none() {
            self.connection = x11rb::connect(None).ok().map(|(conn, _)| conn);
        }
        let Some(conn) = self.connection.as_ref() else {
            return false;
        };
        let rects: Vec<_> = bounds
            .iter()
            .map(|r| Rectangle {
                x: r.x as i16,
                y: r.y as i16,
                width: (r.right - r.x) as u16,
                height: (r.bottom - r.y) as u16,
            })
            .collect();
        let request = shape::rectangles(
            conn,
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &rects,
        );
        request.is_ok_and(|cookie| cookie.check().is_ok())
    }

    // Déplacer d'abord le contenu dans la surface transparente. Le gestionnaire
    // de fenêtres n'a plus à accepter une origine très au-dessus du bureau.
    #[cfg(target_os = "linux")]
    pub(super) fn shifted(&self, ctx: &egui::Context, mut layout: Layout) -> Layout {
        if self.disabled || self.lift == 0.0 {
            return layout;
        }
        let screen = ctx.screen_rect();
        let origin = pointer_frame::canvas_origin(screen, layout.viewport_size);
        let base = origin.y + layout.main_offset.y;
        let height = layout.main_size.y;
        let panel = layout.panel_size.y;
        let bottom = (screen.bottom() - height).max(screen.top());
        let mut top = (base - self.lift).clamp(screen.top(), bottom);
        // Le panneau s'ouvre du côté le plus spacieux. Si la place manque,
        // rapprocher temporairement le compteur du bord opposé.
        if top - screen.top() < panel && bottom - top > top - screen.top() {
            top = top.min((bottom - panel).max(screen.top()));
            layout.panel_offset.y = top + height - origin.y;
        } else {
            top = top.max((screen.top() + panel).min(bottom));
            layout.panel_offset.y = top - panel - origin.y;
        }
        layout.main_offset.y = top - origin.y;
        layout
    }

    #[cfg(target_os = "linux")]
    pub(super) fn drag(&mut self, ctx: &egui::Context, start: bool) -> bool {
        use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, KeyButMask};

        if self.disabled || (!start && self.grab.is_none()) {
            return false;
        }
        let previous = self.grab.take();
        let (Some(conn), Some((screen, layout, scale))) = (&self.connection, self.last) else {
            return false;
        };
        let Ok(request) = conn.query_pointer(self.window) else {
            return false;
        };
        let Ok(pointer) = request.reply() else {
            return false;
        };
        if !pointer.same_screen || !pointer.mask.contains(KeyButMask::BUTTON1) {
            return false;
        }
        let local = (i32::from(pointer.win_x), i32::from(pointer.win_y));
        let base = screen.bottom() - super::SHADOW_MARGIN - layout.main_size.y;
        let grab = previous.unwrap_or_else(|| {
            let press = ctx.input(|i| i.pointer.press_origin());
            let x = press.map_or(local.0, |p| (p.x * scale).round() as i32);
            let y = press.map_or(local.1, |p| (p.y * scale).round() as i32);
            (x, y + (self.lift * scale).round() as i32)
        });
        let wanted = grab.1 - local.1;
        let lift = wanted.clamp(0, (base.max(0.0) * scale).round() as i32);
        self.lift = lift as f32 / scale;
        if local.0 != grab.0 || wanted != lift {
            let x = i32::from(pointer.root_x) - grab.0;
            let y = i32::from(pointer.root_y) - grab.1 + lift;
            let position = ConfigureWindowAux::new().x(x).y(y);
            let sent = conn.configure_window(self.window, &position);
            if !sent.is_ok_and(|cookie| cookie.check().is_ok()) {
                return false;
            }
        }
        self.grab = Some(grab);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
        true
    }

    #[cfg(windows)]
    #[allow(unsafe_code)]
    fn apply(&mut self, handle: RawWindowHandle, bounds: &[Pixels]) -> bool {
        use windows_sys::Win32::Graphics::Gdi::{
            CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR,
        };

        let RawWindowHandle::Win32(window) = handle else {
            return false;
        };
        // SAFETY: HWND emprunté à la frame. Après succès, Windows possède la région.
        // Les régions temporaires et celles refusées restent à notre charge.
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.is_null() {
                return false;
            }
            for r in bounds {
                let part = CreateRectRgn(r.x, r.y, r.right, r.bottom);
                if part.is_null() {
                    DeleteObject(region);
                    return false;
                }
                let ok = CombineRgn(region, region, part, RGN_OR) != 0;
                DeleteObject(part);
                if !ok {
                    DeleteObject(region);
                    return false;
                }
            }
            if SetWindowRgn(window.hwnd.get() as _, region, 1) == 0 {
                DeleteObject(region);
                return false;
            }
        }
        true
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn apply(&mut self, _: RawWindowHandle, _: &[Pixels]) -> bool {
        false
    }
}

pub(super) fn native_layout(layout: Layout, fixed: bool) -> Layout {
    if fixed {
        Layout::compute_with_reset(1.0, true, 1.0)
    } else {
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    #[cfg(target_os = "linux")]
    #[test]
    fn drag_reaches_top_in_both_modes_without_resizing() {
        let ctx = egui::Context::default();
        let native = native_layout(Layout::compute(1.0, false), true);
        let screen = Rect::from_min_size(Pos2::ZERO, native.viewport_size);
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            for mode in [0.0, 1.0] {
                let closed = Layout::compute(mode, false);
                let base = regions(screen, closed, 1.0)[0].y;
                for top in [600, 200, 0] {
                    let surface = Surface {
                        lift: (base - top) as f32,
                        ..Default::default()
                    };
                    let shifted = surface.shifted(ctx, closed);
                    assert_eq!(native_layout(shifted, true), native);
                    for dpi in [1.0, 1.25, 1.5, 2.0] {
                        let widget = regions(screen, shifted, dpi)[0];
                        assert_eq!(widget.y, (top as f32 * dpi) as i32);
                    }
                    let open = surface.shifted(ctx, Layout::compute_with_reset(mode, true, 1.0));
                    let parts = regions(screen, open, 1.0);
                    assert!(parts[1].y >= 0);
                    assert!(parts[1].bottom <= screen.height() as i32);
                    assert!(parts[1].bottom <= parts[0].y || parts[0].bottom <= parts[1].y);
                }
            }
        });
    }

    #[test]
    fn native_geometry_is_constant_from_closed_to_full_reset() {
        let closed = Layout::compute(1.0, false);
        let native = native_layout(closed, true);
        let screen = Rect::from_min_size(Pos2::ZERO, native.viewport_size);
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let widget = regions(screen, closed, dpi);
            assert_eq!(widget.len(), 1);
            for h in [220.0, 430.0, 614.0, 680.0, 752.0] {
                let open = Layout::compute_with_panel_height(1.0, true, h);
                assert_eq!(native_layout(open, true), native);
                assert_eq!(native_layout(open, false), open);
                let parts = regions(screen, open, dpi);
                assert_eq!(parts[0], widget[0]);
                assert_eq!(parts.len(), 2);
                assert!(parts[1].bottom >= parts[0].y);
            }
        }
    }
}
