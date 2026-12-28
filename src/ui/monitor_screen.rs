//! Franco Kernel Manager–style Battery Monitor screen.
//! Displays live Screen On (Active), Screen Off, and Idle (Doze) drain %/hour rates,
//! a color-coded live discharge history chart, notification panel status,
//! and per-app battery usage breakdown.

use std::collections::HashMap;

use egui::{vec2, Align, Align2, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Shape, Stroke, StrokeKind, TextureHandle, Ui};

use crate::models::BatteryMonitorSnapshot;
use crate::theme::{
    bold_text, medium_font, medium_text, with_alpha, OxidePalette, ResponsiveLayout, ADVISORY_AMBER,
    CRITICAL_RED, OPTIMAL_GREEN,
};
use crate::ui::components::{
    action_button, card_header, fixed_sub_card, inner_bubble, pill_badge, section_card,
    telemetry_row_pill, uniform_option_bubble, VectorIcon,
};

pub enum MonitorAction {
    ToggleRunning(bool),
    ResetSession,
    GrantUsageAccess,
    GrantNotifications,
}

fn format_duration(secs: i64) -> String {
    let s = secs.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let rem_s = s % 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m {rem_s}s")
    } else {
        format!("{rem_s}s")
    }
}

fn format_duration_ms(ms: i64) -> String {
    format_duration(ms / 1000)
}

