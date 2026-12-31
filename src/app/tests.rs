use super::*;

fn shared_v2(total: u64) -> SharedV2 {
    let mut state = crate::core::v2::DomainState::new(7);
    if total > 0 {
        state
            .adjust_virtual(i128::from(total), crate::rate::RateTime::new(0, 0))
            .unwrap();
    }
    let preparation = state
        .begin_save(crate::rate::RateTime::new(1, 1))
        .unwrap()
        .unwrap();
    state.complete_save(&preparation.ticket, true).unwrap();
    SharedV2::new(state, crate::runtime::MonotonicClock::new()).unwrap()
}

#[test]
fn synchronization_intervals_are_due_once_and_not_on_every_frame() {
    assert!(interval_elapsed(None, 10.0, DOMAIN_SYNC_INTERVAL));
    assert!(!interval_elapsed(Some(10.0), 10.016, DOMAIN_SYNC_INTERVAL));
    assert!(!interval_elapsed(Some(10.0), 10.249, DOMAIN_SYNC_INTERVAL));
    assert!(interval_elapsed(Some(10.0), 10.250, DOMAIN_SYNC_INTERVAL));
    assert!(interval_elapsed(Some(10.0), 11.0, REGISTRY_SYNC_CLOSED));
}

#[test]
fn startup_waits_for_scan_and_skips_active_or_disabled_capture() {
    assert_eq!(startup_capture_prompt(None), Some(false));
    let mut status = CaptureStatus {
        scanning: true,
        ..CaptureStatus::default()
    };
    assert_eq!(startup_capture_prompt(Some(&status)), None);
    status.scanning = false;
    assert_eq!(startup_capture_prompt(Some(&status)), Some(true));
    status.errors.push("Permission denied".into());
    assert_eq!(startup_capture_prompt(Some(&status)), Some(true));
    status.active = true;
    assert_eq!(startup_capture_prompt(Some(&status)), Some(false));
}

#[test]
fn diagnostic_actions_survive_interface_merge() {
    let mut actions = InterfaceActions {
        open_diagnostic: true,
        ..InterfaceActions::default()
    };
    actions.merge(InterfaceActions {
        retry_capture: true,
        add_manual_peer: true,
        ..InterfaceActions::default()
    });
    assert!(actions.open_diagnostic);
    assert!(actions.retry_capture);
    assert!(actions.add_manual_peer);
    assert!(!actions.close_diagnostic);

    actions.merge(InterfaceActions {
        close_diagnostic: true,
        ..InterfaceActions::default()
    });
    assert!(actions.close_diagnostic);
}

#[test]
fn badge_animation_key_comes_from_the_domain_badge_index() {
    assert_eq!(badge_animation_key_for_index(None), 0);
    assert_eq!(badge_animation_key_for_index(Some(0)), 1);
    assert_eq!(badge_animation_key_for_index(Some(18)), 19);
}

#[test]
fn validated_dimensions_are_exact() {
    assert_eq!(NORMAL_SIZE, Vec2::new(360.0, 202.0));
    assert_eq!(COMPACT_SIZE, Vec2::new(250.0, 80.0));
    assert_eq!(SETTINGS_SIZE, Vec2::new(360.0, 614.0));
    assert_eq!(SETTINGS_CONFIRM_SIZE, Vec2::new(360.0, 752.0));
    assert_eq!(RESET_TRAY_HEIGHT, 240.0);
    assert_eq!(RESET_MAX_DIGITS, 20);
    assert_eq!(SHADOW_MARGIN, 64.0);
    assert_eq!(with_shadow_margins(NORMAL_SIZE), Vec2::new(488.0, 330.0));
    assert_eq!(with_shadow_margins(COMPACT_SIZE), Vec2::new(378.0, 208.0));
    assert_eq!(
        with_shadow_margins(Vec2::new(360.0, 816.0)),
        Vec2::new(488.0, 944.0)
    );
    assert_eq!(
        with_shadow_margins(Vec2::new(360.0, 954.0)),
        Vec2::new(488.0, 1082.0)
    );
    assert_eq!(
        with_shadow_margins(Vec2::new(360.0, 832.0)),
        Vec2::new(488.0, 960.0)
    );
    assert_eq!(GEAR_SIZE, 38.0);
    assert_eq!(OPEN_HERE_SIZE, Vec2::new(104.0, 32.0));
    assert_eq!(HINGE_SCREW_OFFSETS, [9.5, 32.5]);
    assert_eq!(HINGE_SCREW_CENTER_Y, 8.5);
    let compact = Rect::from_min_size(Pos2::ZERO, COMPACT_SIZE);
    assert_eq!(compact_layout(compact, false).text_rect.width(), 136.0);
    assert_eq!(compact_layout(compact, true).text_rect.width(), 78.0);
    assert_eq!(COMPACT_BADGE_SIZE, 64.0);
    assert_eq!(NORMAL_BADGE_SIZE, 128.0);
}

