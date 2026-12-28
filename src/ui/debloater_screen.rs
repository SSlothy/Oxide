//! Responsive Universal Android Debloater (UAD) screen with Debloat Presets.

use std::collections::{HashMap, HashSet};

#[cfg(not(target_os = "android"))]
use egui::TextEdit;
use egui::{vec2, Align, Layout, Margin, RichText, TextureHandle, Ui};

use crate::catalog::{count_category, filter_packages, restore_command, uninstall_command};
use crate::models::{
    DebloatPreset, ShizukuConnectionState, ShizukuStatus, TransparentCommandLog, UadAppItem,
    UadFilterCategory, UadRemovalTier,
};
use crate::theme::{
    bold_text, medium_font, medium_text, with_alpha, OxidePalette, ResponsiveLayout,
    ADVISORY_AMBER, CRITICAL_RED, OPTIMAL_GREEN,
};
#[cfg(target_os = "android")]
use crate::ui::components::paint_galley_left_vcenter;
use crate::ui::components::{
    action_button, animated_reveal, card_header, fixed_sub_card, inner_bubble, pill_badge,
    section_card, uniform_option_bubble, VectorIcon,
};

pub enum DebloaterAction {
    OpenShizukuDialog,
    OpenSearchInput,
    ClearSearch,
    SyncCatalog,
    RestoreAll,
    SelectFilter(UadFilterCategory),
    DismissBanner,
    RequestUninstall(String),
    RestorePackage(String),
    ToggleConsole,
    // Debloat Preset actions
    TogglePresetsCard,
    StartNewPreset,
    SaveUninstalledAsPreset,
    TogglePresetPackage(String),
    CommitPresetDraft,
    CancelPresetDraft,
    RenamePresetDraft,
    ApplyPreset(u64),
    RestorePreset(u64),
    EditPreset(u64),
    RenamePreset(u64),
    DeletePreset(u64),
    ExportPresets,
    ImportPresets,
    // Multi-select batch debloat actions
    ToggleBatchSelectMode,
    ToggleBatchPackage(String),
    ClearBatchSelection,
    RequestBatchUninstall,
}

pub struct PresetUiState<'a> {
    pub presets: &'a [DebloatPreset],
    pub expanded: bool,
    pub is_editing: bool,
    pub draft_name: &'a str,
    pub draft_selected: &'a HashSet<String>,
}