pub fn show(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    mon: &BatteryMonitorSnapshot,
    design_capacity_mah: i32,
    app_icons: &HashMap<String, Option<TextureHandle>>,
) -> Option<MonitorAction> {
    let mut action: Option<MonitorAction> = None;

    let active_rate = mon.active_rate_pct_hr();
    let off_rate = mon.screen_off_rate_pct_hr();
    let idle_rate = mon.idle_rate_pct_hr();
    let combined_rate = mon.combined_rate_pct_hr();
    let deep_sleep_pct = mon.deep_sleep_ratio_pct();

    // 1. LIVE MONITOR CONTROL & NOTIFICATION STATUS CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            let (status_lbl, status_col) = if mon.is_running {
                ("Live Active", OPTIMAL_GREEN)
            } else {
                ("Stopped", ADVISORY_AMBER)
            };
            let badge_w = ui
                .painter()
                .layout_no_wrap(
                    status_lbl.to_string(),
                    medium_font(layout.badge_text_size),
                    status_col,
                )
                .size()
                .x
                + 24.0;
            let header_max = (ui.available_width() - badge_w - 8.0).max(120.0);

            card_header(
                ui,
                palette,
                layout,
                VectorIcon::Bolt,
                "BATTERY MONITOR",
                Some("Active • Screen Off • Idle %/hr + Live Notification"),
                Some(header_max),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                pill_badge(
                    ui,
                    status_lbl,
                    with_alpha(status_col, 0.14),
                    status_col,
                    with_alpha(status_col, 0.55),
                    12,
                    layout.badge_text_size,
                );
            });
        });

        ui.add_space(12.0);

        let bw = (ui.available_width() - 8.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let toggle_lbl = if mon.is_running {
                "Stop Monitor"
            } else {
                "Start Monitor"
            };
            if uniform_option_bubble(ui, palette, layout, toggle_lbl, mon.is_running, None, bw)
                .clicked()
            {
                action = Some(MonitorAction::ToggleRunning(!mon.is_running));
            }
            if uniform_option_bubble(ui, palette, layout, "Reset Session", false, None, bw).clicked()
            {
                action = Some(MonitorAction::ResetSession);
            }
        });

        ui.add_space(10.0);

        // Live state & quick metrics strip reusing the exact Screen On x.x%/h metric
        let temp_c = mon.temp_tenths_c as f32 / 10.0;
        let live_rate_text = if mon.is_charging {
            "Charging".to_string()
        } else {
            BatteryMonitorSnapshot::format_pct_per_hour(active_rate)
        };
        let state_text = if mon.is_charging {
            "Charging (drain paused)"
        } else if mon.is_idle_doze {
            "Idle / Doze"
        } else if mon.is_screen_on {
            "Screen On (Active)"
        } else {
            "Screen Off"
        };

        inner_bubble(
            ui,
            palette,
            Some(palette.border_subtle),
            layout.inner_radius,
            Margin::symmetric(12, 10),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("State: {state_text}"))
                            .size(layout.small_size + 0.5)
                            .color(palette.on_surface),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(medium_text(
                            format!("{}%", mon.current_level_pct),
                            layout.body_size,
                            palette.on_surface,
                        ));
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Session {} • {} mA • {:.1}°C • {}",
                        format_duration(mon.total_elapsed_secs),
                        mon.current_ma,
                        temp_c,
                        live_rate_text
                    ))
                    .size(layout.small_size)
                    .color(palette.on_surface_variant),
                );
            },
        );

        // Show notification permission banner if missing
        if !mon.notification_granted {
            ui.add_space(10.0);
            inner_bubble(
                ui,
                palette,
                Some(with_alpha(ADVISORY_AMBER, 0.6)),
                layout.inner_radius,
                Margin::symmetric(12, 10),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Notification permission is required to show the live monitor in your notification panel.")
                                .size(layout.small_size)
                                .color(palette.on_surface),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    if action_button(ui, palette, "Allow Notification Panel", true, 38.0).clicked() {
                        action = Some(MonitorAction::GrantNotifications);
                    }
                },
            );
        }
    });

    ui.add_space(layout.card_gap);

    // 2. FKM-STYLE 2x2 DRAIN RATES GRID (Active | Screen Off | Idle | Total / Projected)
    section_card(ui, palette, layout, None, |ui| {
        ui.label(bold_text(
            "DRAIN RATE BREAKDOWN (%/HR)",
            layout.header_title_size,
            palette.on_surface,
        ));
        ui.add_space(12.0);

        let gap = layout.sub_gap;
        let card_w = ((ui.available_width() - gap) * 0.5).max(110.0);
        let card_h = if layout.is_compact { 108.0 } else { 104.0 };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            rate_tile(
                ui,
                palette,
                layout,
                card_w,
                card_h,
                "r_active",
                "Active (Screen On)",
                &BatteryMonitorSnapshot::format_pct_per_hour(active_rate),
                &format!("-{:.1}%  •  {:.0} mAh", mon.active_drain_pct, mon.active_drain_mah),
                &format!("Time: {}", format_duration(mon.active_secs)),
                if active_rate > 14.0 { CRITICAL_RED } else if active_rate > 9.0 { ADVISORY_AMBER } else { palette.primary },
            );
            rate_tile(
                ui,
                palette,
                layout,
                card_w,
                card_h,
                "r_off",
                "Screen Off Drain",
                &format!("{off_rate:.1} %/h"),
                &format!("-{:.1}%  •  {:.0} mAh", mon.screen_off_drain_pct, mon.screen_off_drain_mah),
                &format!("Time: {}", format_duration(mon.screen_off_secs)),
                if off_rate > 3.5 { ADVISORY_AMBER } else { OPTIMAL_GREEN },
            );
        });

        ui.add_space(gap);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            rate_tile(
                ui,
                palette,
                layout,
                card_w,
                card_h,
                "r_idle",
                "Idle / Deep Sleep",
                &format!("{idle_rate:.1} %/h"),
                &format!("-{:.1}%  •  {:.0} mAh", mon.idle_drain_pct, mon.idle_drain_mah),
                &format!("{} ({:.0}% Doze)", format_duration(mon.idle_secs), deep_sleep_pct),
                if idle_rate > 1.8 { ADVISORY_AMBER } else { OPTIMAL_GREEN },
            );
            let est_hours_left = if active_rate > 0.2 {
                let hrs = mon.current_level_pct as f32 / active_rate;
                format!("~{hrs:.1}h screen-on left")
            } else {
                "Collecting data...".to_string()
            };
            rate_tile(
                ui,
                palette,
                layout,
                card_w,
                card_h,
                "r_total",
                "Combined Session",
                &format!("{combined_rate:.1} %/h"),
                &format!("-{:.1}%  •  {:.0} mAh", mon.total_drain_pct, mon.total_drain_mah),
                &est_hours_left,
                palette.on_surface,
            );
        });

        ui.add_space(10.0);
        let standby_est = if off_rate > 0.05 {
            format!("~{:.0} hours", mon.current_level_pct as f32 / off_rate)
        } else {
            "Calculating...".to_string()
        };
        let active_est = if active_rate > 0.2 {
            let total_m = ((mon.current_level_pct as f32 / active_rate) * 60.0) as i64;
            format!("~{}h {}m", total_m / 60, total_m % 60)
        } else {
            "Calculating...".to_string()
        };
        ui.spacing_mut().item_spacing.y = 6.0;
        telemetry_row_pill(ui, palette, layout, "Est. Active Time Left", &active_est, Some(palette.primary));
        telemetry_row_pill(ui, palette, layout, "Est. Standby Time Left", &standby_est, Some(OPTIMAL_GREEN));
    });

    ui.add_space(layout.card_gap);

    // 3. LIVE BATTERY % DRAIN GRAPH
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            ui.label(bold_text(
                "DISCHARGE HISTORY",
                layout.header_title_size,
                palette.on_surface,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("Active (Blue)  •  Off (Green)")
                        .size(layout.small_size - 0.5)
                        .color(palette.on_surface_variant),
                );
            });
        });
        ui.add_space(10.0);

        draw_drain_chart(ui, palette, mon);
    });

    ui.add_space(layout.card_gap);

    // 4. PER-APP BATTERY USAGE BREAKDOWN
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            card_header(
                ui,
                palette,
                layout,
                VectorIcon::Battery,
                "PER-APP BATTERY USAGE",
                Some("Offline estimate from UsageStats + live discharge"),
                Some((ui.available_width() - 8.0).max(160.0)),
            );
        });
        ui.add_space(10.0);

        if !mon.usage_access_granted {
            inner_bubble(
                ui,
                palette,
                Some(with_alpha(ADVISORY_AMBER, 0.55)),
                layout.inner_radius,
                Margin::symmetric(14, 12),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Enable Android Usage Access so Oxide can show which apps are using your battery (processed 100% offline on device).")
                                .size(layout.small_size + 0.5)
                                .color(palette.on_surface_variant),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    if action_button(ui, palette, "Grant Usage Access", true, 42.0).clicked() {
                        action = Some(MonitorAction::GrantUsageAccess);
                    }
                },
            );
        } else if mon.app_usage.is_empty() {
            inner_bubble(
                ui,
                palette,
                Some(palette.border_subtle),
                layout.inner_radius,
                Margin::symmetric(14, 12),
                |ui| {
                    ui.label(
                        RichText::new("No foreground app usage recorded yet for this session. Keep monitoring running and check back shortly.")
                            .size(layout.small_size + 0.5)
                            .color(palette.on_surface_variant),
                    );
                },
            );
        } else {
            let max_share = mon
                .app_usage
                .iter()
                .map(|a| a.share_pct)
                .fold(1.0_f32, f32::max);
            ui.spacing_mut().item_spacing.y = 8.0;
            for app in mon.app_usage.iter().take(12) {
                let frac = (app.share_pct / max_share).clamp(0.03, 1.0);
                let _ = design_capacity_mah;
                inner_bubble(
                    ui,
                    palette,
                    Some(palette.border_subtle),
                    layout.inner_radius,
                    Margin::symmetric(12, 10),
                    |ui| {
                        let total_w = ui.available_width();
                        let icon_sz = 36.0;
                        let icon_gap = 10.0;
                        let metrics_w = 68.0;
                        let right_gap = 10.0;
                        let (row_rect, _) =
                            ui.allocate_exact_size(vec2(total_w, icon_sz), egui::Sense::hover());

                        // 1. Fixed left real app icon slot
                        let icon_rect = Rect::from_min_size(row_rect.min, vec2(icon_sz, icon_sz));
                        let icon_tex = app_icons.get(&app.package_name).and_then(|o| o.as_ref());
                        if let Some(tex) = icon_tex {
                            let img = egui::Image::from_texture(tex)
                                .fit_to_exact_size(vec2(icon_sz, icon_sz))
                                .corner_radius(CornerRadius::same(10));
                            img.paint_at(ui, icon_rect);
                        } else {
                            ui.painter().rect_filled(
                                icon_rect,
                                CornerRadius::same(10),
                                with_alpha(palette.primary, 0.16),
                            );
                            ui.painter().rect_stroke(
                                icon_rect,
                                CornerRadius::same(10),
                                Stroke::new(1.0_f32, with_alpha(palette.primary, 0.35)),
                                StrokeKind::Inside,
                            );
                            let initial = app
                                .app_name
                                .chars()
                                .next()
                                .map(|c| c.to_ascii_uppercase().to_string())
                                .unwrap_or_else(|| "?".to_string());
                            ui.painter().text(
                                icon_rect.center(),
                                Align2::CENTER_CENTER,
                                initial,
                                medium_font((icon_sz * 0.42).clamp(12.0, 18.0)),
                                palette.primary,
                            );
                        }

                        // 2. Absolute-rect middle text slot (strictly clipped so it can never push right column)
                        let mid_left = icon_rect.right() + icon_gap;
                        let mid_right = (row_rect.right() - metrics_w - right_gap).max(mid_left + 40.0);
                        let mid_rect = Rect::from_min_max(
                            Pos2::new(mid_left, row_rect.top()),
                            Pos2::new(mid_right, row_rect.bottom()),
                        );
                        let mut mid_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(mid_rect)
                                .layout(Layout::top_down(Align::LEFT)),
                        );
                        mid_ui.set_clip_rect(mid_rect);
                        mid_ui.spacing_mut().item_spacing.y = 2.0;
                        mid_ui.add(
                            egui::Label::new(medium_text(
                                &app.app_name,
                                layout.body_size,
                                palette.on_surface,
                            ))
                            .truncate(),
                        );
                        mid_ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{} • {}",
                                    format_duration_ms(app.foreground_ms),
                                    app.package_name
                                ))
                                .size(layout.small_size - 0.6)
                                .color(palette.on_surface_variant),
                            )
                            .truncate(),
                        );

                        // 3. Pixel-exact flush-right metrics anchored straight to row_rect.right()
                        let painter = ui.painter();
                        let pct_y = row_rect.center().y - 8.5;
                        let mah_y = row_rect.center().y + 8.5;
                        painter.text(
                            Pos2::new(row_rect.right(), pct_y),
                            Align2::RIGHT_CENTER,
                            format!("{:.1}%", app.estimated_pct),
                            medium_font(layout.body_size),
                            palette.on_surface,
                        );
                        painter.text(
                            Pos2::new(row_rect.right(), mah_y),
                            Align2::RIGHT_CENTER,
                            format!("{:.0} mAh", app.estimated_mah),
                            FontId::proportional(layout.small_size - 0.4),
                            palette.on_surface_variant,
                        );

                        ui.add_space(8.0);
                        let (bar_rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(bar_rect, CornerRadius::same(3), palette.pill_surface);
                        let mut fill_rect = bar_rect;
                        fill_rect.set_width(bar_rect.width() * frac);
                        ui.painter()
                            .rect_filled(fill_rect, CornerRadius::same(3), palette.primary);
                    },
                );
            }
        }
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn rate_tile(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    width: f32,
    height: f32,
    id_salt: &str,
    title: &str,
    rate_text: &str,
    drain_text: &str,
    time_text: &str,
    accent: egui::Color32,
) {
    fixed_sub_card(
        ui,
        palette,
        width,
        height,
        layout.inner_radius,
        false,
        id_salt,
        |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .size(layout.small_size)
                        .color(palette.on_surface_variant),
                )
                .wrap(),
            );
            ui.label(medium_text(
                rate_text,
                if layout.is_compact { 18.0 } else { 20.5 },
                accent,
            ));
            ui.label(
                RichText::new(drain_text)
                    .size(layout.small_size - 0.3)
                    .color(palette.on_surface),
            );
            ui.label(
                RichText::new(time_text)
                    .size(layout.small_size - 0.6)
                    .color(palette.on_surface_variant),
            );
        },
    );
}