#[test]
fn closed_layouts_match_the_mockup() {
    let normal = Layout::compute(1.0, false);
    assert_eq!(normal.viewport_size, Vec2::new(488.0, 330.0));
    assert_eq!(normal.main_size, NORMAL_SIZE);
    assert_eq!(normal.main_offset, Vec2::splat(SHADOW_MARGIN));
    let compact = Layout::compute(0.0, false);
    assert_eq!(compact.viewport_size, Vec2::new(378.0, 208.0));
    assert_eq!(compact.main_size, COMPACT_SIZE);
    assert_eq!(compact.main_offset, Vec2::splat(SHADOW_MARGIN));
}

#[test]
fn initial_position_preserves_the_visible_screen_margin() {
    let layout = Layout::compute(1.0, false);
    let monitor_size = Vec2::new(1920.0, 1080.0);
    let origin = initial_viewport_origin(monitor_size, layout);
    let main = main_rect_at(origin, layout);
    assert_eq!(origin, Pos2::new(1480.0, 798.0));
    assert_eq!(main.right(), monitor_size.x - SCREEN_MARGIN);
    assert_eq!(main.bottom(), monitor_size.y - SCREEN_MARGIN);
    assert_eq!(
        origin.x + layout.viewport_size.x - monitor_size.x,
        SHADOW_MARGIN - SCREEN_MARGIN
    );
    assert_eq!(
        origin.y + layout.viewport_size.y - monitor_size.y,
        SHADOW_MARGIN - SCREEN_MARGIN
    );
}

#[test]
fn open_layouts_keep_the_main_window_anchored() {
    for mode_animation in [0.0, 1.0] {
        let closed = Layout::compute(mode_animation, false);
        let opened = Layout::compute(mode_animation, true);
        let closed_origin = Pos2::new(500.0, 400.0);
        let closed_main = main_rect_at(closed_origin, closed);
        let anchor = MainAnchor {
            center_x: closed_main.center().x,
            bottom_y: closed_main.bottom(),
        };
        let opened_origin = viewport_origin(anchor, opened);
        let opened_main = main_rect_at(opened_origin, opened);
        assert_eq!(opened_main, closed_main);
        assert_eq!(opened.viewport_size.x, NORMAL_SIZE.x + 2.0 * SHADOW_MARGIN);
        assert_eq!(
            opened.viewport_size.y,
            closed.main_size.y + SETTINGS_SIZE.y + 2.0 * SHADOW_MARGIN
        );
    }
    let normal = Layout::compute(1.0, true);
    assert_eq!(normal.viewport_size, Vec2::new(488.0, 944.0));
    assert_eq!(normal.main_offset, Vec2::new(64.0, 678.0));
    assert_eq!(normal.panel_offset, Vec2::new(64.0, 64.0));
}

#[test]
fn resize_keeps_widget_visible_even_when_only_size_has_arrived() {
    for height in [220.0, 430.0, 614.0] {
        let target = Layout::compute_with_panel_height(1.0, true, height);
        let closed = Layout::compute(1.0, false);
        for size in [closed.viewport_size, target.viewport_size] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            for layout in [closed, target] {
                let origin = pointer_frame::canvas_origin(screen, layout.viewport_size);
                let main = main_rect_at(origin, layout);
                assert!(screen.contains_rect(main));
                assert_eq!(main.bottom(), screen.bottom() - SHADOW_MARGIN);
            }
        }
    }
}

#[test]
fn header_controls_receive_second_click_without_native_motion() {
    for kind in [
        PanelKind::Inventory,
        PanelKind::Ranking,
        PanelKind::Settings,
    ] {
        let ctx = egui::Context::default();
        let mut tracker = pointer_frame::PointerFrame::default();
        let mut clicks = 0;
        let mut point = Pos2::ZERO;
        for step in 0..8 {
            let opened = step >= 4;
            let layout = Layout::compute(1.0, opened);
            let main = main_rect_at(Pos2::ZERO, layout);
            let rect = match kind {
                PanelKind::Inventory => normal_bag_rect(main, true),
                PanelKind::Ranking => normal_trophy_rect(main, true),
                PanelKind::Settings => normal_gear_rect(main, true),
            };
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, layout.viewport_size)),
                ..Default::default()
            };
            let pos = Pos2::new(0.0, 700.0 - layout.panel_size.y);
            input
                .viewports
                .entry(input.viewport_id)
                .or_default()
                .inner_rect = Some(Rect::from_min_size(pos, layout.viewport_size));
            if step == 1 {
                point = rect.center();
                input.events.push(egui::Event::PointerMoved(point));
            }
            if matches!(step, 2 | 3 | 6 | 7) {
                input.events.push(egui::Event::PointerButton {
                    pos: point,
                    button: egui::PointerButton::Primary,
                    pressed: step == 2 || step == 6,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            tracker.reconcile(&mut input, step == 4);
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut clicked = false;
                    if kind == PanelKind::Settings {
                        show_gear(ui, rect, 0.0, opened, false, &mut clicked);
                    } else {
                        clicked =
                            widget_view::show_absolute_control(ui, rect, kind, opened, "");
                    }
                    clicks += usize::from(clicked);
                });
            });
        }
        assert_eq!(clicks, 2, "{kind:?}");
    }
}

