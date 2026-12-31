use super::*;

fn diagnostic_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(color)).wrap(true));
}

fn diagnostic_heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(egui::RichText::new(text).size(11.0).color(HAIR).strong()).wrap(true));
    ui.add_space(4.0);
}

pub(super) fn diagnostic_scroll(
    ui: &mut egui::Ui,
    body_rect: Rect,
    content: impl FnOnce(&mut egui::Ui),
) {
    let visible = ui.clip_rect().intersect(body_rect);
    ui.set_clip_rect(visible);
    ui.set_max_size(body_rect.size());
    let scroll = egui::ScrollArea::vertical()
        .id_source("diagnostic_body")
        .max_height(body_rect.height())
        .auto_shrink([false, false]);
    scroll.show(ui, |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(visible));
        content(ui);
    });
}

#[allow(clippy::too_many_lines)]
pub(super) fn show_diagnostic_ui(
    ui: &mut egui::Ui,
    panel_rect: Rect,
    view: DiagnosticView<'_>,
    side: PanelSide,
) -> InterfaceActions {
    let DiagnosticView {
        capture,
        network,
        manual_peer_value,
        diagnostic_error,
        diagnostic_notice,
        native_wayland,
    } = view;
    let mut actions = InterfaceActions::default();
    let rounding = side.panel(20.0);
    ui.set_clip_rect(ui.clip_rect().intersect(panel_rect));
    paint_gradient_rect(
        ui,
        panel_rect,
        rounding,
        155.0,
        &[
            GradientStop {
                at: 0.0,
                color: PANEL_LIGHT,
            },
            GradientStop {
                at: 1.0,
                color: NAVY,
            },
        ],
        None,
        Stroke::new(1.0_f32, PINK),
    );

    let header_rect = Rect::from_min_size(
        panel_rect.min + Vec2::new(1.0, 1.0),
        Vec2::new(panel_rect.width() - 2.0, 44.0),
    );
    ui.painter().line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0_f32, alpha(HAIR, 0x22)),
    );
    paint_text(
        ui,
        Pos2::new(header_rect.left() + 18.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Diagnostic",
        17.0,
        850,
        WHITE,
        0.0,
    );
    let close_rect = Rect::from_center_size(
        Pos2::new(header_rect.right() - 30.0, header_rect.center().y),
        Vec2::splat(32.0),
    );
    let close_response = ui
        .interact(close_rect, Id::new("v05_close_diagnostic"), Sense::click())
        .on_hover_text("Revenir aux Paramètres");
    if close_response.clicked() {
        actions.close_diagnostic = true;
    }
    paint_close_icon(ui, close_rect, MUTED);
    paint_focus(ui, close_rect, &close_response, Rounding::same(8.0));

    let drag_rect = Rect::from_min_max(
        header_rect.min,
        Pos2::new(close_rect.left() - 8.0, header_rect.bottom()),
    );
    let drag_response = ui.interact(
        drag_rect,
        Id::new("v05_diagnostic_drag"),
        if native_wayland {
            Sense::hover()
        } else {
            Sense::drag()
        },
    );
    actions.start_drag = drag_response.drag_started() && !native_wayland;

    let body_rect = Rect::from_min_max(
        Pos2::new(panel_rect.left() + 19.0, header_rect.bottom() + 10.0),
        Pos2::new(panel_rect.right() - 19.0, panel_rect.bottom() - 42.0),
    );
    ui.allocate_ui_at_rect(body_rect, |ui| {
        diagnostic_scroll(ui, body_rect, |ui| {
            diagnostic_heading(ui, "CAPTURE PHYSIQUE");
            match capture.as_ref() {
                Some(status) => {
                    let backend = if status.active {
                        "Backend actif"
                    } else {
                        "Backend configuré"
                    };
                    diagnostic_text(ui, &format!("{backend} : {}", status.backend), TEXT);
                    let (state, state_color) = if status.active {
                        if status.errors.is_empty() {
                            ("État : capture active.", HAIR)
                        } else {
                            ("État : capture partielle. Un pointeur est inaccessible.", ERROR)
                        }
                    } else if status.errors.is_empty() {
                        ("État : surveillance à chaud active, aucun pointeur détecté.", MUTED)
                    } else {
                        ("État : inactive. Aucun pointeur candidat accessible.", ERROR)
                    };
                    diagnostic_text(ui, state, state_color);
                    if !status.active && status.errors.is_empty() {
                        ui.label("Branchez une souris. La détection reste automatique.");
                    }
                    #[cfg(windows)]
                    if !status.active && status.can_retry {
                        ui.label("Autoriser Strike Counter à relancer la capture des clics ?");
                    }
                    #[cfg(target_os = "linux")]
                    {
                        let denied = status
                            .errors
                            .iter()
                            .any(|error| error.contains("Pointeur détecté, accès refusé"));
                        let offer = denied || (!status.active && !status.scanning);
                        actions.retry_capture |= input_access::show(ui, offer);
                    }
                    diagnostic_text(
                        ui,
                        "Règle du domaine : 1 clic physique = +1 réel et +1 virtuel, sans clic d’IHM ajouté.",
                        MUTED,
                    );
                    if status.devices.is_empty() {
                        diagnostic_text(ui, "Périphériques capturés : aucun.", MUTED);
                    } else {
                        diagnostic_text(ui, "Périphériques capturés :", TEXT);
                        for device in &status.devices {
                            diagnostic_text(ui, &format!("• {device}"), TEXT);
                        }
                    }
                    for error in &status.errors {
                        diagnostic_text(ui, error, ERROR);
                    }
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(
                            status.can_retry,
                            egui::Button::new(if cfg!(windows) {
                                "Autoriser et réessayer"
                            } else {
                                "Réessayer la détection"
                            }),
                        )
                        .clicked()
                    {
                        actions.retry_capture = true;
                    }
                }
                None => {
                    diagnostic_text(
                        ui,
                        "Capture désactivée ou indisponible. Aucun backend actif n’est déclaré.",
                        ERROR,
                    );
                }
            }

            ui.add_space(10.0);
            ui.separator();
            diagnostic_heading(ui, "RÉSEAU LOCAL");
            match network.as_ref() {
                Some(diagnostic) => {
                    let mut choice = diagnostic.preferred;
                    egui::ComboBox::from_id_source("lan_interface")
                        .selected_text(
                            choice.map_or_else(|| "Automatique".into(), |ip| ip.to_string()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut choice, None, "Automatique");
                            for ip in &diagnostic.interfaces {
                                ui.selectable_value(&mut choice, Some(*ip), ip.to_string());
                            }
                        });
                    if choice != diagnostic.preferred {
                        actions.interface = Some(choice);
                    }
                    if choice.is_some_and(|ip| !diagnostic.interfaces.contains(&ip)) {
                        ui.label("Interface absente. Repli automatique temporaire.");
                    }
                    if let Some(age) = diagnostic.sync_age {
                        ui.label(format!("Dernière synchronisation HTTP il y a {age} s"));
                    } else {
                        ui.label("Aucun échange HTTP validé sur ce réseau.");
                    }
                    diagnostic_text(
                        ui,
                        &format!(
                            "Adresse HTTP locale : {}:{}",
                            diagnostic.local_addr, diagnostic.local_port
                        ),
                        TEXT,
                    );
                    diagnostic_text(
                        ui,
                        &format!("Découverte : {}", diagnostic.mode.label()),
                        TEXT,
                    );
                    if let Some(address) = diagnostic.mdns_local {
                        diagnostic_text(ui, &format!("Socket mDNS local : {address}"), MUTED);
                    }
                    diagnostic_text(
                        ui,
                        if diagnostic.available {
                            "Runtime réseau : disponible."
                        } else {
                            "Runtime réseau : dégradé ou arrêté. Le comptage local continue."
                        },
                        if diagnostic.available { HAIR } else { ERROR },
                    );
                    if let Some(reason) = diagnostic.fallback_reason.as_deref() {
                        diagnostic_text(ui, &format!("Raison du repli : {reason}"), ERROR);
                    }
                    diagnostic_text(
                        ui,
                        &format!("Pairs manuels dans cette session : {}", diagnostic.manual_peers),
                        MUTED,
                    );
                    diagnostic_text(
                        ui,
                        "Secours manuel : sur l’autre PC, relever son adresse HTTP locale ci-dessus, puis saisir IPv4:port ici. Validation HTTP et protocole requises. Pair non persisté.",
                        MUTED,
                    );
                    ui.add_space(5.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut *manual_peer_value)
                            .desired_width((body_rect.width() - 12.0).max(80.0))
                            .hint_text("192.168.1.20:43127"),
                    );
                    ui.add_space(5.0);
                    if ui.add(egui::Button::new("Valider et ajouter")).clicked() {
                        actions.add_manual_peer = true;
                    }
                }
                None => {
                    diagnostic_text(
                        ui,
                        "Runtime réseau indisponible. Le comptage et le classement local restent utilisables ; l’ajout manuel est désactivé.",
                        ERROR,
                    );
                }
            }
        });
    });

    if let Some(message) = diagnostic_error.or(diagnostic_notice) {
        paint_text(
            ui,
            Pos2::new(panel_rect.center().x, panel_rect.bottom() - 19.0),
            egui::Align2::CENTER_CENTER,
            &shorten(message, 82),
            10.0,
            500,
            if diagnostic_error.is_some() {
                ERROR
            } else {
                HAIR
            },
            0.0,
        );
    }
    actions
}
