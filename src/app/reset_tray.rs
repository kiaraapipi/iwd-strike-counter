use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ResetTrayLayout {
    pub(super) viewport: Rect,
    pub(super) tray: Rect,
    pub(super) message: Rect,
    pub(super) display: Rect,
    pub(super) keypad: Rect,
    pub(super) confirm: Rect,
}

pub(super) fn reset_tray_layout(panel_rect: Rect, animation: f32) -> ResetTrayLayout {
    let animation = animation.clamp(0.0, 1.0);
    let viewport = Rect::from_min_size(
        Pos2::new(panel_rect.left(), panel_rect.bottom() - RESET_TRAY_HEIGHT),
        Vec2::new(panel_rect.width(), RESET_TRAY_HEIGHT),
    );
    // Le tiroir est clippé par le bord inférieur du panneau. Il semble ainsi
    // sortir de la jonction avec le compteur, sans fente ni fenêtre popup.
    let tray = Rect::from_min_size(
        viewport.min + Vec2::new(19.0, 250.0 * (1.0 - animation)),
        Vec2::new((panel_rect.width() - 38.0).max(0.0), RESET_TRAY_HEIGHT),
    );
    let content_x = tray.left() + 8.0;
    let content_width = (tray.width() - 16.0).max(0.0);
    let message = Rect::from_min_size(
        Pos2::new(content_x, tray.top() + 7.0),
        Vec2::new(content_width, 13.0),
    );
    let display = Rect::from_min_size(
        Pos2::new(content_x, message.bottom() + 3.0),
        Vec2::new(content_width, 45.0),
    );
    let keyboard_y = display.bottom() + 7.0;
    let confirm_width = 90.0;
    let gap = 10.0;
    let keypad = Rect::from_min_size(
        Pos2::new(content_x, keyboard_y),
        Vec2::new((content_width - gap - confirm_width).max(0.0), 154.0),
    );
    let confirm = Rect::from_min_size(
        Pos2::new(keypad.right() + gap, keyboard_y),
        Vec2::new(confirm_width, 154.0),
    );
    ResetTrayLayout {
        viewport,
        tray,
        message,
        display,
        keypad,
        confirm,
    }
}

pub(super) fn reset_key_rect(layout: &ResetTrayLayout, index: usize) -> Rect {
    assert!(index < 11);
    let gap = 6.0;
    let key_width = (layout.keypad.width() - 2.0 * gap) / 3.0;
    let key_height = (layout.keypad.height() - 3.0 * gap) / 4.0;
    let (column, row, column_span) = match index {
        0..=8 => (index % 3, index / 3, 1),
        9 => (0, 3, 2),
        10 => (2, 3, 1),
        _ => unreachable!(),
    };
    Rect::from_min_size(
        layout.keypad.min
            + Vec2::new(
                column as f32 * (key_width + gap),
                row as f32 * (key_height + gap),
            ),
        Vec2::new(
            key_width * column_span as f32 + gap * (column_span - 1) as f32,
            key_height,
        ),
    )
}

