//! Dedicated Shizuku-gated APK / Split-APK Installer screen.

use egui::{vec2, Align, Layout, Margin, RichText, Ui};

use crate::models::{
    ApkInstallStatus, ShizukuConnectionState, ShizukuStatus, TransparentCommandLog,
};
use crate::theme::{
    bold_text, medium_font, medium_text, with_alpha, OxidePalette, ResponsiveLayout,
    ADVISORY_AMBER, CRITICAL_RED, OPTIMAL_GREEN,
};
use crate::ui::components::{
    action_button, animated_reveal, card_header, inner_bubble, pill_badge, section_card,
    toggle_switch_row, uniform_option_bubble, VectorIcon,
};

pub enum InstallerAction {
    OpenShizukuDialog,
    ToggleApkReinstall,
    ToggleApkDowngrade,
    ToggleApkTest,
    PickAndInstallApk,
    ToggleConsole,
}

pub struct InstallerUiState<'a> {
    pub reinstall: bool,
    pub allow_downgrade: bool,
    pub allow_test: bool,
    pub status: &'a ApkInstallStatus,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    shizuku: &ShizukuConnectionState,
    command_logs: &[TransparentCommandLog],
    console_expanded: bool,
    installer: InstallerUiState<'_>,
    anim_duration_secs: f32,
) -> Option<InstallerAction> {
    let mut action: Option<InstallerAction> = None;

    // Strictly gate the entire APK Installer section on Shizuku API.
    if shizuku.status != ShizukuStatus::Granted {
        ui.add_space(160.0);
        ui.vertical_centered(|ui| {
            ui.label(bold_text(
                "Shizuku API missing",
                layout.header_title_size + 3.0,
                palette.on_surface_variant,
            ));
            ui.add_space(16.0);
            if uniform_option_bubble(
                ui,
                palette,
                layout,
                "Open Shizuku Bridge",
                true,
                None,
                190.0,
            )
            .clicked()
            {
                action = Some(InstallerAction::OpenShizukuDialog);
            }
        });
        return action;
    }

    let status = installer.status;
    let is_busy = status.is_installing;

    // 1. APK / SPLIT-APK INSTALLER CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            let badge_lbl = "Shizuku Active";
            let dot_color = OPTIMAL_GREEN;
            let badge_w = ui
                .painter()
                .layout_no_wrap(
                    badge_lbl.to_string(),
                    medium_font(layout.badge_text_size),
                    dot_color,
                )
                .size()
                .x
                + 24.0;
            let header_max = (ui.available_width() - badge_w - 8.0).max(120.0);

            card_header(
                ui,
                palette,
                layout,
                VectorIcon::Terminal,
                "APK / SPLIT-APK INSTALLER",
                Some("Streams offline via Shizuku pm install-create / write / commit"),
                Some(header_max),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_badge(
                    ui,
                    badge_lbl,
                    with_alpha(dot_color, 0.14),
                    dot_color,
                    with_alpha(dot_color, 0.55),
                    12,
                    layout.badge_text_size,
                )
                .clicked()
                {
                    action = Some(InstallerAction::OpenShizukuDialog);
                }
            });
        });

        ui.add_space(12.0);

        inner_bubble(
            ui,
            palette,
            Some(palette.border_subtle),
            layout.inner_radius,
            Margin::symmetric(14, 11),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{} • Select a single .apk or multi-select split .apk files from your file manager.",
                            shizuku.detail_message
                        ))
                        .size(layout.small_size + 0.5)
                        .color(palette.on_surface_variant),
                    )
                    .wrap(),
                );
            },
        );

        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 8.0;

        let mut reinstall = installer.reinstall;
        if toggle_switch_row(
            ui,
            palette,
            layout,
            "Replace Existing (-r)",
            "Update an installed app while keeping its app data",
            &mut reinstall,
        ) && !is_busy
        {
            action = Some(InstallerAction::ToggleApkReinstall);
        }

        let mut allow_downgrade = installer.allow_downgrade;
        if toggle_switch_row(
            ui,
            palette,
            layout,
            "Allow Downgrade (-d)",
            "Permit installing an older version code over a newer one",
            &mut allow_downgrade,
        ) && !is_busy
        {
            action = Some(InstallerAction::ToggleApkDowngrade);
        }

        let mut allow_test = installer.allow_test;
        if toggle_switch_row(
            ui,
            palette,
            layout,
            "Allow Test Apps (-t)",
            "Permit APKs flagged android:testOnly in manifest",
            &mut allow_test,
        ) && !is_busy
        {
            action = Some(InstallerAction::ToggleApkTest);
        }

        ui.add_space(12.0);

        let btn_lbl = if is_busy {
            "Installing via Shizuku..."
        } else {
            "Select APK / Split APKs to Install"
        };
        if action_button(ui, palette, btn_lbl, !is_busy, 46.0).clicked() && !is_busy {
            action = Some(InstallerAction::PickAndInstallApk);
        }
    });

    // 2. LIVE PROGRESS / RESULT CARD
    let has_status = (!status.state.is_empty() && status.state != "idle")
        || !status.message.is_empty()
        || !status.output.is_empty()
        || !status.files.is_empty();
    if has_status {
        ui.add_space(layout.card_gap);
        let (state_lbl, state_color) = match status.state.as_str() {
            "installing" => ("INSTALLING", ADVISORY_AMBER),
            "picking" => ("PICKING", palette.primary),
            "success" => ("INSTALLED", OPTIMAL_GREEN),
            "error" => ("FAILED", CRITICAL_RED),
            _ => ("STATUS", palette.on_surface_variant),
        };
        let border = if status.state == "success" {
            Some(with_alpha(OPTIMAL_GREEN, 0.55))
        } else if status.state == "error" {
            Some(with_alpha(CRITICAL_RED, 0.55))
        } else if status.state == "installing" {
            Some(with_alpha(palette.primary, 0.6))
        } else {
            None
        };

        section_card(ui, palette, layout, border, |ui| {
            ui.horizontal(|ui| {
                pill_badge(
                    ui,
                    state_lbl,
                    with_alpha(state_color, 0.14),
                    state_color,
                    with_alpha(state_color, 0.55),
                    8,
                    layout.small_size - 0.2,
                );
                if status.elapsed_ms > 0 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let time_txt = if status.elapsed_ms >= 1000 {
                            format!("{:.1}s", status.elapsed_ms as f32 / 1000.0)
                        } else {
                            format!("{} ms", status.elapsed_ms)
                        };
                        ui.label(
                            RichText::new(time_txt)
                                .size(layout.small_size)
                                .color(palette.on_surface_variant),
                        );
                    });
                }
            });

            if status.is_installing || status.state == "success" {
                ui.add_space(10.0);
                let pct = status.progress.clamp(0.0, 1.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 8.0), egui::Sense::hover());
                let cr = egui::CornerRadius::same(4);
                ui.painter()
                    .rect_filled(bar_rect, cr, palette.inner_card_surface);
                if pct > 0.0 {
                    let fill_rect = egui::Rect::from_min_size(
                        bar_rect.min,
                        vec2(bar_rect.width() * pct, bar_rect.height()),
                    );
                    let fill_color = if status.state == "success" {
                        OPTIMAL_GREEN
                    } else {
                        palette.primary
                    };
                    ui.painter().rect_filled(fill_rect, cr, fill_color);
                }
            }

            if !status.message.is_empty() {
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(medium_text(
                        &status.message,
                        layout.body_size,
                        palette.on_surface,
                    ))
                    .wrap(),
                );
            }

            if !status.files.is_empty() {
                ui.add_space(8.0);
                inner_bubble(
                    ui,
                    palette,
                    Some(palette.border_subtle),
                    layout.inner_radius,
                    Margin::symmetric(12, 10),
                    |ui| {
                        ui.label(medium_text(
                            format!("Selected Package File(s) ({})", status.files.len()),
                            layout.small_size,
                            palette.primary,
                        ));
                        ui.add_space(4.0);
                        let joined = status.files.join("\n");
                        ui.add(
                            egui::Label::new(
                                RichText::new(joined)
                                    .size(layout.small_size - 0.2)
                                    .monospace()
                                    .color(palette.on_surface_variant),
                            )
                            .wrap(),
                        );
                    },
                );
            }

            if !status.output.is_empty() {
                ui.add_space(8.0);
                inner_bubble(
                    ui,
                    palette,
                    Some(palette.border_strong),
                    layout.inner_radius,
                    Margin::symmetric(12, 10),
                    |ui| {
                        ui.label(medium_text(
                            "Package Manager Output",
                            layout.small_size,
                            state_color,
                        ));
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&status.output)
                                    .size(layout.small_size - 0.2)
                                    .monospace()
                                    .color(palette.on_surface),
                            )
                            .wrap(),
                        );
                    },
                );
            }
        });
    }

    ui.add_space(layout.card_gap);

    // 3. TRANSPARENT EXECUTION CONSOLE CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            let toggle_lbl = if console_expanded {
                "Hide Logs".to_string()
            } else {
                format!("Show ({})", command_logs.len())
            };
            let btn_w = ui
                .painter()
                .layout_no_wrap(
                    toggle_lbl.clone(),
                    medium_font(layout.small_size),
                    palette.on_surface_variant,
                )
                .size()
                .x
                + 24.0;
            let left_max = (ui.available_width() - btn_w - 8.0).max(120.0);

            card_header(
                ui,
                palette,
                layout,
                VectorIcon::Terminal,
                "TRANSPARENT EXECUTION CONSOLE",
                None,
                Some(left_max),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_badge(
                    ui,
                    &toggle_lbl,
                    palette.inner_card_surface,
                    palette.on_surface_variant,
                    palette.border_subtle,
                    16,
                    layout.small_size,
                )
                .clicked()
                {
                    action = Some(InstallerAction::ToggleConsole);
                }
            });
        });

        animated_reveal(
            ui,
            "apk_console_logs_panel",
            console_expanded,
            anim_duration_secs,
            |ui| {
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                for log in command_logs.iter().take(4) {
                    inner_bubble(
                        ui,
                        palette,
                        Some(palette.border_subtle),
                        layout.inner_radius,
                        Margin::symmetric(12, 10),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.label(medium_text(
                                    format!("{} • {}", log.timestamp, log.execution_bridge),
                                    layout.small_size,
                                    palette.primary,
                                ));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} ms", log.duration_ms))
                                            .size(layout.small_size)
                                            .color(palette.on_surface_variant),
                                    );
                                });
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("$ {}", log.command))
                                        .size(layout.small_size)
                                        .monospace()
                                        .color(palette.on_surface),
                                )
                                .wrap(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&log.output)
                                        .size(layout.small_size)
                                        .color(palette.on_surface_variant),
                                )
                                .wrap(),
                            );
                        },
                    );
                }
            },
        );
    });

    action
}
