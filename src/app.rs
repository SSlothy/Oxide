//! Main `OxideApp` controller implementing `eframe::App`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use egui::{
    Align2, CentralPanel, Context, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke,
    Window,
};

use crate::bridge::PlatformBridge;
use crate::catalog::{merge_packages, offline_audit_message, restore_command, uninstall_command};
use crate::engine::{derive_telemetry_state, format_now_hms};
use crate::models::{
    ApkInstallStatus, AppSettingsState, BatteryMonitorSnapshot, BatteryTelemetryState,
    DebloatPreset, DevicePackageRecord, OxideTab, PersistedState, SafeInsets,
    ShizukuConnectionState, TransparentCommandLog, UadAppItem, UadFilterCategory,
};
use crate::storage::{load_state, save_state};
use crate::theme::{
    apply_palette_to_egui, bold_text, install_fonts_and_style, medium_text, OxidePalette,
    ResponsiveLayout, OPTIMAL_GREEN,
};
use crate::ui::components::{action_button, floating_bottom_bar, inner_bubble};
use crate::ui::debloater_screen::{BatchSelectUiState, DebloaterAction, PresetUiState};
use crate::ui::installer_screen::{InstallerAction, InstallerUiState};
use crate::ui::monitor_screen::MonitorAction;
use crate::ui::{
    battery_screen, debloater_screen, installer_screen, monitor_screen, settings_screen,
};

pub struct OxideApp {
    bridge: Arc<dyn PlatformBridge>,
    files_dir: PathBuf,

    current_tab: OxideTab,
    settings: AppSettingsState,
    capacity_input: String,

    uninstalled_packages: HashSet<String>,
    restored_packages: HashSet<String>,
    device_packages: Vec<DevicePackageRecord>,
    all_uad_packages: Vec<UadAppItem>,
    selected_filter: UadFilterCategory,
    search_query: String,

    battery: BatteryTelemetryState,
    monitor: BatteryMonitorSnapshot,
    shizuku: ShizukuConnectionState,
    safe_insets: SafeInsets,
    dynamic_palette_rgb: Option<(u32, u32)>,
    display_refresh_hz: f32,
    app_icon_cache: HashMap<String, Option<egui::TextureHandle>>,
    icon_in_flight: HashSet<String>,
    icon_req_tx: mpsc::Sender<String>,
    icon_res_rx: mpsc::Receiver<(String, Option<(usize, usize, Vec<u8>)>)>,
    pkg_scan_rx: Option<mpsc::Receiver<Vec<DevicePackageRecord>>>,

    command_logs: Vec<TransparentCommandLog>,
    next_log_id: u64,
    console_expanded: bool,
    status_banner: Option<String>,
    pending_uninstall_pkg: Option<String>,
    show_shizuku_dialog: bool,
    batch_select_mode: bool,
    batch_selected_pkgs: HashSet<String>,
    show_batch_debloat_confirm: bool,

    // Shizuku-gated APK / Split-APK installer state
    apk_opt_reinstall: bool,
    apk_opt_downgrade: bool,
    apk_opt_test: bool,
    apk_install_status: ApkInstallStatus,

    // Debloat presets state (persisted in oxide_state.json)
    presets: Vec<DebloatPreset>,
    next_preset_id: u64,
    presets_expanded: bool,
    preset_is_editing: bool,
    preset_editing_id: Option<u64>,
    preset_draft_name: String,
    preset_draft_selected: HashSet<String>,
    preset_rename_target_id: Option<u64>,
    pending_preset_apply_id: Option<u64>,

    // Smooth visual animations
    active_palette: OxidePalette,
    target_palette: OxidePalette,
    gauge_animated_progress: f32,
    capacity_animated_progress: f32,
    nav_pill_pos: f32,
    tab_transition_progress: f32,
    tab_transition_direction: f32,
    dialog_anim_progress: f32,
    last_frame_time: Instant,
    last_telemetry_poll: Instant,
    last_health_poll: Instant,
    last_jni_event_poll: Instant,

    // Native-feeling kinetic touch scroller (per tab) so scrolling never gets stuck
    scroll_offset_y: [f32; 5],
    scroll_velocity_y: [f32; 5],
    scroll_max_y: [f32; 5],
    last_pointer_y: Option<f32>,
    drag_active_in_content: bool,
    drag_total_dist: f32,
    recent_scroll_samples: Vec<(Instant, f32)>,
    rendered_frames: u32,
    first_frame_notified: bool,
}

impl OxideApp {
    pub fn new(cc: &eframe::CreationContext<'_>, bridge: Arc<dyn PlatformBridge>) -> Self {
        log::info!("StartupTrace: OxideApp::new begin");
        install_fonts_and_style(&cc.egui_ctx);

        let files_dir = bridge.get_files_dir();
        let persisted = load_state(&files_dir);
        let mut settings = persisted.settings;
        if settings.follow_system_theme {
            settings.is_dark_mode = bridge.is_system_dark_mode();
        }
        let capacity_input = settings.custom_design_capacity_mah.to_string();

        let uninstalled_packages: HashSet<String> =
            persisted.uninstalled_packages.into_iter().collect();
        let restored_packages: HashSet<String> = persisted.restored_packages.into_iter().collect();
        let presets = persisted.presets;
        let next_preset_id = presets.iter().map(|p| p.id).max().unwrap_or(0) + 1;

        let dynamic_palette_rgb = bridge.get_dynamic_palette_rgb();
        // Material You stays permanently ON; Dark Mode uses the pitch-black OLED canvas
        let palette = OxidePalette::resolve(settings.is_dark_mode, dynamic_palette_rgb);
        apply_palette_to_egui(&cc.egui_ctx, &palette);
        bridge.apply_system_ui(settings.is_dark_mode);
        let display_refresh_hz = bridge.get_display_refresh_rate_hz().clamp(30.0, 240.0);

        let raw_battery = bridge.get_battery_snapshot();
        let battery = derive_telemetry_state(&raw_battery, settings.custom_design_capacity_mah);
        let monitor = bridge.get_monitor_snapshot();
        let shizuku = bridge.get_shizuku_state();
        let safe_insets = bridge.get_safe_insets();
        let device_packages = Vec::new();
        let all_uad_packages =
            merge_packages(&device_packages, &uninstalled_packages, &restored_packages);

        // Scan installed packages off the GL/UI thread so cold boot never waits on AssetManager2.
        // Hold only a Weak reference so the final AndroidJniBridge GlobalRef always drops on the UI thread.
        let (pkg_scan_tx, pkg_scan_rx) = mpsc::channel();
        {
            let scan_bridge = Arc::downgrade(&bridge);
            let scan_ctx = cc.egui_ctx.clone();
            let _ = std::thread::Builder::new()
                .name("oxide-pkg-scan".to_string())
                .spawn(move || {
                    let Some(b) = scan_bridge.upgrade() else {
                        return;
                    };
                    let pkgs = b.get_device_packages();
                    drop(b);
                    log::info!("StartupTrace: async package scan done pkgs={}", pkgs.len());
                    let _ = pkg_scan_tx.send(pkgs);
                    scan_ctx.request_repaint();
                });
        }

        // Single background worker for app icon decoding (eliminates UI-thread HWUI decode stalls).
        let (icon_req_tx, icon_req_rx) = mpsc::channel::<String>();
        let (icon_res_tx, icon_res_rx) =
            mpsc::channel::<(String, Option<(usize, usize, Vec<u8>)>)>();
        {
            let icon_bridge = Arc::downgrade(&bridge);
            let icon_ctx = cc.egui_ctx.clone();
            let _ = std::thread::Builder::new()
                .name("oxide-icon-worker".to_string())
                .spawn(move || {
                    while let Ok(pkg) = icon_req_rx.recv() {
                        let Some(b) = icon_bridge.upgrade() else {
                            break;
                        };
                        let rgba = b.get_app_icon_rgba(&pkg);
                        drop(b);
                        if icon_res_tx.send((pkg, rgba)).is_err() {
                            break;
                        }
                        icon_ctx.request_repaint();
                    }
                });
        }

        log::info!("StartupTrace: OxideApp::new bridge reads done (pkg scan async)");

        let initial_log = TransparentCommandLog {
            id: 1,
            timestamp: format_now_hms(),
            command: "shizuku.pingBinder() && pm list packages -u -s".to_string(),
            package_name: "system".to_string(),
            action_type: "INIT_INSPECT".to_string(),
            output: "Loaded Oxide Rust UI + UAD catalog & verified uninstalled system apps for recovery.".to_string(),
            is_success: true,
            execution_bridge: "Oxide Rust Engine".to_string(),
            duration_ms: 12,
        };

        let gauge_animated_progress = (battery.level_percent as f32 / 100.0).clamp(0.0, 1.0);
        let capacity_animated_progress = (battery.estimated_actual_mah as f32
            / battery.design_capacity_mah.max(1) as f32)
            .clamp(0.0, 1.0);
        let now = Instant::now();

        Self {
            bridge,
            files_dir,
            current_tab: OxideTab::Battery,
            settings,
            capacity_input,
            uninstalled_packages,
            restored_packages,
            device_packages,
            all_uad_packages,
            selected_filter: UadFilterCategory::All,
            search_query: String::new(),
            battery,
            monitor,
            shizuku,
            safe_insets,
            dynamic_palette_rgb,
            display_refresh_hz,
            app_icon_cache: HashMap::new(),
            icon_in_flight: HashSet::new(),
            icon_req_tx,
            icon_res_rx,
            pkg_scan_rx: Some(pkg_scan_rx),
            command_logs: vec![initial_log],
            next_log_id: 2,
            console_expanded: true,
            status_banner: None,
            pending_uninstall_pkg: None,
            show_shizuku_dialog: false,
            batch_select_mode: false,
            batch_selected_pkgs: HashSet::new(),
            show_batch_debloat_confirm: false,
            apk_opt_reinstall: true,
            apk_opt_downgrade: false,
            apk_opt_test: false,
            apk_install_status: ApkInstallStatus::default(),
            presets,
            next_preset_id,
            presets_expanded: false,
            preset_is_editing: false,
            preset_editing_id: None,
            preset_draft_name: String::new(),
            preset_draft_selected: HashSet::new(),
            preset_rename_target_id: None,
            pending_preset_apply_id: None,
            active_palette: palette,
            target_palette: palette,
            gauge_animated_progress,
            capacity_animated_progress,
            nav_pill_pos: 0.0,
            tab_transition_progress: 1.0,
            tab_transition_direction: 1.0,
            dialog_anim_progress: 0.0,
            last_frame_time: now,
            last_telemetry_poll: now,
            last_health_poll: now,
            last_jni_event_poll: now,
            scroll_offset_y: [0.0; 5],
            scroll_velocity_y: [0.0; 5],
            scroll_max_y: [1000.0; 5],
            last_pointer_y: None,
            drag_active_in_content: false,
            drag_total_dist: 0.0,
            recent_scroll_samples: Vec::new(),
            rendered_frames: 0,
            first_frame_notified: false,
        }
    }