#[test]
fn hidden_diagnostic_control_cannot_intercept_the_widget() {
    let ctx = egui::Context::default();
    let body = Rect::from_min_size(Pos2::new(30.0, 30.0), Vec2::new(290.0, 80.0));
    let hidden = body.translate(Vec2::new(0.0, 130.0));
    let mut widget_clicks = 0;
    for step in 0..4 {
        let mut input = egui::RawInput::default();
        input
            .events
            .push(egui::Event::PointerMoved(hidden.center()));
        if step >= 2 {
            input.events.push(egui::Event::PointerButton {
                pos: hidden.center(),
                button: egui::PointerButton::Primary,
                pressed: step == 2,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = ui.interact(hidden, Id::new("widget"), Sense::click());
                widget_clicks += usize::from(response.clicked());
                ui.allocate_ui_at_rect(body, |ui| {
                    diagnostic::diagnostic_scroll(ui, body, |ui| {
                        ui.set_min_height(360.0);
                        assert!(!ui.clip_rect().intersects(hidden));
                        let field = ui.put(hidden, egui::Button::new("Masqué"));
                        assert!(!field.clicked());
                        assert!(!field.hovered());
                    });
                });
            });
        });
    }
    assert_eq!(widget_clicks, 1);
}

#[test]
fn viewport_compensation_expires_if_native_command_is_ignored() {
    assert!(!viewport_command_timed_out(None, 10.0));
    assert!(!viewport_command_timed_out(Some(10.0), 10.49));
    assert!(viewport_command_timed_out(Some(10.0), 10.5));
}

#[test]
fn viewport_command_lag_does_not_move_the_counter() {
    let closed = Layout::compute(1.0, false);
    let opened = Layout::compute(1.0, true);
    let closed_origin = Pos2::new(500.0, 798.0);
    let closed_main = main_rect_at(closed_origin, closed);
    let anchor = MainAnchor {
        center_x: closed_main.center().x,
        bottom_y: closed_main.bottom(),
    };
    let opened_origin = viewport_origin(anchor, opened);

    let opening = transition_origin(opened_origin, closed_origin);
    assert_eq!(opening, Pos2::new(0.0, -SETTINGS_SIZE.y));
    let during_open = main_rect_at(closed_origin + Vec2::new(opening.x, opening.y), opened);
    assert_eq!(during_open, closed_main);

    let closing = transition_origin(closed_origin, opened_origin);
    assert_eq!(closing, Pos2::new(0.0, SETTINGS_SIZE.y));
    let during_close = main_rect_at(opened_origin + Vec2::new(closing.x, closing.y), closed);
    assert_eq!(during_close, closed_main);
    assert_eq!(transition_origin(opened_origin, opened_origin), Pos2::ZERO);
}

#[test]
fn reset_layout_extends_the_panel_without_moving_the_counter() {
    for (mode_animation, expected_viewport) in [
        (1.0, Vec2::new(488.0, 1082.0)),
        (0.0, Vec2::new(488.0, 960.0)),
    ] {
        let opened = Layout::compute(mode_animation, true);
        let confirming = Layout::compute_with_reset(mode_animation, true, 1.0);
        let origin = Pos2::new(500.0, 100.0);
        let opened_main = main_rect_at(origin, opened);
        let anchor = MainAnchor {
            center_x: opened_main.center().x,
            bottom_y: opened_main.bottom(),
        };
        let confirming_origin = viewport_origin(anchor, confirming);
        assert_eq!(main_rect_at(confirming_origin, confirming), opened_main);
        assert_eq!(confirming.panel_size, SETTINGS_CONFIRM_SIZE);
        assert_eq!(confirming.viewport_size, expected_viewport);
    }
}

#[test]
fn compact_panel_overflows_fifty_five_pixels_on_each_side() {
    let layout = Layout::compute(0.0, true);
    assert_eq!(layout.viewport_size, Vec2::new(488.0, 822.0));
    assert_eq!(layout.main_offset, Vec2::new(119.0, 678.0));
    assert_eq!(layout.panel_offset, Vec2::splat(SHADOW_MARGIN));
    assert_eq!(layout.main_offset.x - SHADOW_MARGIN, 55.0);
    assert_eq!(
        layout.viewport_size.x - layout.main_offset.x - layout.main_size.x - SHADOW_MARGIN,
        55.0
    );
}

#[test]
fn totals_use_french_thousands_groups_and_fit() {
    assert_eq!(format_total(0), "0");
    assert_eq!(format_total(12_847), "12\u{202f}847");
    assert_eq!(format_total(123_456_789), "123\u{202f}456\u{202f}789");
    assert_eq!(fit_font_size(100.0, 44.0, |size| size * 2.0), 44.0);
    assert_eq!(fit_font_size(100.0, 44.0, |size| size * 4.0), 25.0);
    assert_eq!(fit_font_size(10.0, 44.0, |size| size * 4.0), 12.0);
    assert_eq!(
        fit_font_size_with_min(10.0, 44.0, 6.0, |size| size * 4.0),
        6.0
    );
}