fn draw_drain_chart(ui: &mut Ui, palette: &OxidePalette, mon: &BatteryMonitorSnapshot) {
    let chart_h = 136.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), chart_h), egui::Sense::hover());
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(16), palette.inner_card_surface);
    p.rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(1.0_f32, palette.border_subtle),
        StrokeKind::Inside,
    );

    if mon.samples.len() < 2 {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if mon.is_running {
                "Collecting discharge samples..."
            } else {
                "Tap 'Start Monitor' to record live discharge graph"
            },
            FontId::proportional(12.0),
            palette.on_surface_variant,
        );
        return;
    }

    let plot = rect.shrink2(vec2(38.0, 16.0));
    let min_pct = mon
        .samples
        .iter()
        .map(|s| s.level_pct)
        .fold(100.0_f32, f32::min)
        .floor()
        .clamp(0.0, 95.0);
    let max_pct = mon
        .samples
        .iter()
        .map(|s| s.level_pct)
        .fold(0.0_f32, f32::max)
        .ceil()
        .max(min_pct + 5.0)
        .clamp(5.0, 100.0);

    // Subtle horizontal grid lines
    for i in 0..=2 {
        let frac = i as f32 / 2.0;
        let y = plot.top() + plot.height() * frac;
        let val = max_pct - (max_pct - min_pct) * frac;
        p.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(0.8_f32, with_alpha(palette.border_strong, 0.55)),
        );
        p.text(
            Pos2::new(rect.left() + 8.0, y),
            Align2::LEFT_CENTER,
            format!("{val:.0}%"),
            FontId::proportional(10.0),
            palette.on_surface_variant,
        );
    }

    let n = (mon.samples.len() - 1) as f32;
    let to_pos = |idx: usize, pct: f32| -> Pos2 {
        let x = plot.left() + (idx as f32 / n) * plot.width();
        let y_frac = ((pct - min_pct) / (max_pct - min_pct)).clamp(0.0, 1.0);
        let y = plot.bottom() - y_frac * plot.height();
        Pos2::new(x, y)
    };

    for i in 0..mon.samples.len() - 1 {
        let a = &mon.samples[i];
        let b = &mon.samples[i + 1];
        let pa = to_pos(i, a.level_pct);
        let pb = to_pos(i + 1, b.level_pct);
        let col = if a.is_charging || b.is_charging {
            ADVISORY_AMBER
        } else if b.is_screen_on {
            palette.primary
        } else {
            OPTIMAL_GREEN
        };
        if pa.y < plot.bottom() - 0.5 || pb.y < plot.bottom() - 0.5 {
            p.add(Shape::convex_polygon(
                vec![
                    pa,
                    pb,
                    Pos2::new(pb.x, plot.bottom()),
                    Pos2::new(pa.x, plot.bottom()),
                ],
                with_alpha(col, 0.14),
                Stroke::NONE,
            ));
        }
        p.line_segment([pa, pb], Stroke::new(2.2_f32, col));
    }

    // Highlight latest point
    if let Some(last) = mon.samples.last() {
        let lp = to_pos(mon.samples.len() - 1, last.level_pct);
        let col = if last.is_screen_on { palette.primary } else { OPTIMAL_GREEN };
        p.circle_filled(lp, 4.0, col);
        p.circle_stroke(lp, 4.0, Stroke::new(1.5_f32, palette.card_surface));
    }
    let _ = Rect::NOTHING;
}