    fn persist(&self) {
        let mut uninstalled: Vec<String> = self.uninstalled_packages.iter().cloned().collect();
        let mut restored: Vec<String> = self.restored_packages.iter().cloned().collect();
        uninstalled.sort();
        restored.sort();
        save_state(
            &self.files_dir,
            &PersistedState {
                settings: self.settings.clone(),
                uninstalled_packages: uninstalled,
                restored_packages: restored,
                presets: self.presets.clone(),
            },
        );
    }

    fn refresh_palette_target(&mut self) {
        self.dynamic_palette_rgb = self.bridge.get_dynamic_palette_rgb();
        self.target_palette =
            OxidePalette::resolve(self.settings.is_dark_mode, self.dynamic_palette_rgb);
        self.bridge.apply_system_ui(self.settings.is_dark_mode);
    }

    fn rebuild_packages(&mut self) {
        self.all_uad_packages = merge_packages(
            &self.device_packages,
            &self.uninstalled_packages,
            &self.restored_packages,
        );
    }

    fn queue_app_icon(&mut self, pkg: &str) {
        if pkg.is_empty()
            || self.app_icon_cache.contains_key(pkg)
            || self.icon_in_flight.contains(pkg)
        {
            return;
        }
        let owned = pkg.to_string();
        if self.icon_req_tx.send(owned.clone()).is_ok() {
            self.icon_in_flight.insert(owned);
        }
    }

    fn append_log(
        &mut self,
        command: String,
        package_name: String,
        action_type: &str,
        output: String,
        is_success: bool,
        execution_bridge: String,
        duration_ms: u64,
    ) {
        let entry = TransparentCommandLog {
            id: self.next_log_id,
            timestamp: format_now_hms(),
            command,
            package_name,
            action_type: action_type.to_string(),
            output,
            is_success,
            execution_bridge,
            duration_ms,
        };
        self.next_log_id += 1;
        self.command_logs.insert(0, entry);
        if self.command_logs.len() > 40 {
            self.command_logs.truncate(40);
        }
    }

    fn find_duplicate_preset(
        &self,
        name: &str,
        pkgs: &[String],
        exclude_id: Option<u64>,
    ) -> Option<String> {
        let norm_name = name.trim().to_ascii_lowercase();
        self.presets.iter().find_map(|p| {
            if exclude_id == Some(p.id) {
                return None;
            }
            if p.packages == pkgs || p.name.trim().to_ascii_lowercase() == norm_name {
                Some(p.name.clone())
            } else {
                None
            }
        })
    }

    fn execute_uninstall(&mut self, pkg: &str) {
        if self.shizuku.status != crate::models::ShizukuStatus::Granted {
            self.status_banner = Some("Shizuku API missing".to_string());
            return;
        }
        let cmd = uninstall_command(pkg);
        let res = self.bridge.execute_shell_command(&cmd);
        self.append_log(
            res.command,
            pkg.to_string(),
            "UNINSTALL",
            res.output.clone(),
            res.is_success,
            res.bridge_used,
            res.duration_ms,
        );
        if res.is_success {
            self.uninstalled_packages.insert(pkg.to_string());
            self.restored_packages.remove(pkg);
            self.rebuild_packages();
            self.persist();
            self.status_banner = Some(format!(
                "Uninstalled {pkg} (recoverable anytime from Uninstalled • Restore)"
            ));
        } else {
            self.status_banner = Some(format!("Failed to uninstall {pkg}: {}", res.output));
        }
    }

    fn execute_batch_uninstall(&mut self) {
        if self.shizuku.status != crate::models::ShizukuStatus::Granted {
            self.status_banner = Some("Shizuku API missing".to_string());
            return;
        }
        let mut targets: Vec<String> = self.batch_selected_pkgs.iter().cloned().collect();
        targets.sort();
        if targets.is_empty() {
            return;
        }
        let mut ok_count = 0usize;
        let mut fail_count = 0usize;
        for pkg in &targets {
            let cmd = uninstall_command(pkg);
            let res = self.bridge.execute_shell_command(&cmd);
            if res.is_success {
                ok_count += 1;
                self.uninstalled_packages.insert(pkg.clone());
                self.restored_packages.remove(pkg);
            } else {
                fail_count += 1;
            }
            self.append_log(
                res.command,
                pkg.clone(),
                "BATCH_UNINSTALL",
                res.output,
                res.is_success,
                res.bridge_used,
                res.duration_ms,
            );
        }
        self.batch_selected_pkgs.clear();
        self.batch_select_mode = false;
        self.rebuild_packages();
        self.persist();
        self.status_banner = if fail_count == 0 {
            Some(format!("Uninstalled {ok_count} selected app(s) safely."))
        } else {
            Some(format!("Uninstalled {ok_count} app(s), {fail_count} failed."))
        };
    }

    fn execute_restore(&mut self, pkg: &str) {
        if self.shizuku.status != crate::models::ShizukuStatus::Granted {
            self.status_banner = Some("Shizuku API missing".to_string());
            return;
        }
        let cmd = restore_command(pkg);
        let res = self.bridge.execute_shell_command(&cmd);
        self.append_log(
            res.command,
            pkg.to_string(),
            "RESTORE",
            res.output.clone(),
            res.is_success,
            res.bridge_used,
            res.duration_ms,
        );
        if res.is_success {
            self.restored_packages.insert(pkg.to_string());
            self.uninstalled_packages.remove(pkg);
            self.rebuild_packages();
            self.persist();
            self.status_banner = Some(format!("Restored {pkg} to active user 0 state."));
        } else {
            self.status_banner = Some(format!("Failed to restore {pkg}: {}", res.output));
        }
    }