#[test]
fn total_edit_is_strict_and_covers_the_full_u64_range() {
    assert_eq!(parse_total_edit("0"), Ok(0));
    assert_eq!(parse_total_edit("000500"), Ok(500));
    assert_eq!(parse_total_edit("18446744073709551615"), Ok(u64::MAX));
    for invalid in ["", "-1", "+1", " 1", "1 ", "1.0", "1_000", "１２"] {
        assert!(parse_total_edit(invalid).is_err(), "accepté : {invalid:?}");
    }
    assert!(parse_total_edit("18446744073709551616").is_err());
    assert!(parse_total_edit("999999999999999999999999").is_err());
}

#[test]
fn total_edit_stays_inside_the_validated_settings_panel() {
    let panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_SIZE);
    let layout = total_edit_layout(panel);
    assert_eq!(layout.label_y, 531.0);
    assert_eq!(layout.input.min, Pos2::new(19.0, 550.0));
    assert_eq!(layout.input.size(), Vec2::new(210.0, 34.0));
    assert_eq!(layout.apply.min, Pos2::new(237.0, 550.0));
    assert_eq!(layout.apply.size(), Vec2::new(104.0, 34.0));
    assert_eq!(
        layout.message,
        Rect::from_min_size(Pos2::new(19.0, 590.0), Vec2::new(322.0, 16.0))
    );
    assert!(layout.input.bottom() <= layout.message.top());
    assert!(layout.message.bottom() <= panel.bottom() - 8.0);
}

#[test]
fn reset_tray_matches_the_validated_mockup_and_clips_closed() {
    let closed_panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_SIZE);
    let closed = reset_tray_layout(closed_panel, 0.0);
    assert!(closed.tray.top() >= closed_panel.bottom());
    for step in 0..=20 {
        let animation = step as f32 / 20.0;
        let panel = Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(
                SETTINGS_SIZE.x,
                lerp(SETTINGS_SIZE.y, SETTINGS_CONFIRM_SIZE.y, animation),
            ),
        );
        let layout = reset_tray_layout(panel, animation);
        let visible = layout.tray.intersect(layout.viewport);
        if visible.is_positive() {
            assert!(
                visible.top() >= SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT - 0.001,
                "le tiroir approche trop de open here à animation={animation}"
            );
        }
    }

    let panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_CONFIRM_SIZE);
    let layout = reset_tray_layout(panel, 1.0);
    // Le tiroir remonte de 102 px sans recouvrir open here, la croix ou la roue.
    assert_eq!(
        layout.viewport.min.y,
        SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT
    );
    assert_eq!(
        layout.tray.top(),
        SETTINGS_CONFIRM_SIZE.y - RESET_TRAY_HEIGHT
    );
    assert_eq!(layout.viewport.min, Pos2::new(0.0, 512.0));
    assert_eq!(layout.viewport.size(), Vec2::new(360.0, 240.0));
    assert_eq!(layout.tray.min, Pos2::new(19.0, 512.0));
    assert_eq!(layout.tray.size(), Vec2::new(322.0, 240.0));
    assert_eq!(layout.message.min, Pos2::new(27.0, 519.0));
    assert_eq!(layout.message.size(), Vec2::new(306.0, 13.0));
    assert_eq!(layout.display.min, Pos2::new(27.0, 535.0));
    assert_eq!(layout.display.size(), Vec2::new(306.0, 45.0));
    assert_eq!(layout.keypad.min, Pos2::new(27.0, 587.0));
    assert_eq!(layout.keypad.size(), Vec2::new(206.0, 154.0));
    assert_eq!(layout.confirm.min, Pos2::new(243.0, 587.0));
    assert_eq!(layout.confirm.size(), Vec2::new(90.0, 154.0));
    for index in 0..11 {
        let key = reset_key_rect(&layout, index);
        assert!(key.left() >= layout.keypad.left() - 0.001);
        assert!(key.right() <= layout.keypad.right() + 0.001);
        assert!(key.top() >= layout.keypad.top() - 0.001);
        assert!(key.bottom() <= layout.keypad.bottom() + 0.001);
    }
    let zero = reset_key_rect(&layout, 9);
    let backspace = reset_key_rect(&layout, 10);
    assert!((zero.width() - 135.333_33).abs() < 0.001);
    assert!((zero.right() + 6.0 - backspace.left()).abs() < 0.001);
    assert!((backspace.right() - layout.keypad.right()).abs() < 0.001);
}