pub(super) fn show_reset_tray_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    value: &str,
    error: Option<&str>,
    reset_in_flight: bool,
    confirming: bool,
    animation: f32,
) -> InterfaceActions {
    let mut actions = InterfaceActions::default();
    let layout = reset_tray_layout(panel_rect, animation);
    let clip_rect = ui.clip_rect().intersect(layout.viewport);
    ui.set_clip_rect(clip_rect);
    let interactive = confirming && !reset_in_flight && animation >= 0.999;
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };

    paint_control_shadow(
        ui,
        layout.tray,
        Rounding {
            nw: 13.0,
            ne: 13.0,
            sw: 0.0,
            se: 0.0,
        },
        alpha(Color32::BLACK, 0x99),
        20.0,
        Vec2::new(0.0, -12.0),
    );
    paint_gradient_rect(
        ui,
        layout.tray,
        Rounding {
            nw: 13.0,
            ne: 13.0,
            sw: 0.0,
            se: 0.0,
        },
        145.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(58, 51, 40),
            },
            GradientStop {
                at: 0.42,
                color: GUNMETAL,
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(44, 37, 29),
            },
        ],
        None,
        Stroke::new(1.0_f32, BRASS),
    );
    ui.scope(|ui| {
        let clip_rect = ui.clip_rect().intersect(layout.tray);
        ui.set_clip_rect(clip_rect);
        let mut y = layout.tray.top() + 2.0;
        while y < layout.tray.bottom() {
            ui.painter().line_segment(
                [
                    Pos2::new(layout.tray.left(), y),
                    Pos2::new(layout.tray.right(), y),
                ],
                Stroke::new(1.0_f32, alpha(WHITE, 0x05)),
            );
            y += 3.0;
        }
    });
    paint_inner_shadow(
        ui,
        layout.tray,
        Rounding {
            nw: 13.0,
            ne: 13.0,
            sw: 0.0,
            se: 0.0,
        },
        alpha(Color32::BLACK, 0x66),
        12.0,
        Vec2::new(0.0, -8.0),
    );
    paint_tray_screw(
        ui,
        Pos2::new(layout.tray.left() + 5.0, layout.tray.top() + 5.0),
    );
    paint_tray_screw(
        ui,
        Pos2::new(layout.tray.right() - 5.0, layout.tray.top() + 5.0),
    );

    let message = error.unwrap_or("entrer le nombre de clique actuel pour confirmer");
    let message_color = if error.is_some() { ERROR } else { BRASS_LIGHT };
    paint_typewriter_text(ui, layout.message, message, 9.0, 700, message_color);
    paint_seven_segment_display(ui, layout.display, value, error.is_some());

    // Ce bloqueur reste présent pendant la rentrée du tiroir afin qu’aucun clic
    // ne traverse vers les anciens contrôles pendant la transition.
    let blocker_rect = layout.tray.intersect(layout.viewport);
    if blocker_rect.is_positive() {
        ui.interact(
            blocker_rect,
            Id::new("v04_reset_tray_blocker"),
            Sense::click(),
        );
    }

    for index in 0..11 {
        let rect = reset_key_rect(&layout, index);
        let response = ui
            .interact(rect, Id::new(("v04_reset_key", index)), sense)
            .on_hover_cursor(if interactive {
                CursorIcon::PointingHand
            } else if reset_in_flight {
                CursorIcon::NotAllowed
            } else {
                CursorIcon::Default
            });
        if response.clicked() && interactive {
            if index < 10 {
                actions.reset_digit = Some(if index == 9 { 0 } else { index as u8 + 1 });
            } else {
                actions.reset_backspace = true;
            }
        }
        let label = if index < 9 {
            (index + 1).to_string()
        } else if index == 9 {
            "0".to_owned()
        } else {
            "BACKSPACE".to_owned()
        };
        paint_reset_key(ui, rect, &label, index == 10, interactive, &response);
    }

    let confirm_response = ui
        .interact(layout.confirm, Id::new("v04_confirm_reset"), sense)
        .on_hover_cursor(if interactive {
            CursorIcon::PointingHand
        } else if reset_in_flight {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Default
        });
    if confirm_response.clicked() && interactive {
        actions.confirm_reset = true;
    }
    paint_confirm_button(ui, layout.confirm, interactive, &confirm_response);
    actions
}

fn paint_tray_screw(ui: &mut egui::Ui, center: Pos2) {
    ui.painter()
        .circle_filled(center, 2.2, Color32::from_rgb(117, 98, 63));
    ui.painter().line_segment(
        [center + Vec2::new(-1.4, -1.4), center + Vec2::new(1.4, 1.4)],
        Stroke::new(0.7_f32, alpha(INK, 0xaa)),
    );
}

fn typewriter_advance(size: f32) -> f32 {
    // Lato reste la police embarquée. Ce pas fixe et ces micro-décalages
    // évoquent une machine à écrire sans ajouter une dépendance de police.
    size * 0.655
}