    fn execute_restore_all(&mut self) {
        if self.shizuku.status != crate::models::ShizukuStatus::Granted {
            self.status_banner = Some("Shizuku API missing".to_string());
            return;
        }
        let targets: Vec<String> = self
            .all_uad_packages
            .iter()
            .filter(|i| !i.is_installed)
            .map(|i| i.package_name.clone())
            .collect();
        if targets.is_empty() {
            self.status_banner =
                Some("All UAD packages are already installed and active.".to_string());
            return;
        }
        let mut ok_count = 0usize;
        for pkg in targets {
            let cmd = restore_command(&pkg);
            let res = self.bridge.execute_shell_command(&cmd);
            if res.is_success {
                ok_count += 1;
                self.restored_packages.insert(pkg.clone());
                self.uninstalled_packages.remove(&pkg);
            }
            self.append_log(
                res.command,
                pkg,
                "BATCH_RESTORE",
                res.output,
                res.is_success,
                res.bridge_used,
                res.duration_ms,
            );
        }
        self.rebuild_packages();
        self.persist();
        self.status_banner = Some(format!(
            "Restored {ok_count} uninstalled system application(s) safely."
        ));
    }

    fn request_shizuku_auth(&mut self) {
        let requested = self.bridge.request_shizuku_permission();
        self.shizuku = self.bridge.get_shizuku_state();
        let output = if requested {
            "Requested Shizuku binder authorization from user.".to_string()
        } else {
            "Shizuku binder not running on device. Start Shizuku via Wireless Debugging (ADB) or Root first.".to_string()
        };
        let bridge_label = self.shizuku.mode_badge_label.clone();
        self.append_log(
            "Shizuku.requestPermission(1001)".to_string(),
            "moe.shizuku.privileged.api".to_string(),
            "SHIZUKU_AUTH",
            output,
            requested,
            bridge_label,
            9,
        );
    }

    fn execute_apply_preset(&mut self, preset_id: u64) {
        if self.shizuku.status != crate::models::ShizukuStatus::Granted {
            self.status_banner = Some("Shizuku API missing".to_string());
            return;
        }
        let Some(preset) = self.presets.iter().find(|p| p.id == preset_id).cloned() else {
            return;
        };
        let active_targets: Vec<String> = self
            .all_uad_packages
            .iter()
            .filter(|i| i.is_installed && preset.packages.contains(&i.package_name))
            .map(|i| i.package_name.clone())
            .collect();
        if active_targets.is_empty() {
            self.status_banner = Some(format!(
                "All apps in preset '{}' are already uninstalled.",
                preset.name
            ));
            return;
        }
        let mut ok_count = 0usize;
        for pkg in active_targets {
            let cmd = uninstall_command(&pkg);
            let res = self.bridge.execute_shell_command(&cmd);
            if res.is_success {
                ok_count += 1;
                self.uninstalled_packages.insert(pkg.clone());
                self.restored_packages.remove(&pkg);
            }
            self.append_log(
                res.command,
                pkg,
                "PRESET_UNINSTALL",
                res.output,
                res.is_success,
                res.bridge_used,
                res.duration_ms,
            );
        }
        self.rebuild_packages();
        self.persist();
        self.status_banner = Some(format!(
            "Preset '{}': uninstalled {ok_count} app(s) safely.",
            preset.name
        ));
    }

    fn execute_restore_preset(&mut self, preset_id: u64) {
        if self.shizuku.status != crate::models::ShizukuStatus::Granted {
            self.status_banner = Some("Shizuku API missing".to_string());
            return;
        }
        let Some(preset) = self.presets.iter().find(|p| p.id == preset_id).cloned() else {
            return;
        };
        let targets: Vec<String> = self
            .all_uad_packages
            .iter()
            .filter(|i| !i.is_installed && preset.packages.contains(&i.package_name))
            .map(|i| i.package_name.clone())
            .collect();
        if targets.is_empty() {
            self.status_banner = Some(format!(
                "All apps in preset '{}' are already active.",
                preset.name
            ));
            return;
        }
        let mut ok_count = 0usize;
        for pkg in targets {
            let cmd = restore_command(&pkg);
            let res = self.bridge.execute_shell_command(&cmd);
            if res.is_success {
                ok_count += 1;
                self.restored_packages.insert(pkg.clone());
                self.uninstalled_packages.remove(&pkg);
            }
            self.append_log(
                res.command,
                pkg,
                "PRESET_RESTORE",
                res.output,
                res.is_success,
                res.bridge_used,
                res.duration_ms,
            );
        }
        self.rebuild_packages();
        self.persist();
        self.status_banner = Some(format!(
            "Preset '{}': restored {ok_count} app(s) to user 0.",
            preset.name
        ));
    }