#[test]
fn reset_display_compresses_from_six_to_twenty_digits() {
    for length in 0..=RESET_MAX_DIGITS {
        let (count, gap, scale) = reset_display_metrics(length);
        assert_eq!(count, 6_usize.max(length));
        assert!(scale > 0.0 && scale <= 1.0);
        let width = count as f32 * 28.0 * scale + (count - 1) as f32 * gap;
        assert!(width <= 286.001, "longueur {length}, largeur {width}");
    }
    let (count, gap, scale) = reset_display_metrics(RESET_MAX_DIGITS);
    assert_eq!(count, 20);
    assert_eq!(gap, 2.0);
    assert!((scale - 248.0 / 560.0).abs() < 0.0001);
    assert_eq!(
        sanitize_confirmation_value("123456789012345678901234"),
        "12345678901234567890"
    );
}

#[test]
fn reset_confirmation_requires_the_exact_current_total() {
    assert_eq!(sanitize_confirmation_value("12a-3 4"), "1234");
    assert!(confirmation_matches("12345", 12_345));
    assert!(confirmation_matches("00123", 123));
    assert!(confirmation_matches("18446744073709551615", u64::MAX));
    assert!(!confirmation_matches("", 0));
    assert!(!confirmation_matches("123", 124));
    assert!(!confirmation_matches("18446744073709551616", u64::MAX));
    assert!(!confirmation_matches("12x", 12));
}

#[test]
fn reset_keyboard_has_eleven_non_overlapping_keys_and_a_full_height_confirm() {
    let panel = Rect::from_min_size(Pos2::ZERO, SETTINGS_CONFIRM_SIZE);
    let layout = reset_tray_layout(panel, 1.0);
    let keys = (0..11)
        .map(|index| reset_key_rect(&layout, index))
        .collect::<Vec<_>>();

    assert_eq!(keys.len(), 11);
    for (index, key) in keys.iter().enumerate() {
        for previous in &keys[..index] {
            assert!(
                !key.intersect(*previous).is_positive(),
                "chevauchement entre les touches {index} et une touche précédente"
            );
        }
    }
    assert!((keys[9].width() - (keys[0].width() * 2.0 + 6.0)).abs() < 0.001);
    assert_eq!(layout.confirm.size(), Vec2::new(90.0, 154.0));
    assert_eq!(layout.confirm.min.y, layout.keypad.min.y);
    assert_eq!(layout.confirm.max.y, layout.keypad.max.y);
    assert!(layout.confirm.left() > layout.keypad.right());
}

#[test]
fn captured_click_updates_the_live_total_used_by_confirmation() {
    let shared = shared_v2(504);
    let ignore = std::sync::atomic::AtomicBool::new(false);
    let recorded = crate::capture::record_click(&shared, &ignore)
        .unwrap()
        .unwrap();
    assert_eq!(recorded.value.virtual_clicks, 505);

    let current_total = shared.view().virtual_clicks;
    assert!(!confirmation_matches("504", current_total));
    assert!(confirmation_matches("505", current_total));
    assert_eq!(shared.view().virtual_clicks, 505);
}

#[test]
fn reset_orders_capture_before_read_between_read_and_begin_and_after_begin() {
    let ignore = std::sync::atomic::AtomicBool::new(false);

    // 1. Le clic capturé avant la lecture est inclus dans le total comparé.
    let before_read = shared_v2(504);
    crate::capture::record_click(&before_read, &ignore)
        .unwrap()
        .unwrap();
    let read_total = before_read.view().virtual_clicks;
    assert_eq!(read_total, 505);
    assert!(confirmation_matches("505", read_total));
    assert!(before_read.begin_reset(read_total, 8).is_ok());
    assert_eq!(before_read.view().virtual_clicks, 0);
    assert_eq!(before_read.view().real, 0);

    // 2. Entre la lecture et begin_reset, une non-correspondance refuse
    // prudemment le Reset au lieu de perdre ou compter deux fois le clic.
    let between = shared_v2(504);
    let read_total = between.view().virtual_clicks;
    assert!(confirmation_matches("504", read_total));
    crate::capture::record_click(&between, &ignore)
        .unwrap()
        .unwrap();
    let epoch = between.view().metadata.epoch;
    assert!(between.begin_reset(read_total, 8).is_err());
    assert_eq!(between.view().metadata.epoch, epoch);
    assert_eq!(between.view().virtual_clicks, 505);
    assert_eq!(between.view().real, 1);

    // 3. Après le point de linéarisation begin_reset, le clic appartient à
    // la nouvelle époque et reste dirty pour la sauvegarde suivante.
    let after_begin = shared_v2(504);
    let preparation = after_begin.begin_reset(504, 8).unwrap().value;
    crate::capture::record_click(&after_begin, &ignore)
        .unwrap()
        .unwrap();
    let completed = after_begin
        .complete_reset(&preparation.ticket, true)
        .unwrap();
    assert_eq!(completed.value, crate::core::v2::ResetCompletion::Persisted);
    assert_eq!(after_begin.view().metadata.epoch, 8);
    assert_eq!(after_begin.view().virtual_clicks, 1);
    assert_eq!(after_begin.view().real, 1);
    assert!(after_begin.view().dirty);
}

