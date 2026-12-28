//! Responsive Battery Telemetry Dashboard screen.

use egui::{vec2, Align, Align2, CornerRadius, FontId, Layout, Margin, RichText, Stroke, Ui};

use crate::models::BatteryTelemetryState;
use crate::theme::{
    bold_text, medium_font, medium_text, with_alpha, OxidePalette, ResponsiveLayout, ADVISORY_AMBER,
    CRITICAL_RED, OPTIMAL_GREEN,
};
use crate::ui::components::{
    draw_arc, fixed_sub_card, icon_chip, inner_bubble, pill_badge, section_card,
    telemetry_row_pill, VectorIcon,
};

pub fn show(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    battery: &BatteryTelemetryState,
    animated_progress: f32,
    animated_capacity: f32,
) {
    // 1. CHARGING ACTIVE & 250° ARC GAUGE CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            let badge_w = ui
                .painter()
                .layout_no_wrap(
                    battery.charger_type_badge.clone(),
                    medium_font(layout.badge_text_size),
                    palette.on_surface,
                )
                .size()
                .x
                + 22.0;
            let left_max = (ui.available_width() - badge_w - 8.0).max(100.0);

            ui.allocate_ui(vec2(left_max, 0.0), |ui| {
                ui.horizontal(|ui| {
                    let dot_color = if battery.is_charging {
                        OPTIMAL_GREEN
                    } else {
                        palette.on_surface
                    };
                    let (dot_rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 8.0, with_alpha(dot_color, 0.18));
                    ui.painter().circle_filled(dot_rect.center(), 4.5, dot_color);
                    ui.add(
                        egui::Label::new(bold_text(
                            &battery.header_status_text,
                            layout.header_title_size,
                            palette.on_surface,
                        ))
                        .wrap(),
                    );
                });
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                pill_badge(
                    ui,
                    &battery.charger_type_badge,
                    palette.inner_card_surface,
                    palette.on_surface,
                    palette.border_strong,
                    12,
                    layout.badge_text_size,
                );
            });
        });

        ui.add_space(12.0);

        // Responsive 250° circular battery gauge
        let (gauge_box, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), layout.gauge_size),
            egui::Sense::hover(),
        );
        let center = gauge_box.center();

        draw_arc(
            ui.painter(),
            center,
            layout.gauge_radius,
            145.0,
            250.0,
            Stroke::new(layout.gauge_stroke, palette.gauge_track),
        );
        draw_arc(
            ui.painter(),
            center,
            layout.gauge_radius,
            145.0,
            250.0 * animated_progress.clamp(0.0, 1.0),
            Stroke::new(layout.gauge_stroke, palette.gauge_arc),
        );

        ui.painter().text(
            center + vec2(0.0, -layout.gauge_size * 0.065),
            Align2::CENTER_CENTER,
            format!("{}%", battery.level_percent),
            medium_font(layout.gauge_pct_size),
            palette.on_surface,
        );
        ui.painter().text(
            center + vec2(0.0, layout.gauge_size * 0.105),
            Align2::CENTER_CENTER,
            &battery.status_label,
            medium_font(if layout.is_compact { 11.8 } else { 13.0 }),
            palette.on_surface,
        );
        ui.painter().text(
            center + vec2(0.0, layout.gauge_size * 0.205),
            Align2::CENTER_CENTER,
            &battery.time_estimate_text,
            FontId::proportional(if layout.is_compact { 11.2 } else { 12.5 }),
            palette.on_surface_variant,
        );

        ui.add_space(10.0);

        // Inner 3-Column Electric Telemetry Strip (Wattage | Current | Voltage)
        inner_bubble(
            ui,
            palette,
            Some(palette.border_subtle),
            18,
            Margin::symmetric(8, 14),
            |ui| {
                let col_w = ui.available_width() / 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    metric_col(
                        ui,
                        palette,
                        layout,
                        col_w,
                        "Wattage",
                        &format!("{:.1} W", battery.wattage),
                    );
                    metric_col(
                        ui,
                        palette,
                        layout,
                        col_w,
                        "Current",
                        &format!("{} mA", battery.current_ma),
                    );
                    metric_col(
                        ui,
                        palette,
                        layout,
                        col_w,
                        "Voltage",
                        &format!("{:.2} V", battery.voltage_v),
                    );
                });
            },
        );
    });

    ui.add_space(layout.card_gap);

    // 2. ESTIMATED BATTERY HEALTH CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            let badge_color = if battery.health_percentage >= 90 {
                OPTIMAL_GREEN
            } else if battery.health_percentage >= 80 {
                ADVISORY_AMBER
            } else {
                CRITICAL_RED
            };
            let badge_w = ui
                .painter()
                .layout_no_wrap(
                    battery.health_badge_text.clone(),
                    medium_font(layout.badge_text_size),
                    badge_color,
                )
                .size()
                .x
                + 22.0;
            let left_max = (ui.available_width() - badge_w - 8.0).max(110.0);

            ui.allocate_ui(vec2(left_max, 0.0), |ui| {
                ui.horizontal(|ui| {
                    icon_chip(ui, palette, VectorIcon::Heart);
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(bold_text(
                            "ESTIMATED BATTERY HEALTH",
                            layout.header_title_size,
                            palette.on_surface,
                        ))
                        .wrap(),
                    );
                });
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                pill_badge(
                    ui,
                    &battery.health_badge_text,
                    with_alpha(badge_color, 0.14),
                    badge_color,
                    with_alpha(badge_color, 0.55),
                    12,
                    layout.badge_text_size,
                );
            });
        });

        ui.add_space(14.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Estimated Usable Capacity")
                    .size(layout.body_size)
                    .color(palette.on_surface_variant),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(medium_text(
                    format!(
                        "{} / {} mAh",
                        battery.estimated_actual_mah, battery.design_capacity_mah
                    ),
                    layout.body_size,
                    palette.on_surface,
                ));
            });
        });

        ui.add_space(10.0);

        let cap_fraction = animated_capacity.clamp(0.0, 1.0);
        let (bar_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 10.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(5), palette.inner_card_surface);
        let mut fill_rect = bar_rect;
        fill_rect.set_width(bar_rect.width() * cap_fraction);
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(5), palette.gauge_arc);

        ui.add_space(14.0);

        // 3 perfectly equal-height sub-cards aligned top-to-bottom on every phone width
        let gap = layout.sub_gap;
        let sub_w = ((ui.available_width() - gap * 2.0) / 3.0).max(76.0);
        let sub_h = layout.health_sub_height;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            health_sub_card(
                ui,
                palette,
                layout,
                sub_w,
                sub_h,
                "h_design",
                "Design Capacity",
                &format!("{} mAh", battery.design_capacity_mah),
                "OEM Factory\nSpec",
            );
            health_sub_card(
                ui,
                palette,
                layout,
                sub_w,
                sub_h,
                "h_actual",
                "Estimated Actual",
                &format!("{} mAh", battery.estimated_actual_mah),
                &format!("{}% Wear Level", battery.wear_level_percent),
            );
            health_sub_card(
                ui,
                palette,
                layout,
                sub_w,
                sub_h,
                "h_cycles",
                "Charge Cycles",
                &format!("{}", battery.charge_cycles),
                &battery.cycle_source.replace(" (", "\n("),
            );
        });
    });

    ui.add_space(layout.card_gap);

    // 3. DETAILED BATTERY TELEMETRY CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.label(bold_text(
            "DETAILED BATTERY TELEMETRY",
            layout.header_title_size,
            palette.on_surface,
        ));
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 8.0;

        let strain_color = if battery.cathode_lattice_strain < 1.2 {
            OPTIMAL_GREEN
        } else if battery.cathode_lattice_strain < 2.2 {
            ADVISORY_AMBER
        } else {
            CRITICAL_RED
        };

        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Battery Temperature",
            &format!(
                "{:.1}°C ({:.1}°F)",
                battery.temperature_celsius, battery.temperature_fahrenheit
            ),
            None,
        );
        telemetry_row_pill(ui, palette, layout, "Cell Technology", &battery.technology, None);
        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Battery Health Status",
            &battery.health_status_text,
            Some(palette.on_surface_variant),
        );
        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Charge Cycle Count",
            &format!("{} cycles", battery.charge_cycles),
            None,
        );
        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Charge Counter",
            &format!("{} mAh", battery.charge_counter_mah),
            None,
        );
        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Average Current",
            &format!("{} mA", battery.average_current_ma),
            None,
        );
        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Cathode Lattice Strain",
            &format!("{:.2}x", battery.cathode_lattice_strain),
            Some(strain_color),
        );
        telemetry_row_pill(
            ui,
            palette,
            layout,
            "Thermal Current Limit",
            &format!("{} mA max", battery.recommended_thermal_max_ma),
            None,
        );
    });

    ui.add_space(layout.card_gap);

    // 4. BATTERY HEALTH TIP CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.label(medium_text(&battery.battery_tip_title, layout.body_size + 1.5, palette.on_surface));
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(&battery.battery_tip_body)
                    .size(layout.body_size - 0.5)
                    .color(palette.on_surface_variant),
            )
            .wrap(),
        );
    });
}

fn metric_col(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    width: f32,
    label: &str,
    value: &str,
) {
    ui.allocate_ui(vec2(width, 46.0), |ui| {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new(label)
                    .size(layout.small_size + 0.5)
                    .color(palette.on_surface_variant),
            );
            ui.label(medium_text(
                value,
                if layout.is_compact { 15.0 } else { 17.0 },
                palette.on_surface,
            ));
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn health_sub_card(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    width: f32,
    height: f32,
    id_salt: &str,
    title: &str,
    value: &str,
    subtitle: &str,
) {
    let val_size = if layout.is_compact { 13.5 } else { 14.8 };
    fixed_sub_card(
        ui,
        palette,
        width,
        height,
        layout.inner_radius,
        false,
        id_salt,
        |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .size(layout.small_size)
                        .color(palette.on_surface_variant),
                )
                .wrap(),
            );
            ui.label(medium_text(value, val_size, palette.on_surface));
            ui.add(
                egui::Label::new(
                    RichText::new(subtitle)
                        .size(layout.small_size - 0.6)
                        .color(with_alpha(palette.on_surface, 0.78)),
                )
                .wrap(),
            );
        },
    );
}