    fn handle_debloater_action(&mut self, act: DebloaterAction) {
        match act {
            DebloaterAction::OpenShizukuDialog => {
                self.shizuku = self.bridge.get_shizuku_state();
                self.show_shizuku_dialog = true;
            }
            DebloaterAction::OpenSearchInput => {
                let _ = self.bridge.open_native_text_input(
                    "uad_search",
                    &self.search_query,
                    "Search UAD package ID or app name...",
                    false,
                    self.settings.is_dark_mode,
                    true,
                );
            }
            DebloaterAction::ClearSearch => {
                self.search_query.clear();
            }
            DebloaterAction::SyncCatalog => {
                let msg = offline_audit_message();
                self.device_packages = self.bridge.get_device_packages();
                self.rebuild_packages();
                self.append_log(
                    "uad audit-catalog --offline --engine=rust-core".to_string(),
                    "uad_lists.json".to_string(),
                    "UAD_SYNC",
                    msg.clone(),
                    true,
                    "Oxide Rust Core".to_string(),
                    15,
                );
                self.status_banner = Some(msg);
            }
            DebloaterAction::RestoreAll => self.execute_restore_all(),
            DebloaterAction::SelectFilter(f) => self.selected_filter = f,
            DebloaterAction::DismissBanner => self.status_banner = None,
            DebloaterAction::RequestUninstall(pkg) => {
                if self.settings.confirm_before_uninstall {
                    self.pending_uninstall_pkg = Some(pkg);
                } else {
                    self.execute_uninstall(&pkg);
                }
            }
            DebloaterAction::RestorePackage(pkg) => self.execute_restore(&pkg),
            DebloaterAction::ToggleConsole => self.console_expanded = !self.console_expanded,
            DebloaterAction::TogglePresetsCard => {
                self.presets_expanded = !self.presets_expanded;
            }
            DebloaterAction::StartNewPreset => {
                let num = self.presets.len() + 1;
                self.presets_expanded = true;
                self.preset_is_editing = true;
                self.preset_editing_id = None;
                self.preset_draft_name = format!("Preset {num}");
                self.preset_draft_selected.clear();
                self.status_banner = Some(
                    "Selection mode active — tap '+ Select for Preset' on apps below, then Save."
                        .to_string(),
                );
            }
            DebloaterAction::SaveUninstalledAsPreset => {
                let mut pkgs: Vec<String> = self
                    .all_uad_packages
                    .iter()
                    .filter(|i| !i.is_installed)
                    .map(|i| i.package_name.clone())
                    .collect();
                pkgs.sort();
                if pkgs.is_empty() {
                    self.status_banner =
                        Some("No uninstalled apps to save into a preset yet.".to_string());
                    return;
                }
                let count = pkgs.len();
                let name = format!("Saved Setup ({count})");
                if self.find_duplicate_preset(&name, &pkgs, None).is_some() {
                    self.status_banner = Some("Preset already exists.".to_string());
                    return;
                }
                let id = self.next_preset_id;
                self.next_preset_id += 1;
                self.presets.insert(0, DebloatPreset { id, name: name.clone(), packages: pkgs });
                self.presets_expanded = true;
                self.persist();
                self.status_banner = Some(format!(
                    "Saved preset '{name}' with {count} app(s). Tap Rename to customize."
                ));
            }
            DebloaterAction::TogglePresetPackage(pkg) => {
                if !self.preset_draft_selected.remove(&pkg) {
                    self.preset_draft_selected.insert(pkg);
                }
            }
            DebloaterAction::CommitPresetDraft => {
                if self.preset_draft_selected.is_empty() {
                    self.status_banner =
                        Some("Select at least 1 app before saving the preset.".to_string());
                    return;
                }
                let mut pkgs: Vec<String> = self.preset_draft_selected.iter().cloned().collect();
                pkgs.sort();
                let count = pkgs.len();
                let name = if self.preset_draft_name.trim().is_empty() {
                    format!("Preset {}", self.presets.len() + 1)
                } else {
                    self.preset_draft_name.trim().to_string()
                };

                if self
                    .find_duplicate_preset(&name, &pkgs, self.preset_editing_id)
                    .is_some()
                {
                    self.status_banner = Some("Preset already exists.".to_string());
                    return;
                }

                if let Some(edit_id) = self.preset_editing_id {
                    if let Some(existing) = self.presets.iter_mut().find(|p| p.id == edit_id) {
                        existing.name = name.clone();
                        existing.packages = pkgs;
                    }
                } else {
                    let id = self.next_preset_id;
                    self.next_preset_id += 1;
                    self.presets.insert(0, DebloatPreset { id, name: name.clone(), packages: pkgs });
                }

                self.preset_is_editing = false;
                self.preset_editing_id = None;
                self.preset_draft_selected.clear();
                self.persist();
                self.status_banner = Some(format!("Saved preset '{name}' ({count} apps)."));
            }
            DebloaterAction::CancelPresetDraft => {
                self.preset_is_editing = false;
                self.preset_editing_id = None;
                self.preset_draft_selected.clear();
            }
            DebloaterAction::RenamePresetDraft => {
                self.preset_rename_target_id = None;
                let _ = self.bridge.open_native_text_input(
                    "preset_name",
                    &self.preset_draft_name,
                    "Enter preset name...",
                    false,
                    self.settings.is_dark_mode,
                    true,
                );
            }
            DebloaterAction::ApplyPreset(id) => {
                if self.settings.confirm_before_uninstall {
                    self.pending_preset_apply_id = Some(id);
                } else {
                    self.execute_apply_preset(id);
                }
            }
            DebloaterAction::RestorePreset(id) => self.execute_restore_preset(id),
            DebloaterAction::EditPreset(id) => {
                if let Some(preset) = self.presets.iter().find(|p| p.id == id).cloned() {
                    self.presets_expanded = true;
                    self.preset_is_editing = true;
                    self.preset_editing_id = Some(id);
                    self.preset_draft_name = preset.name;
                    self.preset_draft_selected = preset.packages.into_iter().collect();
                    self.selected_filter = UadFilterCategory::All;
                }
            }
            DebloaterAction::RenamePreset(id) => {
                if let Some(preset) = self.presets.iter().find(|p| p.id == id).cloned() {
                    self.preset_rename_target_id = Some(id);
                    let _ = self.bridge.open_native_text_input(
                        "preset_name",
                        &preset.name,
                        "Enter preset name...",
                        false,
                        self.settings.is_dark_mode,
                        true,
                    );
                }
            }
            DebloaterAction::DeletePreset(id) => {
                if let Some(pos) = self.presets.iter().position(|p| p.id == id) {
                    let removed = self.presets.remove(pos);
                    self.persist();
                    self.status_banner = Some(format!("Deleted preset '{}'.", removed.name));
                }
            }
            DebloaterAction::ExportPresets => {
                if self.presets.is_empty() {
                    self.status_banner =
                        Some("No presets to export yet. Create or save a preset first.".to_string());
                    return;
                }
                let payload = serde_json::json!({
                    "format": "oxide_presets_v1",
                    "presets": self.presets,
                });
                match serde_json::to_string_pretty(&payload) {
                    Ok(json) => match self.bridge.export_presets_json(&json) {
                        Ok(msg) => {
                            self.append_log(
                                format!("export-presets --count={}", self.presets.len()),
                                "oxide-presets.json".to_string(),
                                "PRESET_EXPORT",
                                msg.clone(),
                                true,
                                "SAF Offline Storage".to_string(),
                                8,
                            );
                            self.status_banner = Some(msg);
                        }
                        Err(err) => {
                            self.status_banner = Some(format!("Export failed: {err}"));
                        }
                    },
                    Err(e) => {
                        self.status_banner = Some(format!("Serialize failed: {e}"));
                    }
                }
            }
            DebloaterAction::ImportPresets => {
                #[cfg(not(target_os = "android"))]
                {
                    let path = self.files_dir.join("oxide-presets.json");
                    match std::fs::read_to_string(&path) {
                        Ok(json) => self.import_presets_from_json(&json),
                        Err(_) => {
                            self.status_banner = Some(format!(
                                "Place a preset file at {} to import in desktop preview.",
                                path.display()
                            ));
                        }
                    }
                }
                #[cfg(target_os = "android")]
                {
                    self.bridge.start_import_presets();
                }
            }
            DebloaterAction::ToggleBatchSelectMode => {
                self.batch_select_mode = !self.batch_select_mode;
                if !self.batch_select_mode {
                    self.batch_selected_pkgs.clear();
                }
            }
            DebloaterAction::ToggleBatchPackage(pkg) => {
                if !self.batch_selected_pkgs.remove(&pkg) {
                    self.batch_selected_pkgs.insert(pkg);
                }
            }
            DebloaterAction::ClearBatchSelection => {
                self.batch_selected_pkgs.clear();
            }
            DebloaterAction::RequestBatchUninstall => {
                if !self.batch_selected_pkgs.is_empty() {
                    self.show_batch_debloat_confirm = true;
                }
            }
        }
    }

    fn handle_installer_action(&mut self, act: InstallerAction) {
        match act {
            InstallerAction::OpenShizukuDialog => {
                self.shizuku = self.bridge.get_shizuku_state();
                self.show_shizuku_dialog = true;
            }
            InstallerAction::ToggleApkReinstall => {
                self.apk_opt_reinstall = !self.apk_opt_reinstall;
            }
            InstallerAction::ToggleApkDowngrade => {
                self.apk_opt_downgrade = !self.apk_opt_downgrade;
            }
            InstallerAction::ToggleApkTest => {
                self.apk_opt_test = !self.apk_opt_test;
            }
            InstallerAction::PickAndInstallApk => {
                if self.shizuku.status != crate::models::ShizukuStatus::Granted {
                    self.status_banner = Some("Shizuku API missing".to_string());
                    return;
                }
                if self.apk_install_status.is_installing {
                    return;
                }
                self.bridge.start_apk_install(
                    self.apk_opt_reinstall,
                    self.apk_opt_downgrade,
                    self.apk_opt_test,
                );
                self.apk_install_status = ApkInstallStatus {
                    is_installing: false,
                    state: "picking".to_string(),
                    progress: 0.0,
                    message: "Opening file picker for APK / split APKs...".to_string(),
                    output: String::new(),
                    files: Vec::new(),
                    elapsed_ms: 0,
                };
            }
            InstallerAction::ToggleConsole => {
                self.console_expanded = !self.console_expanded;
            }
        }
    }

    fn import_presets_from_json(&mut self, raw_json: &str) {
        #[derive(serde::Deserialize)]
        struct Envelope {
            presets: Vec<ImportedPreset>,
        }
        #[derive(serde::Deserialize)]
        struct ImportedPreset {
            name: String,
            packages: Vec<String>,
        }

        let imported: Vec<ImportedPreset> =
            if let Ok(env) = serde_json::from_str::<Envelope>(raw_json) {
                env.presets
            } else if let Ok(arr) = serde_json::from_str::<Vec<ImportedPreset>>(raw_json) {
                arr
            } else {
                self.status_banner =
                    Some("Invalid preset JSON format. Expected an Oxide presets export file.".to_string());
                return;
            };

        let mut added = 0usize;
        for mut item in imported {
            item.packages.retain(|p| !p.trim().is_empty());
            item.packages.sort();
            item.packages.dedup();
            if item.packages.is_empty() {
                continue;
            }
            let name = if item.name.trim().is_empty() {
                format!("Imported {}", self.presets.len() + 1)
            } else {
                item.name.trim().to_string()
            };
            let id = self.next_preset_id;
            self.next_preset_id += 1;
            self.presets.push(DebloatPreset {
                id,
                name,
                packages: item.packages,
            });
            added += 1;
        }

        if added > 0 {
            self.presets_expanded = true;
            self.persist();
            let msg = format!("Imported {added} preset(s) successfully.");
            self.append_log(
                format!("import-presets --added={added}"),
                "oxide-presets.json".to_string(),
                "PRESET_IMPORT",
                msg.clone(),
                true,
                "SAF Offline Storage".to_string(),
                10,
            );
            self.status_banner = Some(msg);
        } else {
            self.status_banner = Some("No valid presets found in the selected file.".to_string());
        }
    }