#[test]
fn cover_alarm_starts_on_opening_and_stops_on_every_close() {
    assert_eq!(
        cover_alarm_transition(false, true),
        Some(CoverAlarmTransition::Play)
    );
    assert_eq!(cover_alarm_transition(true, true), None);
    assert_eq!(
        cover_alarm_transition(true, false),
        Some(CoverAlarmTransition::Stop)
    );
    assert_eq!(
        cover_alarm_transition(false, false),
        Some(CoverAlarmTransition::Stop)
    );
}

#[test]
fn confirmation_leaves_navigation_available_but_writes_lock_controls() {
    let mut view = SettingsView {
        mode: DisplayMode::Normal,
        always_on_top: false,
        toggle_animation: 0.0,
        tier_sounds: true,
        tier_sounds_animation: 1.0,
        cover_open: true,
        cover_angle: 0.0,
        confirming: true,
        reset_in_flight: false,
        pulse: 0.0,
        native_wayland: false,
        allow_total_edit: true,
        total_edit_in_flight: false,
    };
    assert!(!view.interaction_locked());
    assert!(!view.close_locked());
    assert!(!options_are_locked(false, false));
    assert!(outside_action_cancels_confirmation(true, false, false));
    assert!(!outside_action_cancels_confirmation(false, false, false));

    view.reset_in_flight = true;
    assert!(view.interaction_locked());
    assert!(view.close_locked());
    assert!(options_are_locked(true, false));
    assert!(!outside_action_cancels_confirmation(true, true, false));

    view.reset_in_flight = false;
    view.total_edit_in_flight = true;
    assert!(view.interaction_locked());
    assert!(view.close_locked());
    assert!(options_are_locked(false, true));
    assert!(!outside_action_cancels_confirmation(true, false, true));

    assert!(!options_are_locked(false, false));
}

#[test]
fn normal_drag_covers_available_header_without_covering_controls() {
    let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
    for has_badge in [false, true] {
        for inventory_non_empty in [false, true] {
            let header = normal_header_rect(main, has_badge);
            let rank = normal_rank_rect(main, has_badge);
            let trophy = normal_trophy_rect(main, has_badge);
            let gear = normal_gear_rect(main, has_badge);
            let bag = normal_bag_rect(main, has_badge);
            let drags = normal_drag_rects(main, has_badge, inventory_non_empty);
            assert_eq!(drags.len(), if inventory_non_empty { 2 } else { 1 });
            for drag in &drags {
                assert_eq!(drag.bottom(), header.bottom());
                assert!(drag.right() <= rank.left() - 8.0 + 0.001);
                assert!(!drag.intersect(rank).is_positive());
                assert!(!drag.intersect(trophy).is_positive());
                assert!(!drag.intersect(gear).is_positive());
                if inventory_non_empty {
                    assert!(!drag.intersect(bag).is_positive());
                }
                assert!(drag.bottom() < main.bottom());
            }
            let display_only = Rect::from_min_size(
                Pos2::new(main.left(), header.bottom()),
                Vec2::new(main.width(), main.height() - header.height()),
            );
            assert!(drags.iter().all(|drag| drag.bottom() <= display_only.top()));
        }
    }
}

#[test]
fn normal_header_orders_logo_bag_flexible_space_rank_trophy_and_gear() {
    let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
    for has_badge in [false, true] {
        let logo = normal_logo_rect(main, has_badge);
        let bag = normal_bag_rect(main, has_badge);
        let rank = normal_rank_rect(main, has_badge);
        let trophy = normal_trophy_rect(main, has_badge);
        let gear = normal_gear_rect(main, has_badge);
        let drags = normal_drag_rects(main, has_badge, true);
        assert!(logo.right() < bag.left());
        assert!(bag.right() < drags[1].left());
        assert!(drags[1].right() < rank.left());
        assert!(rank.right() < trophy.left());
        assert!(trophy.right() < gear.left());
        assert!(gear.right() <= main.right());
    }
}

#[test]
fn always_on_top_is_disabled_by_default() {
    assert_eq!(default_window_level(), WindowLevel::Normal);
}

#[test]
fn always_on_top_maps_to_the_native_window_level() {
    assert_eq!(window_level(true), WindowLevel::AlwaysOnTop);
    assert_eq!(window_level(false), WindowLevel::Normal);
}

#[test]
fn gear_is_selected_only_when_settings_is_the_destination() {
    assert!(!settings_panel_selected(None));
    assert!(settings_panel_selected(Some(PanelKind::Settings)));
    assert!(!settings_panel_selected(Some(PanelKind::Ranking)));
    assert!(!settings_panel_selected(Some(PanelKind::Inventory)));
}

#[test]
fn gear_teeth_are_eight_compact_radial_shapes() {
    assert_eq!(GEAR_TEETH, 8);
    for index in 0..GEAR_TEETH {
        let angle = index as f32 * std::f32::consts::TAU / GEAR_TEETH as f32;
        for point in gear_tooth_points(Pos2::ZERO, 10.0, angle) {
            let radius = (point.x * point.x + point.y * point.y).sqrt();
            assert!((radius - 7.0).abs() < 0.001 || (radius - 10.0).abs() < 0.001);
        }
    }
}