fn paint_typewriter_text(
    ui: &mut egui::Ui,
    rect: Rect,
    text: &str,
    preferred_size: f32,
    weight: u16,
    color: Color32,
) {
    let count = text.chars().count();
    if count == 0 || rect.width() <= 0.0 {
        return;
    }
    let preferred_width = count as f32 * typewriter_advance(preferred_size);
    let size = if preferred_width > rect.width() {
        (preferred_size * rect.width() / preferred_width).max(5.0)
    } else {
        preferred_size
    };
    let advance = typewriter_advance(size);
    let start_x = rect.center().x - (count as f32 * advance) * 0.5 + advance * 0.5;
    for (index, character) in text.chars().enumerate() {
        let offset_y = match index % 4 {
            0 => -0.45,
            1 => 0.30,
            2 => -0.15,
            _ => 0.45,
        };
        paint_text(
            ui,
            Pos2::new(start_x + index as f32 * advance, rect.center().y + offset_y),
            egui::Align2::CENTER_CENTER,
            &character.to_string(),
            size,
            weight,
            color,
            0.0,
        );
    }
}

pub(super) fn reset_display_metrics(value_length: usize) -> (usize, f32, f32) {
    let count = 6_usize.max(value_length.min(RESET_MAX_DIGITS));
    let gap = if count > 12 {
        2.0
    } else if count > 8 {
        3.0
    } else {
        8.0
    };
    let scale = (1.0_f32).min((286.0 - gap * (count - 1) as f32) / (count as f32 * 28.0));
    (count, gap, scale)
}

fn paint_seven_segment_display(ui: &mut egui::Ui, rect: Rect, value: &str, error: bool) {
    paint_gradient_rect(
        ui,
        rect,
        Rounding::same(7.0),
        180.0,
        &[
            GradientStop {
                at: 0.0,
                color: Color32::from_rgb(42, 28, 19),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(9, 11, 13),
            },
        ],
        None,
        Stroke::new(2.0_f32, Color32::from_rgb(10, 12, 14)),
    );
    paint_inner_shadow(
        ui,
        rect,
        Rounding::same(7.0),
        alpha(Color32::BLACK, 0xaa),
        14.0,
        Vec2::ZERO,
    );

    let value = sanitize_confirmation_value(value);
    let (count, gap, scale) = reset_display_metrics(value.len());
    let digit_size = Vec2::new(28.0 * scale, 38.0 * scale);
    let total_width = count as f32 * digit_size.x + (count - 1) as f32 * gap;
    let start_x = rect.center().x - total_width * 0.5;
    let color = if error { RED_BRIGHT } else { AMBER };
    let bytes = value.as_bytes();
    let leading = count - value.len();
    for index in 0..count {
        let digit_rect = Rect::from_min_size(
            Pos2::new(
                start_x + index as f32 * (digit_size.x + gap),
                rect.center().y - digit_size.y * 0.5,
            ),
            digit_size,
        );
        let digit = if value.is_empty() {
            None
        } else if index < leading {
            Some(0)
        } else {
            Some(bytes[index - leading] - b'0')
        };
        let dim = !value.is_empty() && index < leading;
        paint_seven_digit(ui, digit_rect, digit, color, dim);
    }

    // Reflet de verre et deux vis, comme sur la maquette validée.
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            rect.left_top() + Vec2::new(8.0, 2.0),
            rect.left_top() + Vec2::new(rect.width() * 0.42, 2.0),
            rect.left_bottom() + Vec2::new(rect.width() * 0.20, -2.0),
            rect.left_bottom() + Vec2::new(3.0, -2.0),
        ],
        alpha(WHITE, 0x12),
        Stroke::NONE,
    ));
    paint_tray_screw(ui, Pos2::new(rect.left() + 5.0, rect.top() + 5.0));
    paint_tray_screw(ui, Pos2::new(rect.right() - 5.0, rect.top() + 5.0));
}