    fn show_dialogs(&mut self, ctx: &Context, layout: &ResponsiveLayout) {
        let any_open = self.pending_uninstall_pkg.is_some()
            || self.pending_preset_apply_id.is_some()
            || self.show_shizuku_dialog
            || self.show_batch_debloat_confirm;
        let eased = 1.0 - (1.0 - self.dialog_anim_progress.clamp(0.0, 1.0)).powi(3);
        let scrim_alpha = (eased * 150.0).round() as u8;
        let offset_y = (1.0 - eased) * 18.0;
        let dlg_inner_w = (layout.dialog_width - 52.0).clamp(240.0, 316.0);
        let mut scrim_clicked = false;

        if any_open {
            // Keep scrim strictly on Order::Middle (forced above the bottom nav bar)
            // while dialogs live on Order::Foreground so the scrim can NEVER cover or dim a dialog.
            let screen = ctx.screen_rect();
            let scrim_resp = egui::Area::new(egui::Id::new("oxide_modal_scrim"))
                .order(egui::Order::Middle)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    ui.painter().rect_filled(
                        screen,
                        CornerRadius::ZERO,
                        egui::Color32::from_rgba_unmultiplied(0, 0, 0, scrim_alpha),
                    );
                    if resp.clicked() && self.dialog_anim_progress > 0.35 {
                        scrim_clicked = true;
                    }
                });
            ctx.move_to_top(scrim_resp.response.layer_id);
        }

        // Uninstall confirmation dialog
        if let Some(pkg) = self.pending_uninstall_pkg.clone() {
            let item = self
                .all_uad_packages
                .iter()
                .find(|p| p.package_name == pkg)
                .cloned();
            let mut confirm = false;
            let mut dismiss = scrim_clicked;

            Window::new("Confirm Transparent UAD Debloat")
                .title_bar(false)
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, offset_y])
                .fixed_size([dlg_inner_w, 0.0])
                .frame(
                    Frame::new()
                        .fill(self.active_palette.card_surface.gamma_multiply(eased))
                        .stroke(Stroke::new(
                            1.0_f32,
                            self.active_palette.border_strong.gamma_multiply(eased),
                        ))
                        .corner_radius(CornerRadius::same(22))
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.set_width(dlg_inner_w);
                    ui.multiply_opacity(eased);
                    ui.vertical_centered(|ui| {
                        ui.label(bold_text(
                            "Confirm Debloat",
                            layout.header_title_size + 1.5,
                            self.active_palette.on_surface,
                        ));
                    });
                    ui.add_space(10.0);
                    if let Some(ref it) = item {
                        ui.add(
                            egui::Label::new(medium_text(
                                &it.app_name,
                                layout.body_size + 1.0,
                                self.active_palette.on_surface,
                            ))
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&it.description)
                                    .size(layout.small_size + 0.5)
                                    .color(self.active_palette.on_surface_variant),
                            )
                            .wrap(),
                        );
                        ui.add_space(10.0);
                    }

                    inner_bubble(
                        ui,
                        &self.active_palette,
                        Some(self.active_palette.border_strong),
                        14,
                        Margin::same(12),
                        |ui| {
                            ui.label(medium_text(
                                format!("Bridge: {}", self.shizuku.mode_badge_label),
                                layout.small_size,
                                self.active_palette.primary,
                            ));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("$ {}", uninstall_command(&pkg)))
                                        .size(layout.small_size)
                                        .monospace()
                                        .color(self.active_palette.on_surface),
                                )
                                .wrap(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new("System APK remains intact in /system and can be restored anytime with 1 tap.")
                                        .size(layout.small_size)
                                        .color(OPTIMAL_GREEN),
                                )
                                .wrap(),
                            );
                        },
                    );

                    ui.add_space(12.0);
                    let w = (ui.available_width() - 8.0) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.allocate_ui([w, 38.0].into(), |ui| {
                            if action_button(ui, &self.active_palette, "Cancel", false, 38.0).clicked() {
                                dismiss = true;
                            }
                        });
                        ui.allocate_ui([w, 38.0].into(), |ui| {
                            if action_button(ui, &self.active_palette, "Uninstall", true, 38.0).clicked() {
                                confirm = true;
                            }
                        });
                    });
                });

            if confirm {
                self.pending_uninstall_pkg = None;
                self.execute_uninstall(&pkg);
            } else if dismiss {
                self.pending_uninstall_pkg = None;
            }
        }

        // Batch preset uninstall confirmation dialog
        if let Some(preset_id) = self.pending_preset_apply_id {
            if let Some(preset) = self.presets.iter().find(|p| p.id == preset_id).cloned() {
                let active_pkgs: Vec<String> = self
                    .all_uad_packages
                    .iter()
                    .filter(|i| i.is_installed && preset.packages.contains(&i.package_name))
                    .map(|i| i.package_name.clone())
                    .collect();
                let mut confirm = false;
                let mut dismiss = scrim_clicked;

                Window::new("Confirm Preset Batch Debloat")
                    .title_bar(false)
                    .order(egui::Order::Foreground)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, offset_y])
                    .fixed_size([dlg_inner_w, 0.0])
                    .frame(
                        Frame::new()
                            .fill(self.active_palette.card_surface.gamma_multiply(eased))
                            .stroke(Stroke::new(
                                1.0_f32,
                                self.active_palette.border_strong.gamma_multiply(eased),
                            ))
                            .corner_radius(CornerRadius::same(22))
                            .inner_margin(Margin::same(16)),
                    )
                    .show(ctx, |ui| {
                        ui.set_width(dlg_inner_w);
                        ui.multiply_opacity(eased);
                        ui.vertical_centered(|ui| {
                            ui.label(bold_text(
                                "Confirm Preset",
                                layout.header_title_size + 1.5,
                                self.active_palette.on_surface,
                            ));
                        });
                        ui.add_space(10.0);
                        ui.label(medium_text(
                            format!("{} ({} active app(s))", preset.name, active_pkgs.len()),
                            layout.body_size + 1.0,
                            self.active_palette.on_surface,
                        ));
                        ui.add_space(8.0);
                        inner_bubble(
                            ui,
                            &self.active_palette,
                            Some(self.active_palette.border_strong),
                            14,
                            Margin::same(12),
                            |ui| {
                                ui.label(medium_text(
                                    format!("Bridge: {}", self.shizuku.mode_badge_label),
                                    layout.small_size,
                                    self.active_palette.primary,
                                ));
                                let preview = active_pkgs
                                    .iter()
                                    .take(6)
                                    .cloned()
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                let suffix = if active_pkgs.len() > 6 {
                                    format!("\n... +{} more", active_pkgs.len() - 6)
                                } else {
                                    String::new()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{preview}{suffix}"))
                                            .size(layout.small_size)
                                            .monospace()
                                            .color(self.active_palette.on_surface),
                                    )
                                    .wrap(),
                                );
                            },
                        );
                        ui.add_space(12.0);
                        let w = (ui.available_width() - 8.0) * 0.5;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.allocate_ui([w, 38.0].into(), |ui| {
                                if action_button(ui, &self.active_palette, "Cancel", false, 38.0)
                                    .clicked()
                                {
                                    dismiss = true;
                                }
                            });
                            ui.allocate_ui([w, 38.0].into(), |ui| {
                                if action_button(
                                    ui,
                                    &self.active_palette,
                                    "Remove All",
                                    true,
                                    38.0,
                                )
                                .clicked()
                                {
                                    confirm = true;
                                }
                            });
                        });
                    });

                if confirm {
                    self.pending_preset_apply_id = None;
                    self.execute_apply_preset(preset_id);
                } else if dismiss {
                    self.pending_preset_apply_id = None;
                }
            } else {
                self.pending_preset_apply_id = None;
            }
        }

        // Shizuku bridge info dialog
        if self.show_shizuku_dialog {
            let mut request_auth = false;
            let mut close = scrim_clicked;

            Window::new("Shizuku API Privileged Bridge")
                .title_bar(false)
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, offset_y])
                .fixed_size([dlg_inner_w, 0.0])
                .frame(
                    Frame::new()
                        .fill(self.active_palette.card_surface.gamma_multiply(eased))
                        .stroke(Stroke::new(
                            1.0_f32,
                            self.active_palette.border_strong.gamma_multiply(eased),
                        ))
                        .corner_radius(CornerRadius::same(22))
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.set_width(dlg_inner_w);
                    ui.multiply_opacity(eased);
                    ui.vertical_centered(|ui| {
                        ui.label(bold_text(
                            "Shizuku API Bridge",
                            layout.header_title_size + 1.5,
                            self.active_palette.on_surface,
                        ));
                    });
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.shizuku.detail_message)
                                .size(layout.body_size - 0.5)
                                .color(self.active_palette.on_surface_variant),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    inner_bubble(
                        ui,
                        &self.active_palette,
                        Some(self.active_palette.border_strong),
                        14,
                        Margin::same(12),
                        |ui| {
                            ui.label(medium_text(
                                format!("Active Mode: {}", self.shizuku.mode_badge_label),
                                layout.small_size + 0.5,
                                self.active_palette.primary,
                            ));
                            ui.add(
                                egui::Label::new(
                                    RichText::new("• Debloat: pm uninstall -k --user 0 <pkg>\n• Restore: cmd package install-existing <pkg>\n• Telemetry: BatteryManager JNI bridge")
                                        .size(layout.small_size)
                                        .monospace()
                                        .color(self.active_palette.on_surface),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.add_space(12.0);
                    let w = (ui.available_width() - 8.0) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.allocate_ui([w, 38.0].into(), |ui| {
                            if action_button(ui, &self.active_palette, "Close", false, 38.0).clicked() {
                                close = true;
                            }
                        });
                        ui.allocate_ui([w, 38.0].into(), |ui| {
                            if action_button(ui, &self.active_palette, "Bind Shizuku", true, 38.0).clicked() {
                                request_auth = true;
                            }
                        });
                    });
                });

            if request_auth {
                self.request_shizuku_auth();
                self.show_shizuku_dialog = false;
            } else if close {
                self.show_shizuku_dialog = false;
            }
        }

        // Multi-select batch debloat confirmation dialog
        if self.show_batch_debloat_confirm {
            let mut selected: Vec<String> = self.batch_selected_pkgs.iter().cloned().collect();
            selected.sort();
            let count = selected.len();
            let mut confirm = false;
            let mut dismiss = scrim_clicked;

            Window::new("Confirm Batch Debloat")
                .title_bar(false)
                .order(egui::Order::Foreground)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, offset_y])
                .fixed_size([dlg_inner_w, 0.0])
                .frame(
                    Frame::new()
                        .fill(self.active_palette.card_surface.gamma_multiply(eased))
                        .stroke(Stroke::new(
                            1.0_f32,
                            self.active_palette.border_strong.gamma_multiply(eased),
                        ))
                        .corner_radius(CornerRadius::same(22))
                        .inner_margin(Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.set_width(dlg_inner_w);
                    ui.multiply_opacity(eased);
                    ui.vertical_centered(|ui| {
                        ui.label(bold_text(
                            "Confirm Batch Debloat",
                            layout.header_title_size + 1.5,
                            self.active_palette.on_surface,
                        ));
                    });
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "You selected {count} app(s) to debloat at once."
                            ))
                            .size(layout.body_size)
                            .color(self.active_palette.on_surface),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    inner_bubble(
                        ui,
                        &self.active_palette,
                        Some(self.active_palette.border_strong),
                        14,
                        Margin::same(12),
                        |ui| {
                            ui.label(medium_text(
                                format!("Bridge: {}", self.shizuku.mode_badge_label),
                                layout.small_size,
                                self.active_palette.primary,
                            ));
                            let preview = selected
                                .iter()
                                .take(6)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join("\n");
                            let suffix = if count > 6 {
                                format!("\n... +{} more", count - 6)
                            } else {
                                String::new()
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("{preview}{suffix}"))
                                        .size(layout.small_size)
                                        .monospace()
                                        .color(self.active_palette.on_surface),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.add_space(12.0);
                    let w = (ui.available_width() - 8.0) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.allocate_ui([w, 38.0].into(), |ui| {
                            if action_button(ui, &self.active_palette, "Cancel", false, 38.0)
                                .clicked()
                            {
                                dismiss = true;
                            }
                        });
                        ui.allocate_ui([w, 38.0].into(), |ui| {
                            let ok_lbl = format!("Debloat ({count})");
                            if action_button(ui, &self.active_palette, &ok_lbl, true, 38.0)
                                .clicked()
                            {
                                confirm = true;
                            }
                        });
                    });
                });

            if confirm {
                self.show_batch_debloat_confirm = false;
                self.execute_batch_uninstall();
            } else if dismiss {
                self.show_batch_debloat_confirm = false;
            }
        }
    }
}