#[test]
fn normal_status_never_covers_the_counter() {
    let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
    let badge = normal_badge_rect(main);
    let counter = normal_badge_counter_rect(main, badge);
    let status = normal_status_rect(main, Some(badge));
    assert_eq!(status, badge);
    assert!(!status.intersect(counter).is_positive());

    let header_height = normal_header_rect(main, false).height();
    let plain_counter = Rect::from_min_size(
        Pos2::new(main.left(), main.top() + header_height),
        Vec2::new(main.width(), 86.0),
    );
    let plain_status = normal_status_rect(main, None);
    assert!(!plain_status.intersect(plain_counter).is_positive());
}

#[test]
fn normal_badge_layout_centers_counter_on_window_and_keeps_name_at_bottom() {
    let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
    let badge = normal_badge_rect(main);
    let counter = normal_badge_counter_rect(main, badge);
    let name = normal_badge_name_rect(main, badge);
    assert_eq!(badge.min, Pos2::new(12.0, 68.0));
    assert_eq!(badge.max, Pos2::new(140.0, 196.0));
    assert_eq!(badge.size(), Vec2::splat(128.0));
    assert_eq!(main.bottom() - badge.bottom(), NORMAL_BADGE_MARGIN_BOTTOM);
    assert_eq!(counter.min, Pos2::new(152.0, 46.0));
    assert_eq!(counter.max, Pos2::new(348.0, 172.0));
    assert!(main.center().y > counter.top());
    assert!(main.center().y < counter.bottom());
    assert!(counter.left() >= badge.right() + NORMAL_BADGE_NAME_GAP);
    assert!(counter.right() <= main.right() - NORMAL_BADGE_MARGIN_X);
    assert!(counter.bottom() <= name.top());
    assert_eq!(name.bottom(), main.bottom() - NORMAL_BADGE_MARGIN_BOTTOM);
    assert_eq!(name.height(), NORMAL_BADGE_NAME_HEIGHT);
    assert_eq!(NORMAL_BADGE_NAME_FONT_SIZE, 14.0);
    assert_eq!(NORMAL_BADGE_NAME_MIN_FONT_SIZE, 9.0);
    assert_eq!(normal_badge_name_preferred_font_size(badge), Some(14.0));
    let tiny_badge = Rect::from_min_size(Pos2::ZERO, Vec2::splat(12.0));
    assert_eq!(normal_badge_name_preferred_font_size(tiny_badge), None);
}

#[test]
fn normal_badge_total_grows_for_short_totals_and_stays_centered() {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 320.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
            let badge = normal_badge_rect(main);
            let counter = normal_badge_counter_rect(main, badge);
            let name = normal_badge_name_rect(main, badge);
            let mut previous_font_size = f32::INFINITY;
            for (index, total) in [500, 2_000_000, u64::MAX].into_iter().enumerate() {
                let formatted = format_total(total);
                let layout = normal_badge_counter_text_layout(ui, main, counter, &formatted)
                    .expect("layout du compteur Normal");
                let clicks_size =
                    measure_text(ui, "CLICS", NORMAL_BADGE_CLICS_FONT_SIZE, 900, 0.18);
                let clicks_painted =
                    egui::Align2::CENTER_CENTER.anchor_size(layout.clicks_center, clicks_size);
                assert!((layout.total_rect.center().y - main.center().y).abs() < 0.01);
                assert!(layout.font_size < previous_font_size);
                if index == 0 {
                    assert!(layout.font_size > 30.0);
                }
                previous_font_size = layout.font_size;
                assert!(layout.total_rect.left() >= counter.left() - 0.01);
                assert!(layout.total_rect.right() <= counter.right() + 0.01);
                assert!(layout.total_rect.top() >= counter.top() - 0.01);
                assert!(layout.total_rect.bottom() <= clicks_painted.top() + 0.01);
                let clicks_gap = clicks_painted.top() - layout.total_rect.bottom();
                assert!((clicks_gap - NORMAL_BADGE_COUNTER_SECTION_GAP).abs() < 0.01);
                assert!(clicks_painted.bottom() <= counter.bottom() + 0.01);
                assert!(counter.bottom() <= name.top());
            }
        });
    });
}

#[test]
fn every_badge_name_fits_the_small_bottom_strip_with_real_lato_metrics() {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 320.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
            let badge_rect = normal_badge_rect(main);
            let name_rect = normal_badge_name_rect(main, badge_rect);
            for badge in crate::core::BADGES.iter() {
                let font_size = fit_font_size_with_min(
                    name_rect.width(),
                    NORMAL_BADGE_NAME_FONT_SIZE,
                    NORMAL_BADGE_NAME_MIN_FONT_SIZE,
                    |size| measure_text(ui, badge.name, size, 800, -0.02).x,
                );
                let measured = measure_text(ui, badge.name, font_size, 800, -0.02);
                assert!(font_size <= NORMAL_BADGE_NAME_FONT_SIZE);
                assert!(font_size >= NORMAL_BADGE_NAME_MIN_FONT_SIZE);
                assert!(
                    measured.x <= name_rect.width() + 0.01,
                    "Nom trop large : {} {measured:?}",
                    badge.name
                );
                let painted = egui::Align2::LEFT_BOTTOM
                    .anchor_size(Pos2::new(name_rect.left(), name_rect.bottom()), measured);
                assert!(painted.top() >= name_rect.top() - 1.0);
                assert!(painted.bottom() <= name_rect.bottom() + 0.01);
            }
        });
    });
}