pub struct BatchSelectUiState<'a> {
    pub active: bool,
    pub selected: &'a HashSet<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    all_packages: &[UadAppItem],
    selected_filter: UadFilterCategory,
    search_query: &mut String,
    shizuku: &ShizukuConnectionState,
    command_logs: &[TransparentCommandLog],
    console_expanded: bool,
    status_banner: Option<&str>,
    preset_ui: PresetUiState<'_>,
    batch_ui: BatchSelectUiState<'_>,
    anim_duration_secs: f32,
    app_icons: &HashMap<String, Option<TextureHandle>>,
    requested_icons: &mut Vec<String>,
) -> Option<DebloaterAction> {
    let mut action: Option<DebloaterAction> = None;

    // Hide the entire debloating UI when Shizuku API is missing so no fake
    // uninstalled counts or offline state leak into the list.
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
                action = Some(DebloaterAction::OpenShizukuDialog);
            }
        });
        return action;
    }

    let uninstalled_count = all_packages.iter().filter(|p| !p.is_installed).count();
    let installed_count = all_packages.len() - uninstalled_count;
    let daily_saved_mah: i32 = all_packages
        .iter()
        .filter(|p| !p.is_installed)
        .map(|p| p.estimated_drain_mah_per_day)
        .sum();

    // 1. UAD OVERVIEW & SHIZUKU BRIDGE CARD
    section_card(ui, palette, layout, None, |ui| {
        ui.horizontal(|ui| {
            let (badge_lbl, dot_color) = if shizuku.status == ShizukuStatus::Granted {
                ("Shizuku Active", OPTIMAL_GREEN)
            } else {
                ("Shizuku API", ADVISORY_AMBER)
            };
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
                VectorIcon::Shield,
                "UNIVERSAL ANDROID DEBLOATER",
                Some("Source: UAD Next-Gen • User 0 Safe Recovery"),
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
                    action = Some(DebloaterAction::OpenShizukuDialog);
                }
            });
        });

        ui.add_space(12.0);

        let gap = layout.sub_gap;
        let sub_w = ((ui.available_width() - gap * 2.0) / 3.0).max(76.0);
        let sub_h = layout.uad_metric_height;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if metric_sub_card(
                ui,
                palette,
                layout,
                sub_w,
                sub_h,
                "m_uninstalled",
                "Uninstalled",
                &format!("{uninstalled_count} Apps"),
                "Ready to Restore",
                true,
            ) {
                action = Some(DebloaterAction::SelectFilter(UadFilterCategory::Uninstalled));
            }
            if metric_sub_card(
                ui,
                palette,
                layout,
                sub_w,
                sub_h,
                "m_installed",
                "Active System",
                &format!("{installed_count} Apps"),
                "UAD Verified",
                true,
            ) {
                action = Some(DebloaterAction::SelectFilter(UadFilterCategory::Installed));
            }
            metric_sub_card(
                ui,
                palette,
                layout,
                sub_w,
                sub_h,
                "m_saved",
                "Est. Saved",
                &format!("+{daily_saved_mah} mAh"),
                "Per Charge Cycle",
                false,
            );
        });

        ui.add_space(12.0);

        let btn_w = (ui.available_width() - 8.0) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if uniform_option_bubble(ui, palette, layout, "Sync UAD List", false, None, btn_w)
                .clicked()
            {
                action = Some(DebloaterAction::SyncCatalog);
            }
            let restore_label = format!("Restore All ({uninstalled_count})");
            if uniform_option_bubble(
                ui,
                palette,
                layout,
                &restore_label,
                uninstalled_count > 0,
                None,
                btn_w,
            )
            .clicked()
            {
                action = Some(DebloaterAction::RestoreAll);
            }
        });
    });

    ui.add_space(layout.card_gap);

    // 2. DEBLOAT PRESETS CARD (Batch uninstall / restore saved sets of packages)
    let presets_border = if preset_ui.is_editing {
        Some(with_alpha(palette.primary, 0.7))
    } else {
        None
    };
    section_card(ui, palette, layout, presets_border, |ui| {
        ui.horizontal(|ui| {
            let toggle_lbl = if preset_ui.expanded {
                "Hide".to_string()
            } else {
                format!("Show ({})", preset_ui.presets.len())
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
                VectorIcon::Battery,
                "DEBLOAT PRESETS",
                Some("Save & batch-uninstall groups of apps in 1 tap"),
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
                    action = Some(DebloaterAction::TogglePresetsCard);
                }
            });
        });

        animated_reveal(
            ui,
            "debloat_presets_panel",
            preset_ui.expanded || preset_ui.is_editing,
            anim_duration_secs,
            |ui| {
                ui.add_space(12.0);

                if preset_ui.is_editing {
                    // Active preset selection mode banner
                    inner_bubble(
                        ui,
                        palette,
                        Some(with_alpha(palette.primary, 0.6)),
                        layout.inner_radius,
                        Margin::symmetric(14, 12),
                        |ui| {
                            ui.horizontal(|ui| {
                                let info_w = (ui.available_width() - 82.0).max(100.0);
                                ui.allocate_ui(vec2(info_w, 0.0), |ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        ui.add(
                                            egui::Label::new(medium_text(
                                                format!("Editing: {}", preset_ui.draft_name),
                                                layout.body_size,
                                                palette.on_surface,
                                            ))
                                            .wrap(),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} app(s) selected — tap Select on any package below",
                                                preset_ui.draft_selected.len()
                                            ))
                                            .size(layout.small_size)
                                            .color(palette.primary),
                                        );
                                    });
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_badge(
                                        ui,
                                        "Rename",
                                        palette.pill_surface,
                                        palette.on_surface,
                                        palette.border_strong,
                                        10,
                                        layout.small_size,
                                    )
                                    .clicked()
                                    {
                                        action = Some(DebloaterAction::RenamePresetDraft);
                                    }
                                });
                            });
                            ui.add_space(10.0);
                            let bw = (ui.available_width() - 8.0) * 0.5;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if uniform_option_bubble(
                                    ui,
                                    palette,
                                    layout,
                                    "Cancel",
                                    false,
                                    None,
                                    bw,
                                )
                                .clicked()
                                {
                                    action = Some(DebloaterAction::CancelPresetDraft);
                                }
                                let save_lbl = format!("Save ({})", preset_ui.draft_selected.len());
                                if uniform_option_bubble(
                                    ui,
                                    palette,
                                    layout,
                                    &save_lbl,
                                    !preset_ui.draft_selected.is_empty(),
                                    None,
                                    bw,
                                )
                                .clicked()
                                {
                                    action = Some(DebloaterAction::CommitPresetDraft);
                                }
                            });
                        },
                    );
                } else {
                    // Quick create preset buttons
                    let bw = (ui.available_width() - 8.0) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if uniform_option_bubble(
                            ui,
                            palette,
                            layout,
                            "+ New Preset",
                            true,
                            None,
                            bw,
                        )
                        .clicked()
                        {
                            action = Some(DebloaterAction::StartNewPreset);
                        }
                        let snap_lbl = format!("Save Current ({uninstalled_count})");
                        if uniform_option_bubble(
                            ui,
                            palette,
                            layout,
                            &snap_lbl,
                            false,
                            None,
                            bw,
                        )
                        .clicked()
                            && uninstalled_count > 0
                        {
                            action = Some(DebloaterAction::SaveUninstalledAsPreset);
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if uniform_option_bubble(
                            ui,
                            palette,
                            layout,
                            "Export Presets",
                            false,
                            Some(preset_ui.presets.len()),
                            bw,
                        )
                        .clicked()
                        {
                            action = Some(DebloaterAction::ExportPresets);
                        }
                        if uniform_option_bubble(
                            ui,
                            palette,
                            layout,
                            "Import Presets",
                            false,
                            None,
                            bw,
                        )
                        .clicked()
                        {
                            action = Some(DebloaterAction::ImportPresets);
                        }
                    });
                }

                if !preset_ui.presets.is_empty() {
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for preset in preset_ui.presets {
                        let pkg_set: HashSet<&str> =
                            preset.packages.iter().map(|s| s.as_str()).collect();
                        let active_in_preset = all_packages
                            .iter()
                            .filter(|p| p.is_installed && pkg_set.contains(p.package_name.as_str()))
                            .count();
                        let uninstalled_in_preset = all_packages
                            .iter()
                            .filter(|p| !p.is_installed && pkg_set.contains(p.package_name.as_str()))
                            .count();

                        inner_bubble(
                            ui,
                            palette,
                            Some(palette.border_subtle),
                            layout.inner_radius,
                            Margin::symmetric(12, 11),
                            |ui| {
                                ui.horizontal(|ui| {
                                    let left_w = (ui.available_width() - 90.0).max(100.0);
                                    ui.allocate_ui(vec2(left_w, 0.0), |ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.add(
                                                egui::Label::new(medium_text(
                                                    &preset.name,
                                                    layout.body_size + 0.5,
                                                    palette.on_surface,
                                                ))
                                                .wrap(),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} apps • {} active • {} uninstalled",
                                                    preset.packages.len(),
                                                    active_in_preset,
                                                    uninstalled_in_preset
                                                ))
                                                .size(layout.small_size)
                                                .color(palette.on_surface_variant),
                                            );
                                        });
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if pill_badge(
                                            ui,
                                            "Delete",
                                            with_alpha(CRITICAL_RED, 0.14),
                                            CRITICAL_RED,
                                            with_alpha(CRITICAL_RED, 0.45),
                                            8,
                                            layout.small_size - 0.6,
                                        )
                                        .clicked()
                                        {
                                            action = Some(DebloaterAction::DeletePreset(preset.id));
                                        }
                                    });
                                });

                                ui.add_space(8.0);
                                let gap = 6.0;
                                let cw = ((ui.available_width() - gap * 3.0) / 4.0).max(56.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    let apply_lbl = format!("Remove ({active_in_preset})");
                                    if uniform_option_bubble(
                                        ui,
                                        palette,
                                        layout,
                                        &apply_lbl,
                                        active_in_preset > 0,
                                        None,
                                        cw,
                                    )
                                    .clicked()
                                        && active_in_preset > 0
                                    {
                                        action = Some(DebloaterAction::ApplyPreset(preset.id));
                                    }
                                    let res_lbl = format!("Restore ({uninstalled_in_preset})");
                                    if uniform_option_bubble(
                                        ui,
                                        palette,
                                        layout,
                                        &res_lbl,
                                        false,
                                        None,
                                        cw,
                                    )
                                    .clicked()
                                        && uninstalled_in_preset > 0
                                    {
                                        action = Some(DebloaterAction::RestorePreset(preset.id));
                                    }
                                    if uniform_option_bubble(
                                        ui,
                                        palette,
                                        layout,
                                        "Edit",
                                        false,
                                        None,
                                        cw,
                                    )
                                    .clicked()
                                    {
                                        action = Some(DebloaterAction::EditPreset(preset.id));
                                    }
                                    if uniform_option_bubble(
                                        ui,
                                        palette,
                                        layout,
                                        "Rename",
                                        false,
                                        None,
                                        cw,
                                    )
                                    .clicked()
                                    {
                                        action = Some(DebloaterAction::RenamePreset(preset.id));
                                    }
                                });
                            },
                        );
                    }
                } else if !preset_ui.is_editing {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("No saved presets yet. Tap '+ New Preset' to pick apps, or 'Save Current' to save your currently uninstalled apps.")
                            .size(layout.small_size)
                            .color(palette.on_surface_variant),
                    );
                }
            },
        );
    });

    ui.add_space(layout.card_gap);

    // 3. SEARCH, SAFETY MESSAGE, & 2x3 FILTER GRID
    section_card(ui, palette, layout, None, |ui| {
        inner_bubble(
            ui,
            palette,
            Some(palette.border_subtle),
            layout.inner_radius,
            Margin::symmetric(14, 11),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&shizuku.detail_message)
                            .size(layout.small_size + 0.5)
                            .color(palette.on_surface_variant),
                    )
                    .wrap(),
                );
            },
        );

        animated_reveal(
            ui,
            "status_banner_bubble",
            status_banner.is_some(),
            anim_duration_secs,
            |ui| {
                if let Some(msg) = status_banner {
                    ui.add_space(10.0);
                    inner_bubble(
                        ui,
                        palette,
                        Some(with_alpha(OPTIMAL_GREEN, 0.6)),
                        layout.inner_radius,
                        Margin::symmetric(14, 10),
                        |ui| {
                            ui.horizontal(|ui| {
                                let w = (ui.available_width() - 32.0).max(100.0);
                                ui.allocate_ui(vec2(w, 0.0), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(msg)
                                                .size(layout.small_size + 0.5)
                                                .color(palette.on_surface),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("X").clicked() {
                                        action = Some(DebloaterAction::DismissBanner);
                                    }
                                });
                            });
                        },
                    );
                }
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
                #[cfg(target_os = "android")]
                {
                    let is_empty = search_query.is_empty();
                    let label_text = if is_empty {
                        "Search UAD package ID or app name...".to_string()
                    } else {
                        search_query.clone()
                    };
                    let text_color = if is_empty {
                        palette.on_surface_variant
                    } else {
                        palette.on_surface
                    };
                    ui.horizontal(|ui| {
                        let avail = (ui.available_width() - if is_empty { 0.0 } else { 28.0 }).max(80.0);
                        let (rect, resp) = ui.allocate_exact_size(vec2(avail, 22.0), egui::Sense::click());
                        let search_font = egui::FontId::proportional(layout.body_size);
                        let galley = ui.painter().layout_no_wrap(
                            label_text,
                            search_font.clone(),
                            text_color,
                        );
                        paint_galley_left_vcenter(
                            ui.painter(),
                            rect.left(),
                            rect.center().y,
                            &search_font,
                            galley,
                            text_color,
                        );
                        if resp.clicked() {
                            action = Some(DebloaterAction::OpenSearchInput);
                        }
                        if !is_empty {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("X").clicked() {
                                    action = Some(DebloaterAction::ClearSearch);
                                }
                            });
                        }
                    });
                }
                #[cfg(not(target_os = "android"))]
                {
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - if search_query.is_empty() { 0.0 } else { 28.0 }).max(80.0);
                        ui.add(
                            TextEdit::singleline(search_query)
                                .hint_text("Search UAD package ID or app name...")
                                .frame(false)
                                .desired_width(w),
                        );
                        if !search_query.is_empty() {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("X").clicked() {
                                    action = Some(DebloaterAction::ClearSearch);
                                }
                            });
                        }
                    });
                }
            },
        );

        ui.add_space(10.0);

        let col_w = (ui.available_width() - 8.0) * 0.5;
        ui.spacing_mut().item_spacing.y = 8.0;
        for row in UadFilterCategory::GRID_ROWS {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for cat in row {
                    let count = count_category(all_packages, cat);
                    if uniform_option_bubble(
                        ui,
                        palette,
                        layout,
                        cat.label(),
                        selected_filter == cat,
                        Some(count),
                        col_w,
                    )
                    .clicked()
                    {
                        action = Some(DebloaterAction::SelectFilter(cat));
                    }
                }
            });
        }

        if !preset_ui.is_editing {
            ui.add_space(10.0);
            let select_lbl = if batch_ui.active {
                "Cancel Multi-Select"
            } else {
                "Select Multiple Apps"
            };
            if action_button(ui, palette, select_lbl, batch_ui.active, 40.0).clicked() {
                action = Some(DebloaterAction::ToggleBatchSelectMode);
            }

            animated_reveal(
                ui,
                "batch_debloat_bar",
                batch_ui.active,
                anim_duration_secs,
                |ui| {
                    ui.add_space(8.0);
                    let count = batch_ui.selected.len();
                    let bw = (ui.available_width() - 8.0) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if uniform_option_bubble(ui, palette, layout, "Clear", false, None, bw)
                            .clicked()
                        {
                            action = Some(DebloaterAction::ClearBatchSelection);
                        }
                        let debloat_lbl = format!("Debloat ({count})");
                        if uniform_option_bubble(
                            ui,
                            palette,
                            layout,
                            &debloat_lbl,
                            count > 0,
                            None,
                            bw,
                        )
                        .clicked()
                            && count > 0
                        {
                            action = Some(DebloaterAction::RequestBatchUninstall);
                        }
                    });
                },
            );
        }
    });

    ui.add_space(layout.card_gap);

    // 4. TRANSPARENT EXECUTION CONSOLE CARD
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
                    action = Some(DebloaterAction::ToggleConsole);
                }
            });
        });

        animated_reveal(
            ui,
            "console_logs_panel",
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

    ui.add_space(layout.card_gap);

    // 5. FILTERED UAD PACKAGE CARDS
    let filtered = filter_packages(all_packages, selected_filter, search_query);
    if filtered.is_empty() {
        section_card(ui, palette, layout, None, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("No packages match this filter or search query.")
                        .size(layout.body_size)
                        .color(palette.on_surface_variant),
                );
                ui.add_space(8.0);
            });
        });
    } else {
        for item in filtered {
            let is_selected_for_preset =
                preset_ui.is_editing && preset_ui.draft_selected.contains(&item.package_name);
            let is_selected_for_batch = batch_ui.active
                && !preset_ui.is_editing
                && item.is_installed
                && batch_ui.selected.contains(&item.package_name);
            if let Some(pkg_action) = uad_package_card(
                ui,
                palette,
                layout,
                item,
                preset_ui.is_editing,
                is_selected_for_preset,
                batch_ui.active && !preset_ui.is_editing && item.is_installed,
                is_selected_for_batch,
                app_icons,
                requested_icons,
            ) {
                action = Some(pkg_action);
            }
            ui.add_space(layout.card_gap - 2.0);
        }
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn metric_sub_card(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    width: f32,
    height: f32,
    id_salt: &str,
    title: &str,
    value: &str,
    subtitle: &str,
    clickable: bool,
) -> bool {
    let val_size = if layout.is_compact { 13.0 } else { 14.5 };
    let resp = fixed_sub_card(
        ui,
        palette,
        width,
        height,
        layout.inner_radius,
        clickable,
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
            ui.label(medium_text(value, val_size, palette.on_surface));
            ui.add(
                egui::Label::new(
                    RichText::new(subtitle)
                        .size(layout.small_size - 0.8)
                        .color(palette.on_surface_variant),
                )
                .wrap(),
            );
        },
    );
    clickable && resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn uad_package_card(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    item: &UadAppItem,
    selection_mode: bool,
    is_selected: bool,
    batch_mode: bool,
    batch_selected: bool,
    app_icons: &HashMap<String, Option<TextureHandle>>,
    requested_icons: &mut Vec<String>,
) -> Option<DebloaterAction> {
    let mut action = None;
    let is_uninstalled = !item.is_installed;
    let border_override = if (selection_mode && is_selected) || (batch_mode && batch_selected) {
        Some(with_alpha(palette.primary, 0.85))
    } else if is_uninstalled {
        Some(with_alpha(ADVISORY_AMBER, 0.55))
    } else {
        None
    };

    section_card(ui, palette, layout, border_override, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            pill_badge(
                ui,
                &format!("UAD • {}", item.uad_source_list),
                palette.inner_card_surface,
                palette.on_surface,
                palette.border_strong,
                8,
                layout.small_size - 0.4,
            );
            let tier_color = if item.removal_tier == UadRemovalTier::Recommended {
                OPTIMAL_GREEN
            } else {
                palette.primary
            };
            pill_badge(
                ui,
                item.removal_tier.label(),
                palette.inner_card_surface,
                tier_color,
                palette.border_subtle,
                8,
                layout.small_size - 0.4,
            );
            let (state_text, state_color) = if is_uninstalled {
                ("UNINSTALLED", ADVISORY_AMBER)
            } else {
                ("ACTIVE", OPTIMAL_GREEN)
            };
            pill_badge(
                ui,
                state_text,
                with_alpha(state_color, 0.14),
                state_color,
                with_alpha(state_color, 0.55),
                8,
                layout.small_size - 0.4,
            );
        });

        ui.add_space(10.0);

        // Measure wrapped title + subtitle first so the app icon centers pixel-perfectly between top and bottom
        let total_w = ui.available_width();
        let icon_sz = if layout.is_compact { 40.0 } else { 44.0 };
        let icon_gap = 12.0;
        let text_w = (total_w - icon_sz - icon_gap).max(100.0);
        let title_font = medium_font(if layout.is_compact { 14.8 } else { 16.0 });
        let title_galley = ui.painter().layout(
            item.app_name.clone(),
            title_font,
            palette.on_surface,
            text_w,
        );
        let sub_text = format!(
            "{}  •  ~{} mAh/day",
            item.package_name, item.estimated_drain_mah_per_day
        );
        let sub_galley = ui.painter().layout(
            sub_text,
            egui::FontId::monospace(layout.small_size - 0.2),
            palette.on_surface_variant,
            text_w,
        );
        let text_gap = 4.0;
        let text_h = title_galley.size().y + text_gap + sub_galley.size().y;
        let row_h = text_h.max(icon_sz);
        let (row_rect, _) = ui.allocate_exact_size(vec2(total_w, row_h), egui::Sense::hover());

        let icon_rect = egui::Rect::from_min_size(
            egui::Pos2::new(row_rect.left(), row_rect.center().y - icon_sz * 0.5),
            vec2(icon_sz, icon_sz),
        );
        let icon_tex = app_icons.get(&item.package_name).and_then(|o| o.as_ref());
        if let Some(tex) = icon_tex {
            let img = egui::Image::from_texture(tex)
                .fit_to_exact_size(vec2(icon_sz, icon_sz))
                .corner_radius(egui::CornerRadius::same(11));
            img.paint_at(ui, icon_rect);
        } else {
            ui.painter().rect_filled(
                icon_rect,
                egui::CornerRadius::same(11),
                with_alpha(palette.primary, 0.16),
            );
            ui.painter().rect_stroke(
                icon_rect,
                egui::CornerRadius::same(11),
                egui::Stroke::new(1.0_f32, with_alpha(palette.primary, 0.35)),
                egui::StrokeKind::Inside,
            );
            let initial = item
                .app_name
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase().to_string())
                .unwrap_or_else(|| "?".to_string());
            ui.painter().text(
                icon_rect.center(),
                egui::Align2::CENTER_CENTER,
                initial,
                medium_font((icon_sz * 0.42).clamp(12.0, 18.0)),
                palette.primary,
            );
        }
        if !app_icons.contains_key(&item.package_name) && ui.is_rect_visible(icon_rect) {
            requested_icons.push(item.package_name.clone());
        }

        let text_x = icon_rect.right() + icon_gap;
        let text_top = row_rect.center().y - text_h * 0.5;
        let title_h = title_galley.size().y;
        ui.painter()
            .galley(egui::Pos2::new(text_x, text_top), title_galley, palette.on_surface);
        ui.painter().galley(
            egui::Pos2::new(text_x, text_top + title_h + text_gap),
            sub_galley,
            palette.on_surface_variant,
        );

        ui.add_space(10.0);

        inner_bubble(
            ui,
            palette,
            Some(palette.border_subtle),
            layout.inner_radius,
            Margin::symmetric(12, 11),
            |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&item.description)
                            .size(layout.body_size - 0.5)
                            .color(with_alpha(palette.on_surface, 0.90)),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                let shell_preview = if is_uninstalled {
                    restore_command(&item.package_name)
                } else {
                    uninstall_command(&item.package_name)
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Shell: {shell_preview}"))
                            .size(layout.small_size - 0.4)
                            .monospace()
                            .color(palette.on_surface_variant),
                    )
                    .wrap(),
                );
            },
        );

        ui.add_space(12.0);

        if selection_mode {
            let lbl = if is_selected {
                "Selected for Preset  (Tap to Remove)"
            } else {
                "+ Select for Preset"
            };
            if action_button(ui, palette, lbl, is_selected, 44.0).clicked() {
                action = Some(DebloaterAction::TogglePresetPackage(item.package_name.clone()));
            }
        } else if batch_mode {
            let lbl = if batch_selected {
                "Selected to Debloat  (Tap to Remove)"
            } else {
                "+ Select to Debloat"
            };
            if action_button(ui, palette, lbl, batch_selected, 44.0).clicked() {
                action = Some(DebloaterAction::ToggleBatchPackage(item.package_name.clone()));
            }
        } else if is_uninstalled {
            if action_button(ui, palette, "Restore System App (User 0)", true, 44.0).clicked() {
                action = Some(DebloaterAction::RestorePackage(item.package_name.clone()));
            }
        } else if action_button(ui, palette, "Debloat / Uninstall (User 0)", false, 44.0).clicked()
        {
            action = Some(DebloaterAction::RequestUninstall(item.package_name.clone()));
        }
    });

    action
}
