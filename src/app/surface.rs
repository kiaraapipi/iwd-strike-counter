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
    grab: Option<(i16, i16)>,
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

    // Le déplacement interactif du gestionnaire contraint le haut de la
    // surface transparente. Conserver le point saisi en pixels X11 et
    // autoriser une origine négative, sans redimensionner la fenêtre.
    #[cfg(target_os = "linux")]
    pub(super) fn drag(&mut self, ctx: &egui::Context, start: bool) -> bool {
        use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt, KeyButMask};

        if self.disabled || (!start && self.grab.is_none()) {
            return false;
        }
        let previous = self.grab.take();
        let Some(conn) = self.connection.as_ref() else {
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
        let local = (pointer.win_x, pointer.win_y);
        let grab = previous.unwrap_or(local);
        if local != grab {
            let (x, y) = drag_origin((pointer.root_x, pointer.root_y), grab);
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

#[cfg(target_os = "linux")]
fn drag_origin(root: (i16, i16), grab: (i16, i16)) -> (i32, i32) {
    (
        i32::from(root.0) - i32::from(grab.0),
        i32::from(root.1) - i32::from(grab.1),
    )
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
        let native = native_layout(Layout::compute(1.0, false), true);
        let screen = Rect::from_min_size(Pos2::ZERO, native.viewport_size);
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            for mode in [0.0, 1.0] {
                let widget = regions(screen, Layout::compute(mode, false), dpi)[0];
                let grab = ((widget.x + 30) as i16, (widget.y + 12) as i16);
                for top in [900, 600, 200, 0] {
                    let (x, y) = drag_origin((-150, top + 12), grab);
                    assert_eq!(y + widget.y, i32::from(top));
                    assert_eq!(x + widget.x, -180);
                }
            }
        }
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