#[test]
fn ultra_collector_halos_are_progressive_and_alive() {
    let styles = crate::core::BADGES[11..18]
        .iter()
        .map(|badge| halo_style(badge).expect("halo Ultra Collector"))
        .collect::<Vec<_>>();
    for pair in styles.windows(2) {
        assert!(pair[1].strength > pair[0].strength);
        assert!(pair[1].radius > pair[0].radius);
        assert!(pair[1].border_strength > pair[0].border_strength);
    }
    let ultimate = halo_style(&crate::core::BADGES[18]).expect("halo Ultime");
    assert!(ultimate.strength > styles[6].strength * 2.0);
    assert!(ultimate.radius > styles[6].radius);
    assert!(halo_style(&crate::core::BADGES[0]).is_none());

    let style = styles[0];
    let (first_offset, first_pulse) = halo_motion(style, 0.0);
    let (second_offset, second_pulse) = halo_motion(style, 0.37);
    let delta = first_offset - second_offset;
    assert!(delta.x.abs() + delta.y.abs() > 0.001);
    assert!((first_pulse - second_pulse).abs() > 0.0001);
    for (offset, pulse) in [halo_motion(style, 0.0), halo_motion(style, 0.37)] {
        assert!(offset.x.abs() <= style.drift + 0.001);
        assert!(offset.y.abs() <= style.drift * 0.65 + 0.001);
        assert!((pulse - 1.0).abs() <= style.pulse + 0.001);
    }
}

#[test]
fn maximum_total_fits_every_counter_with_real_lato_metrics() {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 320.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let formatted = format_total(u64::MAX);
            let compact = Rect::from_min_size(Pos2::ZERO, COMPACT_SIZE);
            let main = Rect::from_min_size(Pos2::ZERO, NORMAL_SIZE);
            let badge = normal_badge_rect(main);
            let normal_counter = normal_badge_counter_rect(main, badge);
            for (width, preferred) in [
                (compact_layout(compact, false).text_rect.width(), 44.0),
                (compact_layout(compact, true).text_rect.width(), 44.0),
                (NORMAL_SIZE.x - 50.0, 52.0),
            ] {
                let font_size = fitted_font_size(ui, &formatted, width, preferred);
                let measured = measure_text(ui, &formatted, font_size, 900, -0.045);
                assert!(
                    measured.x <= width + 0.01,
                    "Total maximal trop large : {measured:?} pour {width}px à {font_size}px"
                );
            }
            let layout = normal_badge_counter_text_layout(ui, main, normal_counter, &formatted)
                .expect("layout Normal du total maximal");
            let measured = measure_text(ui, &formatted, layout.font_size, 900, -0.045);
            assert!(
                measured.x <= normal_counter.width() + 0.01,
                "Total Normal maximal trop large : {measured:?}"
            );
            assert!(layout.total_rect.left() >= normal_counter.left() - 0.01);
            assert!(layout.total_rect.right() <= normal_counter.right() + 0.01);
        });
    });
}

#[test]
fn css_alpha_is_premultiplied_in_gamma_space() {
    assert_eq!(
        alpha(Color32::from_rgb(255, 64, 32), 128).to_array(),
        [128, 32, 16, 128]
    );
    assert_eq!(
        color_from_straight([1.0, 0.5, 0.0, 0.5]).to_array(),
        [128, 64, 0, 128]
    );
}

#[test]
fn css_gradients_interpolate_premultiplied_channels() {
    let first = color_from_straight([1.0, 0.0, 0.0, 0.5]);
    let second = color_from_straight([0.0, 0.0, 1.0, 1.0]);
    let mixed = straight_rgba(mix_css(first, second, 0.5));
    assert!((mixed[0] - 1.0 / 3.0).abs() < 0.01);
    assert!(mixed[1].abs() < 0.01);
    assert!((mixed[2] - 2.0 / 3.0).abs() < 0.01);
    assert!((mixed[3] - 0.75).abs() < 0.01);
}

#[test]
fn css_source_over_preserves_premultiplied_alpha() {
    let front = color_from_straight([1.0, 0.0, 0.0, 0.5]);
    let back = color_from_straight([0.0, 0.0, 1.0, 0.5]);
    let composed = premultiplied_rgba(over(front, back));
    assert!((composed[0] - 0.5).abs() < 0.01);
    assert!(composed[1].abs() < 0.01);
    assert!((composed[2] - 0.25).abs() < 0.01);
    assert!((composed[3] - 0.75).abs() < 0.01);
}
