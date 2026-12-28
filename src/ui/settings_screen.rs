//! Responsive Settings screen.

#[cfg(not(target_os = "android"))]
use egui::TextEdit;
use egui::{Align, Layout, Margin, RichText, Ui};

use crate::models::{AppSettingsState, ShizukuConnectionState, ShizukuStatus};
use crate::theme::{OxidePalette, ResponsiveLayout};
#[cfg(target_os = "android")]
use crate::ui::components::paint_galley_left_vcenter;
use crate::ui::components::{
    action_button, card_header, inner_bubble, section_card, toggle_switch_row,
    uniform_option_bubble, VectorIcon,
};

pub struct SettingsChanges {
    pub theme_changed: bool,
    pub settings_dirty: bool,
    pub request_shizuku_auth: bool,
    pub open_capacity_input: bool,
}

pub fn show(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    settings: &mut AppSettingsState,
    capacity_input: &mut String,
    shizuku: &ShizukuConnectionState,
) -> SettingsChanges {
    let mut changes = SettingsChanges {
        theme_changed: false,
        settings_dirty: false,
        request_shizuku_auth: false,
        open_capacity_input: false,
    };

    // 1. APP THEME
    section_card(ui, palette, layout, None, |ui| {
        card_header(
            ui,
            palette,
            layout,
            VectorIcon::Palette,
            "APP THEME",
            None,
            None,
        );
        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.y = 10.0;

        if toggle_switch_row(
            ui,
            palette,
            layout,
            "Dark Mode",
            "",
            &mut settings.is_dark_mode,
        ) {
            settings.follow_system_theme = false;
            changes.theme_changed = true;
            changes.settings_dirty = true;
        }
    });

    ui.add_space(layout.card_gap);

    // 2. OEM DESIGN CAPACITY CALIBRATION
    section_card(ui, palette, layout, None, |ui| {
        card_header(
            ui,
            palette,
            layout,
            VectorIcon::Battery,
            "OEM DESIGN CAPACITY CALIBRATION",
            None,
            None,
        );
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
                        RichText::new("Calibrate factory design capacity (mAh) to compute exact battery wear percentage and usable charge capacity.")
                            .size(layout.small_size + 0.5)
                            .color(palette.on_surface_variant),
                    )
                    .wrap(),
                );
            },
        );

        ui.add_space(10.0);

        inner_bubble(
            ui,
            palette,
            Some(palette.border_strong),
            layout.inner_radius,
            Margin::symmetric(14, 11),
            |ui| {
                ui.horizontal(|ui| {
                    #[cfg(target_os = "android")]
                    {
                        let avail = (ui.available_width() - 48.0).max(80.0);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(avail, 22.0), egui::Sense::click());
                        let cap_font = crate::theme::medium_font(layout.body_size + 0.5);
                        let galley = ui.painter().layout_no_wrap(
                            capacity_input.clone(),
                            cap_font.clone(),
                            palette.on_surface,
                        );
                        paint_galley_left_vcenter(
                            ui.painter(),
                            rect.left(),
                            rect.center().y,
                            &cap_font,
                            galley,
                            palette.on_surface,
                        );
                        if resp.clicked() {
                            changes.open_capacity_input = true;
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        let resp = ui.add(
                            TextEdit::singleline(capacity_input)
                                .frame(false)
                                .desired_width((ui.available_width() - 48.0).max(80.0)),
                        );
                        if resp.changed() {
                            capacity_input.retain(|c| c.is_ascii_digit());
                            if capacity_input.len() > 5 {
                                capacity_input.truncate(5);
                            }
                            if let Ok(mah) = capacity_input.parse::<i32>() {
                                if (1500..=15_000).contains(&mah) {
                                    settings.custom_design_capacity_mah = mah;
                                    changes.settings_dirty = true;
                                }
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("mAh")
                                .size(layout.body_size)
                                .color(palette.on_surface_variant),
                        );
                    });
                });
            },
        );

        ui.add_space(10.0);

        let gap = layout.sub_gap;
        let preset_w = ((ui.available_width() - gap * 2.0) / 3.0).max(72.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for preset in [4500, 5000, 5500] {
                if uniform_option_bubble(
                    ui,
                    palette,
                    layout,
                    &format!("{preset} mAh"),
                    settings.custom_design_capacity_mah == preset,
                    None,
                    preset_w,
                )
                .clicked()
                {
                    settings.custom_design_capacity_mah = preset;
                    *capacity_input = preset.to_string();
                    changes.settings_dirty = true;
                }
            }
        });
    });

    ui.add_space(layout.card_gap);

    // 3. SHIZUKU API & UAD SAFETY PROTOCOL
    section_card(ui, palette, layout, None, |ui| {
        card_header(
            ui,
            palette,
            layout,
            VectorIcon::Shield,
            "SHIZUKU API & UAD SAFETY PROTOCOL",
            None,
            None,
        );
        ui.add_space(12.0);

        if toggle_switch_row(
            ui,
            palette,
            layout,
            "Transparent Safety Confirmation",
            "Preview exact shell command & UAD description before uninstalling",
            &mut settings.confirm_before_uninstall,
        ) {
            changes.settings_dirty = true;
        }

        ui.add_space(12.0);

        let btn_label = if shizuku.status == ShizukuStatus::Granted {
            format!("Shizuku Connected (UID {}) • Re-verify", shizuku.uid)
        } else {
            "Verify / Request Shizuku API Permission".to_string()
        };
        if action_button(ui, palette, &btn_label, true, 40.0).clicked() {
            changes.request_shizuku_auth = true;
        }
    });

    changes
}