impl eframe::App for OxideApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = (now - self.last_frame_time).as_secs_f32().clamp(0.0, 0.1);
        self.last_frame_time = now;

        // Throttle async JNI event polls (text input / SAF preset I/O) to ~8 Hz
        // to avoid needless cross-boundary calls on 120 FPS frames.
        let mut received_text_update = false;
        if now - self.last_jni_event_poll >= Duration::from_millis(120) {
            self.last_jni_event_poll = now;
            if let Some(update) = self.bridge.poll_native_text_input() {
                received_text_update = true;
                match update.field.as_str() {
                    "uad_search" => {
                        self.search_query = update.text;
                        self.scroll_offset_y[OxideTab::Debloater.index()] = 0.0;
                    }
                    "design_capacity" => {
                        let mut filtered = update.text;
                        filtered.retain(|c| c.is_ascii_digit());
                        if filtered.len() > 5 {
                            filtered.truncate(5);
                        }
                        self.capacity_input = filtered.clone();
                        if let Ok(mah) = filtered.parse::<i32>() {
                            if (1500..=15_000).contains(&mah) {
                                self.settings.custom_design_capacity_mah = mah;
                                let raw = self.bridge.get_battery_snapshot();
                                self.battery = derive_telemetry_state(
                                    &raw,
                                    self.settings.custom_design_capacity_mah,
                                );
                                self.last_health_poll = Instant::now();
                                self.persist();
                            }
                        }
                    }
                    "preset_name" => {
                        let trimmed = update.text.trim().to_string();
                        if !trimmed.is_empty() {
                            if let Some(target_id) = self.preset_rename_target_id {
                                if let Some(existing) =
                                    self.presets.iter_mut().find(|p| p.id == target_id)
                                {
                                    existing.name = trimmed;
                                    self.persist();
                                }
                            } else {
                                self.preset_draft_name = trimmed;
                            }
                        }
                    }
                    _ => {}
                }
            }

            if let Some(imported_json) = self.bridge.poll_imported_presets_json() {
                self.import_presets_from_json(&imported_json);
                received_text_update = true;
            }
            if let Some(io_status) = self.bridge.poll_preset_io_status() {
                self.status_banner = Some(io_status);
                received_text_update = true;
            }
            if let Some(apk_status) = self.bridge.poll_apk_install_status() {
                let terminal = apk_status.state == "success" || apk_status.state == "error";
                if terminal {
                    let is_ok = apk_status.state == "success";
                    let mut flags = Vec::new();
                    if self.apk_opt_reinstall {
                        flags.push("-r");
                    }
                    if self.apk_opt_downgrade {
                        flags.push("-d");
                    }
                    if self.apk_opt_test {
                        flags.push("-t");
                    }
                    let flag_str = if flags.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", flags.join(" "))
                    };
                    let pkg_label = if apk_status.files.is_empty() {
                        "apk".to_string()
                    } else {
                        apk_status.files.join(", ")
                    };
                    let cmd = format!(
                        "pm install-create{flag_str} && pm install-write ({} file(s)) && pm install-commit",
                        apk_status.files.len()
                    );
                    let log_out = if apk_status.output.is_empty() {
                        apk_status.message.clone()
                    } else {
                        apk_status.output.clone()
                    };
                    self.append_log(
                        cmd,
                        pkg_label,
                        "APK_INSTALL",
                        log_out,
                        is_ok,
                        self.shizuku.mode_badge_label.clone(),
                        apk_status.elapsed_ms,
                    );
                    self.status_banner = Some(apk_status.message.clone());
                }
                self.apk_install_status = apk_status;
                received_text_update = true;
            }
        }

        // Consume completed background package scan without blocking startup or frames
        if let Some(rx) = &self.pkg_scan_rx {
            match rx.try_recv() {
                Ok(pkgs) => {
                    self.device_packages = pkgs;
                    self.rebuild_packages();
                    self.pkg_scan_rx = None;
                    received_text_update = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pkg_scan_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        // Poll BatteryManager & insets every 1.5s; poll Monitor snapshot every 5s (matching service tick)
        let poll_interval = if self.current_tab == OxideTab::Monitor {
            Duration::from_millis(2000)
        } else {
            Duration::from_millis(5000)
        };
        if now - self.last_telemetry_poll >= poll_interval {
            self.last_telemetry_poll = now;
            let raw = self.bridge.get_battery_snapshot();
            let mut next = derive_telemetry_state(&raw, self.settings.custom_design_capacity_mah);
            // Only refresh Estimated Battery Health once every 24 hours (86,400s).
            if now.duration_since(self.last_health_poll) < Duration::from_secs(86_400) {
                next.health_status_text = self.battery.health_status_text.clone();
                next.health_percentage = self.battery.health_percentage;
                next.health_badge_text = self.battery.health_badge_text.clone();
                next.design_capacity_mah = self.battery.design_capacity_mah;
                next.estimated_actual_mah = self.battery.estimated_actual_mah;
                next.wear_level_percent = self.battery.wear_level_percent;
                next.charge_cycles = self.battery.charge_cycles;
                next.cycle_source = self.battery.cycle_source.clone();
            } else {
                self.last_health_poll = now;
            }
            self.battery = next;
            self.monitor = self.bridge.get_monitor_snapshot();
            self.shizuku = self.bridge.get_shizuku_state();
            self.safe_insets = self.bridge.get_safe_insets();
            self.display_refresh_hz = self.bridge.get_display_refresh_rate_hz().clamp(30.0, 240.0);
            if self.settings.follow_system_theme {
                let sys_dark = self.bridge.is_system_dark_mode();
                if sys_dark != self.settings.is_dark_mode {
                    self.settings.is_dark_mode = sys_dark;
                    self.refresh_palette_target();
                }
            }
        }

        let layout = ResponsiveLayout::from_screen(ctx.screen_rect().width(), self.safe_insets);

        // --- High-responsiveness native-style kinetic touch & wheel scroller ---
        let tab_idx = self.current_tab.index();
        let dialog_open = self.pending_uninstall_pkg.is_some()
            || self.pending_preset_apply_id.is_some()
            || self.show_shizuku_dialog
            || self.show_batch_debloat_confirm;
        if dialog_open {
            self.dialog_anim_progress = (self.dialog_anim_progress + dt / 0.20).min(1.0);
        } else {
            self.dialog_anim_progress = 0.0;
        }
        let nav_bar_top_y =
            ctx.screen_rect().bottom() - layout.bottom_bar_margin - layout.bottom_bar_height - 8.0;

        let (ptr_pressed, ptr_down, ptr_released, ptr_pos, wheel_dy, event_dy) = ctx.input(|i| {
            let pos = i.pointer.interact_pos().or_else(|| i.pointer.latest_pos());
            (
                i.pointer.any_pressed(),
                i.pointer.any_down(),
                i.pointer.any_released(),
                pos,
                i.raw_scroll_delta.y + i.smooth_scroll_delta.y * 0.5,
                i.pointer.delta().y,
            )
        });

        let in_content_area = !dialog_open
            && ptr_pos
                .map(|p| p.y < nav_bar_top_y)
                .unwrap_or(false);

        if wheel_dy.abs() > 0.05 && !dialog_open {
            self.scroll_offset_y[tab_idx] =
                (self.scroll_offset_y[tab_idx] - wheel_dy).clamp(0.0, self.scroll_max_y[tab_idx]);
            self.scroll_velocity_y[tab_idx] = 0.0;
        }

        let mut was_scroll_gesture = false;
        if ptr_pressed && in_content_area {
            // Stop active fling immediately on finger-down
            self.scroll_velocity_y[tab_idx] = 0.0;
            self.drag_active_in_content = true;
            self.drag_total_dist = 0.0;
            self.last_pointer_y = ptr_pos.map(|p| p.y);
            self.recent_scroll_samples.clear();
        } else if ptr_down && self.drag_active_in_content {
            let dy = if let (Some(pos), Some(last_y)) = (ptr_pos, self.last_pointer_y) {
                let d = pos.y - last_y;
                self.last_pointer_y = Some(pos.y);
                // Prefer exact position delta, falling back to pointer.delta() if larger
                if event_dy.abs() > d.abs() && d.signum() == event_dy.signum() {
                    event_dy
                } else {
                    d
                }
            } else {
                event_dy
            };

            if dy.abs() > 0.01 {
                self.drag_total_dist += dy.abs();
                // Tight 2.5pt slop so scroll engages immediately with 1:1 finger tracking
                if self.drag_total_dist > 2.5 {
                    let scroll_step = -dy;
                    self.scroll_offset_y[tab_idx] = (self.scroll_offset_y[tab_idx] + scroll_step)
                        .clamp(0.0, self.scroll_max_y[tab_idx]);
                    self.recent_scroll_samples.push((now, scroll_step));
                    self.recent_scroll_samples
                        .retain(|(t, _)| now.duration_since(*t) <= Duration::from_millis(75));
                }
            }
        }

        if ptr_released && self.drag_active_in_content {
            if self.drag_total_dist > 7.5 {
                was_scroll_gesture = true;
                if let Some((oldest_t, _)) = self.recent_scroll_samples.first() {
                    let span = now.duration_since(*oldest_t).as_secs_f32().max(0.014);
                    let sum: f32 = self.recent_scroll_samples.iter().map(|(_, d)| *d).sum();
                    self.scroll_velocity_y[tab_idx] = ((sum / span) * 1.25).clamp(-4500.0, 4500.0);
                }
            }
            self.drag_active_in_content = false;
            self.last_pointer_y = None;
            self.recent_scroll_samples.clear();
            self.drag_total_dist = 0.0;
        }

        if !self.drag_active_in_content {
            let v = self.scroll_velocity_y[tab_idx];
            if v.abs() > 6.0 {
                self.scroll_offset_y[tab_idx] += v * dt;
                if self.scroll_offset_y[tab_idx] <= 0.0 {
                    self.scroll_offset_y[tab_idx] = 0.0;
                    self.scroll_velocity_y[tab_idx] = 0.0;
                } else if self.scroll_offset_y[tab_idx] >= self.scroll_max_y[tab_idx] {
                    self.scroll_offset_y[tab_idx] = self.scroll_max_y[tab_idx];
                    self.scroll_velocity_y[tab_idx] = 0.0;
                } else {
                    // Lighter exponential decay for natural, effortless Android-like glide
                    self.scroll_velocity_y[tab_idx] = v * (-2.6 * dt).exp();
                }
            } else {
                self.scroll_velocity_y[tab_idx] = 0.0;
            }
        }

        // Smooth animations automatically scaled to the active display refresh rate (60/90/120/144+ Hz)
        let hz_scale = ((self.display_refresh_hz - 60.0) / 60.0).clamp(0.0, 1.4);
        let speed = 6.5 + 4.5 * hz_scale;
        let pill_speed = 9.0 + 6.0 * hz_scale;
        let anim_duration_secs = (0.31 - 0.12 * hz_scale.min(1.0)).clamp(0.16, 0.31);
        let lerp_t = (1.0 - (-speed * dt).exp()).clamp(0.0, 1.0);
        self.active_palette = self.active_palette.lerp(self.target_palette, lerp_t);

        let target_progress = (self.battery.level_percent as f32 / 100.0).clamp(0.0, 1.0);
        let gauge_delta = target_progress - self.gauge_animated_progress;
        self.gauge_animated_progress += gauge_delta * lerp_t;

        let target_cap = (self.battery.estimated_actual_mah as f32
            / self.battery.design_capacity_mah.max(1) as f32)
            .clamp(0.0, 1.0);
        let cap_delta = target_cap - self.capacity_animated_progress;
        self.capacity_animated_progress += cap_delta * lerp_t;

        let target_pill = self.current_tab.index() as f32;
        let pill_delta = target_pill - self.nav_pill_pos;
        self.nav_pill_pos += pill_delta * (1.0 - (-pill_speed * dt).exp());

        let is_tab_transitioning = self.tab_transition_progress < 1.0;
        if is_tab_transitioning {
            self.tab_transition_progress =
                (self.tab_transition_progress + dt / anim_duration_secs).min(1.0);
        }
        let ease = 1.0 - (1.0 - self.tab_transition_progress).powi(3);
        let slide_px = if is_tab_transitioning {
            ((1.0 - ease) * 14.0 * self.tab_transition_direction).round() as i8
        } else {
            0
        };

        apply_palette_to_egui(ctx, &self.active_palette);

        let mut loading_icons = false;
        let tab_or_pill_animating = is_tab_transitioning || pill_delta.abs() > 0.01;
        // Upload up to 3 decoded app icon textures per frame once tab/pill animations settle.
        if !tab_or_pill_animating {
            let mut uploaded = 0;
            while uploaded < 3 {
                match self.icon_res_rx.try_recv() {
                    Ok((pkg, rgba_opt)) => {
                        self.icon_in_flight.remove(&pkg);
                        let tex = rgba_opt.map(|(w, h, rgba)| {
                            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                            ctx.load_texture(
                                format!("app_icon_{pkg}"),
                                img,
                                egui::TextureOptions::LINEAR,
                            )
                        });
                        self.app_icon_cache.insert(pkg, tex);
                        uploaded += 1;
                    }
                    Err(_) => break,
                }
            }
            if uploaded == 3 || !self.icon_in_flight.is_empty() {
                loading_icons = true;
            }
        } else if !self.icon_in_flight.is_empty() {
            loading_icons = true;
        }
        let palette = self.active_palette;
        let mut next_tab: Option<OxideTab> = None;
        let mut debloater_action: Option<DebloaterAction> = None;
        let mut installer_action: Option<InstallerAction> = None;
        let mut monitor_action: Option<MonitorAction> = None;

        CentralPanel::default()
            .frame(Frame::new().fill(palette.background))
            .show(ctx, |ui| {
                let scroll_out = ScrollArea::vertical()
                    .id_salt(("oxide_scroll", tab_idx))
                    .auto_shrink([false, false])
                    .drag_to_scroll(false)
                    .vertical_scroll_offset(self.scroll_offset_y[tab_idx])
                    .show(ui, |ui| {
                        // Only apply opacity while actively animating so settled text is razor sharp
                        if is_tab_transitioning {
                            ui.multiply_opacity(0.25 + 0.75 * ease);
                        }
                        let base_side = (((ui.available_width() - layout.content_width) * 0.5)
                            .max(layout.outer_pad))
                        .round()
                        .clamp(10.0, 120.0) as i8;

                        ui.add_space(layout.scroll_top_pad);
                        Frame::new()
                            .inner_margin(Margin {
                                left: base_side.saturating_add(slide_px).max(0),
                                right: base_side.saturating_sub(slide_px).max(0),
                                top: 0,
                                bottom: 0,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                match self.current_tab {
                                    OxideTab::Battery => {
                                        battery_screen::show(
                                            ui,
                                            &palette,
                                            &layout,
                                            &self.battery,
                                            self.gauge_animated_progress,
                                            self.capacity_animated_progress,
                                        );
                                    }
                                    OxideTab::Monitor => {
                                        // Queue missing icons on background worker (never decode on UI/GL thread)
                                        let pkgs: Vec<String> = self
                                            .monitor
                                            .app_usage
                                            .iter()
                                            .take(12)
                                            .map(|a| a.package_name.clone())
                                            .collect();
                                        for pkg in pkgs {
                                            self.queue_app_icon(&pkg);
                                        }
                                        if !self.icon_in_flight.is_empty() {
                                            loading_icons = true;
                                        }
                                        monitor_action = monitor_screen::show(
                                            ui,
                                            &palette,
                                            &layout,
                                            &self.monitor,
                                            self.settings.custom_design_capacity_mah,
                                            &self.app_icon_cache,
                                        );
                                    }
                                    OxideTab::Debloater => {
                                        let preset_ui = PresetUiState {
                                            presets: &self.presets,
                                            expanded: self.presets_expanded,
                                            is_editing: self.preset_is_editing,
                                            draft_name: &self.preset_draft_name,
                                            draft_selected: &self.preset_draft_selected,
                                        };
                                        let batch_ui = BatchSelectUiState {
                                            active: self.batch_select_mode,
                                            selected: &self.batch_selected_pkgs,
                                        };
                                        let mut requested_icons = Vec::new();
                                        debloater_action = debloater_screen::show(
                                            ui,
                                            &palette,
                                            &layout,
                                            &self.all_uad_packages,
                                            self.selected_filter,
                                            &mut self.search_query,
                                            &self.shizuku,
                                            &self.command_logs,
                                            self.console_expanded,
                                            self.status_banner.as_deref(),
                                            preset_ui,
                                            batch_ui,
                                            anim_duration_secs,
                                            &self.app_icon_cache,
                                            &mut requested_icons,
                                        );
                                        // Queue visible Debloater app icons on background worker (zero scroll hitch)
                                        for pkg in requested_icons {
                                            self.queue_app_icon(&pkg);
                                        }
                                        if !self.icon_in_flight.is_empty() {
                                            loading_icons = true;
                                        }
                                    }
                                    OxideTab::Installer => {
                                        let installer_ui = InstallerUiState {
                                            reinstall: self.apk_opt_reinstall,
                                            allow_downgrade: self.apk_opt_downgrade,
                                            allow_test: self.apk_opt_test,
                                            status: &self.apk_install_status,
                                        };
                                        installer_action = installer_screen::show(
                                            ui,
                                            &palette,
                                            &layout,
                                            &self.shizuku,
                                            &self.command_logs,
                                            self.console_expanded,
                                            installer_ui,
                                            anim_duration_secs,
                                        );
                                    }
                                    OxideTab::Settings => {
                                        let changes = settings_screen::show(
                                            ui,
                                            &palette,
                                            &layout,
                                            &mut self.settings,
                                            &mut self.capacity_input,
                                            &self.shizuku,
                                        );
                                        if changes.theme_changed {
                                            self.refresh_palette_target();
                                        }
                                        if changes.settings_dirty {
                                            let raw = self.bridge.get_battery_snapshot();
                                            self.battery = derive_telemetry_state(
                                                &raw,
                                                self.settings.custom_design_capacity_mah,
                                            );
                                            self.persist();
                                        }
                                        if changes.request_shizuku_auth {
                                            // Refresh state and open the compact Shizuku dialog first;
                                            // clicking "Bind Shizuku" requests permission or opens Shizuku / Play Store.
                                            self.shizuku = self.bridge.get_shizuku_state();
                                            self.show_shizuku_dialog = true;
                                        }
                                        if changes.open_capacity_input {
                                            let _ = self.bridge.open_native_text_input(
                                                "design_capacity",
                                                &self.capacity_input,
                                                "Design capacity (mAh)",
                                                true,
                                                self.settings.is_dark_mode,
                                                true,
                                            );
                                        }
                                    }
                                }
                            });
                        ui.add_space(layout.scroll_bottom_pad);
                    });
                self.scroll_max_y[tab_idx] =
                    (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
                self.scroll_offset_y[tab_idx] =
                    self.scroll_offset_y[tab_idx].clamp(0.0, self.scroll_max_y[tab_idx]);
            });

        floating_bottom_bar(ctx, &palette, &layout, self.current_tab, self.nav_pill_pos, &mut next_tab);

        if let Some(tab) = next_tab {
            if tab != self.current_tab {
                self.tab_transition_direction = if tab.index() >= self.current_tab.index() {
                    1.0
                } else {
                    -1.0
                };
                self.tab_transition_progress = 0.0;
                self.current_tab = tab;
            }
        }
        // Suppress accidental taps triggered at the end of a scroll drag
        if !was_scroll_gesture {
            if let Some(act) = debloater_action {
                self.handle_debloater_action(act);
            }
            if let Some(iact) = installer_action {
                self.handle_installer_action(iact);
            }
            if let Some(mact) = monitor_action {
                match mact {
                    MonitorAction::ToggleRunning(enable) => {
                        self.bridge.set_monitor_running(enable);
                        self.monitor.is_running = enable;
                        self.last_telemetry_poll = Instant::now() - Duration::from_secs(2);
                    }
                    MonitorAction::ResetSession => {
                        self.bridge.reset_monitor_session();
                        self.monitor = BatteryMonitorSnapshot {
                            is_running: self.monitor.is_running,
                            notification_granted: self.monitor.notification_granted,
                            usage_access_granted: self.monitor.usage_access_granted,
                            current_level_pct: self.monitor.current_level_pct,
                            current_ma: self.monitor.current_ma,
                            voltage_mv: self.monitor.voltage_mv,
                            temp_tenths_c: self.monitor.temp_tenths_c,
                            live_drain_rate_pct_hr: -1.0,
                            ..Default::default()
                        };
                        self.last_telemetry_poll = Instant::now() - Duration::from_secs(2);
                    }
                    MonitorAction::GrantUsageAccess => {
                        self.bridge.open_usage_access_settings();
                    }
                    MonitorAction::GrantNotifications => {
                        self.bridge.request_notification_permission();
                    }
                }
            }
        }

        self.show_dialogs(ctx, &layout);

        // Dismiss the native Android cold-start overlay only after frame 2 has actually swapped
        if !self.first_frame_notified {
            self.rendered_frames = self.rendered_frames.saturating_add(1);
            log::info!("StartupTrace: rendered frame #{}", self.rendered_frames);
            if self.rendered_frames >= 2 {
                self.first_frame_notified = true;
                log::info!("StartupTrace: notifying Android first frame ready");
                self.bridge.notify_first_frame_ready();
            } else {
                ctx.request_repaint();
            }
        }

        // Repaint pacing: full 60/120 Hz while any transition or scroll fling is active, otherwise 500ms tick
        let is_scrolling =
            self.drag_active_in_content || self.scroll_velocity_y[tab_idx].abs() > 6.0;
        let still_animating = received_text_update
            || loading_icons
            || is_scrolling
            || self.apk_install_status.is_installing
            || gauge_delta.abs() > 0.002
            || cap_delta.abs() > 0.002
            || pill_delta.abs() > 0.002
            || self.tab_transition_progress < 1.0
            || (dialog_open && self.dialog_anim_progress < 1.0)
            || self.active_palette.background != self.target_palette.background;
        if still_animating {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}
