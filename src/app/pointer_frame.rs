use egui::{Event, Pos2, RawInput, Rect, Vec2};

/// Position du pointeur dans le repère du dernier mouvement natif.
/// winit réutilise cette position pour les boutons tant que la souris reste fixe.
#[derive(Default)]
pub(super) struct PointerFrame {
    last_origin: Option<Pos2>,
    sample: Option<Pos2>,
    offset: Vec2,
}

impl PointerFrame {
    pub(super) fn reconcile(&mut self, input: &mut RawInput, repositioning: bool) {
        let origin = input.viewport().inner_rect.or(input.viewport().outer_rect);
        self.adjust(
            origin.map(|rect| rect.min),
            repositioning,
            &mut input.events,
        );
    }

    fn adjust(&mut self, origin: Option<Pos2>, repositioning: bool, events: &mut Vec<Event>) {
        let Some(origin) = origin else {
            *self = Self::default();
            return;
        };
        let previous = self.last_origin.replace(origin).unwrap_or(origin);
        let mut refresh = None;
        if repositioning && previous != origin {
            if let Some(sample) = self.sample {
                self.offset += previous - origin;
                refresh = Some(sample + self.offset);
            }
        }
        for event in events.iter_mut() {
            match event {
                Event::PointerMoved(pos) => {
                    self.sample = Some(*pos);
                    self.offset = Vec2::ZERO;
                    refresh = None;
                }
                Event::PointerGone | Event::WindowFocused(false) => {
                    self.sample = None;
                    self.offset = Vec2::ZERO;
                    refresh = None;
                }
                Event::PointerButton { pos, .. } => {
                    if self.sample == Some(*pos) {
                        *pos += self.offset;
                    } else {
                        self.sample = Some(*pos);
                        self.offset = Vec2::ZERO;
                        refresh = None;
                    }
                }
                _ => {}
            }
        }
        if let Some(pos) = refresh {
            events.insert(0, Event::PointerMoved(pos));
        }
    }
}

/// La surface disponible est la seule géométrie utilisable pendant un resize.
/// Taille et position natives peuvent être livrées sur deux frames distinctes.
pub(super) fn canvas_origin(screen: Rect, requested: Vec2) -> Pos2 {
    let delta = screen.size() - requested;
    screen.min + Vec2::new(delta.x * 0.5, delta.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn stationary_click_survives_resize_and_reverse_without_extra_buttons() {
        let mut frame = PointerFrame::default();
        let top = Pos2::new(240.0, 40.0);
        let bottom = top + Vec2::new(0.0, 614.0);
        let p = Pos2::new(122.0, 94.0);
        frame.adjust(Some(bottom), false, &mut vec![Event::PointerMoved(p)]);
        for (origin, expected) in [(top, p + (bottom - top)), (bottom, p)] {
            let mut events = vec![button(p, true), button(p, false)];
            frame.adjust(Some(origin), true, &mut events);
            assert_eq!(
                events[1..],
                [button(expected, true), button(expected, false)]
            );
            let mut release = vec![button(p, false)];
            frame.adjust(Some(origin), false, &mut release);
            assert_eq!(release, [button(expected, false)]);
        }
    }

    #[test]
    fn fresh_native_position_wins_during_resize() {
        let mut frame = PointerFrame::default();
        frame.adjust(
            Some(Pos2::ZERO),
            false,
            &mut vec![Event::PointerMoved(Pos2::ZERO)],
        );
        let p = Pos2::new(44.0, 99.0);
        let mut events = vec![Event::PointerMoved(p), button(p, true)];
        frame.adjust(Some(Pos2::new(0.0, -200.0)), true, &mut events);
        assert_eq!(events, [Event::PointerMoved(p), button(p, true)]);
    }
}