fn paint_seven_digit(ui: &mut egui::Ui, rect: Rect, digit: Option<u8>, color: Color32, dim: bool) {
    const SEGMENTS: [[bool; 7]; 10] = [
        [true, true, true, true, true, true, false],     // 0
        [false, true, true, false, false, false, false], // 1
        [true, true, false, true, true, false, true],    // 2
        [true, true, true, true, false, false, true],    // 3
        [false, true, true, false, false, true, true],   // 4
        [true, false, true, true, false, true, true],    // 5
        [true, false, true, true, true, true, true],     // 6
        [true, true, true, false, false, false, false],  // 7
        [true, true, true, true, true, true, true],      // 8
        [true, true, true, true, false, true, true],     // 9
    ];
    let unit = rect.width() / 28.0;
    let segment_rects = [
        Rect::from_min_size(
            rect.min + Vec2::new(5.0 * unit, 0.0),
            Vec2::new(18.0 * unit, 4.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(24.0 * unit, 4.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(24.0 * unit, 20.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(5.0 * unit, 34.0 * unit),
            Vec2::new(18.0 * unit, 4.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(0.0, 20.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(0.0, 4.0 * unit),
            Vec2::new(4.0 * unit, 14.0 * unit),
        ),
        Rect::from_min_size(
            rect.min + Vec2::new(5.0 * unit, 17.0 * unit),
            Vec2::new(18.0 * unit, 4.0 * unit),
        ),
    ];
    let opacity = if dim { 0.13 } else { 1.0 };
    for (index, segment_rect) in segment_rects.into_iter().enumerate() {
        let active = digit.is_some_and(|digit| SEGMENTS[digit as usize][index]);
        let segment_color = if active {
            color.gamma_multiply(0.92 * opacity)
        } else {
            alpha(color, 0x0e).gamma_multiply(opacity)
        };
        if active && !dim {
            paint_segment(ui, segment_rect.expand(1.2), index, alpha(color, 0x24));
        }
        paint_segment(ui, segment_rect, index, segment_color);
    }
}

fn paint_segment(ui: &mut egui::Ui, rect: Rect, index: usize, color: Color32) {
    let horizontal = matches!(index, 0 | 3 | 6);
    let thickness = if horizontal {
        rect.height()
    } else {
        rect.width()
    };
    let inset = (thickness * 0.55)
        .min(rect.width() * 0.25)
        .min(rect.height() * 0.25);
    let points = if horizontal {
        vec![
            Pos2::new(rect.left() + inset, rect.top()),
            Pos2::new(rect.right() - inset, rect.top()),
            Pos2::new(rect.right(), rect.center().y),
            Pos2::new(rect.right() - inset, rect.bottom()),
            Pos2::new(rect.left() + inset, rect.bottom()),
            Pos2::new(rect.left(), rect.center().y),
        ]
    } else {
        vec![
            Pos2::new(rect.center().x, rect.top()),
            Pos2::new(rect.right(), rect.top() + inset),
            Pos2::new(rect.right(), rect.bottom() - inset),
            Pos2::new(rect.center().x, rect.bottom()),
            Pos2::new(rect.left(), rect.bottom() - inset),
            Pos2::new(rect.left(), rect.top() + inset),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

fn paint_reset_key(
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    backspace: bool,
    interactive: bool,
    response: &egui::Response,
) {
    let pressed = interactive && response.is_pointer_button_down_on();
    let painted = rect.translate(Vec2::new(0.0, if pressed { 3.0 } else { 0.0 }));
    let opacity = if interactive { 1.0 } else { 0.62 };
    ui.painter().rect(
        Rect::from_min_size(
            painted.min + Vec2::new(0.0, if pressed { 0.0 } else { 3.0 }),
            painted.size(),
        ),
        Rounding::same(5.0),
        alpha(Color32::BLACK, 0xbb).gamma_multiply(opacity),
        Stroke::NONE,
    );
    let hovered = interactive && response.hovered();
    let top = if hovered {
        Color32::from_rgb(90, 87, 75)
    } else {
        KEY_FACE
    };
    paint_gradient_rect(
        ui,
        painted,
        Rounding::same(5.0),
        180.0,
        &[
            GradientStop {
                at: 0.0,
                color: top.gamma_multiply(opacity),
            },
            GradientStop {
                at: 0.58,
                color: Color32::from_rgb(36, 40, 42).gamma_multiply(opacity),
            },
            GradientStop {
                at: 1.0,
                color: Color32::from_rgb(23, 27, 29).gamma_multiply(opacity),
            },
        ],
        None,
        Stroke::new(
            1.0_f32,
            if hovered { BRASS_LIGHT } else { BRASS }.gamma_multiply(opacity),
        ),
    );
    paint_inner_shadow(
        ui,
        painted,
        Rounding::same(5.0),
        alpha(WHITE, 0x38).gamma_multiply(opacity),
        1.0,
        Vec2::new(0.0, 1.0),
    );
    paint_typewriter_text(
        ui,
        painted,
        label,
        if backspace { 8.0 } else { 16.0 },
        700,
        if backspace { AMBER } else { TYPEWRITER_INK }.gamma_multiply(opacity),
    );
    paint_focus(ui, rect, response, Rounding::same(5.0));
}

fn paint_confirm_button(
    ui: &mut egui::Ui,
    rect: Rect,
    interactive: bool,
    response: &egui::Response,
) {
    let pressed = interactive && response.is_pointer_button_down_on();
    let painted = rect.translate(Vec2::new(0.0, if pressed { 4.0 } else { 0.0 }));
    let opacity = if interactive { 1.0 } else { 0.62 };
    paint_control_shadow(
        ui,
        painted,
        Rounding::same(8.0),
        alpha(Color32::BLACK, 0x88).gamma_multiply(opacity),
        14.0,
        Vec2::new(0.0, 8.0),
    );
    ui.painter().rect(
        painted,
        Rounding::same(8.0),
        WARNING_YELLOW.gamma_multiply(opacity),
        Stroke::NONE,
    );
    let hovered = interactive && response.hovered();
    let offset = if hovered {
        (ui.input(|input| input.time) as f32 * 26.0) % 26.0
    } else {
        0.0
    };
    ui.scope(|ui| {
        let clip_rect = ui.clip_rect().intersect(painted);
        ui.set_clip_rect(clip_rect);
        for index in -8..16 {
            let x = painted.left() + index as f32 * 26.0 + offset;
            ui.painter().line_segment(
                [
                    Pos2::new(x, painted.bottom() + 12.0),
                    Pos2::new(x + painted.height() + 24.0, painted.top() - 12.0),
                ],
                Stroke::new(
                    13.0_f32,
                    Color32::from_rgb(23, 25, 29).gamma_multiply(opacity),
                ),
            );
        }
    });
    ui.painter().rect(
        painted,
        Rounding::same(8.0),
        Color32::TRANSPARENT,
        Stroke::new(3.0_f32, WARNING_YELLOW.gamma_multiply(opacity)),
    );
    ui.painter().rect(
        painted.shrink(4.0),
        Rounding::same(5.0),
        Color32::TRANSPARENT,
        Stroke::new(2.0_f32, alpha(INK, 0xee).gamma_multiply(opacity)),
    );
    let label_rect = Rect::from_center_size(
        painted.center(),
        Vec2::new((painted.width() - 10.0).max(0.0), 48.0),
    );
    ui.painter().rect(
        label_rect,
        Rounding::same(2.0),
        alpha(Color32::from_rgb(10, 11, 12), 0xee).gamma_multiply(opacity),
        Stroke::new(
            1.0_f32,
            alpha(Color32::from_rgb(255, 225, 105), 0x6b).gamma_multiply(opacity),
        ),
    );
    paint_typewriter_text(
        ui,
        label_rect,
        "CONFIRMER",
        12.0,
        900,
        Color32::from_rgb(255, 225, 105).gamma_multiply(opacity),
    );
    paint_focus(ui, rect, response, Rounding::same(8.0));
}
