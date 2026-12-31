use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OxideTab {
    Battery,
    Monitor,
    Debloater,
    Installer,
    Settings,
}

impl OxideTab {
    pub const ALL: [OxideTab; 5] = [
        OxideTab::Battery,
        OxideTab::Monitor,
        OxideTab::Debloater,
        OxideTab::Installer,
        OxideTab::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OxideTab::Battery => "Battery",
            OxideTab::Monitor => "Monitor",
            OxideTab::Debloater => "Debloater",
            OxideTab::Installer => "Installer",
            OxideTab::Settings => "Settings",
        }
    }

    pub fn index(self) -> usize {
        match self {
            OxideTab::Battery => 0,
            OxideTab::Monitor => 1,
            OxideTab::Debloater => 2,
            OxideTab::Installer => 3,
            OxideTab::Settings => 4,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => OxideTab::Monitor,
            2 => OxideTab::Debloater,
            3 => OxideTab::Installer,
            4 => OxideTab::Settings,
            _ => OxideTab::Battery,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShizukuStatus {
    Granted,
    PermissionRequired,
    NotRunning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShizukuConnectionState {
    pub status: ShizukuStatus,
    pub version: i32,
    pub uid: i32,
    pub mode_badge_label: String,
    pub detail_message: String,
}

impl Default for ShizukuConnectionState {
    fn default() -> Self {
        Self {
            status: ShizukuStatus::NotRunning,
            version: 13,
            uid: -1,
            mode_badge_label: "Rootless".to_string(),
            detail_message: "Running in transparent rootless mode. Start Shizuku for privileged user-0 package operations.".to_string(),
        }
    }
}

/// Raw battery readings supplied by the thin Android `BatteryManager` bridge (or desktop mock).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawBatterySnapshot {
    pub level_percent: i32,
    pub is_charging: bool,
    pub is_full: bool,
    /// One of: "ac", "usb", "wireless", "none"
    pub plugged: String,
    pub voltage_mv: i32,
    pub current_now_ua: i32,
    pub current_avg_ua: i32,
    pub temp_tenths_c: i32,
    pub technology: String,
    pub health_code: i32,
    pub charge_counter_uah: i32,
    pub cycle_count: i32,
    pub detected_design_mah: i32,
    pub system_time_to_full_ms: i64,
    pub sdk_int: i32,
}

impl Default for RawBatterySnapshot {
    fn default() -> Self {
        Self {
            level_percent: 78,
            is_charging: true,
            is_full: false,
            plugged: "ac".to_string(),
            voltage_mv: 4450,
            current_now_ua: 4_492_000,
            current_avg_ua: 4_409_000,
            temp_tenths_c: 360,
            technology: "Li-ion".to_string(),
            health_code: 2, // BATTERY_HEALTH_GOOD
            charge_counter_uah: 3_898_000,
            cycle_count: 530,
            detected_design_mah: 5000,
            system_time_to_full_ms: -1,
            sdk_int: 34,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatteryTelemetryState {
    pub level_percent: i32,
    pub is_charging: bool,
    pub status_label: String,
    pub header_status_text: String,
    pub charger_type_badge: String,
    pub time_estimate_text: String,
    pub wattage: f32,
    pub current_ma: i32,
    pub average_current_ma: i32,
    pub voltage_v: f32,
    pub temperature_celsius: f32,
    pub temperature_fahrenheit: f32,
    pub technology: String,
    pub health_status_text: String,
    pub health_percentage: i32,
    pub health_badge_text: String,
    pub design_capacity_mah: i32,
    pub estimated_actual_mah: i32,
    pub wear_level_percent: i32,
    pub charge_cycles: i32,
    pub cycle_source: String,
    pub charge_counter_mah: i32,
    pub cathode_lattice_strain: f32,
    pub recommended_thermal_max_ma: i32,
    pub battery_tip_title: String,
    pub battery_tip_body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UadRemovalTier {
    Recommended,
    Advanced,
    Expert,
}

impl UadRemovalTier {
    pub fn label(self) -> &'static str {
        match self {
            UadRemovalTier::Recommended => "Recommended",
            UadRemovalTier::Advanced => "Advanced",
            UadRemovalTier::Expert => "Expert",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UadFilterCategory {
    All,
    Uninstalled,
    Installed,
    Recommended,
    GoogleAosp,
    OemTelemetry,
}

impl UadFilterCategory {
    pub fn label(self) -> &'static str {
        match self {
            UadFilterCategory::All => "All UAD Packages",
            UadFilterCategory::Uninstalled => "Uninstalled • Restore",
            UadFilterCategory::Installed => "Active Installed",
            UadFilterCategory::Recommended => "Recommended Safe",
            UadFilterCategory::GoogleAosp => "Google & AOSP",
            UadFilterCategory::OemTelemetry => "OEM & Telemetry",
        }
    }

    pub const GRID_ROWS: [[UadFilterCategory; 2]; 3] = [
        [UadFilterCategory::All, UadFilterCategory::Uninstalled],
        [UadFilterCategory::Installed, UadFilterCategory::Recommended],
        [UadFilterCategory::GoogleAosp, UadFilterCategory::OemTelemetry],
    ];
}

#[derive(Debug, Clone)]
pub struct UadAppItem {
    pub package_name: String,
    pub app_name: String,
    pub uad_source_list: String,
    pub removal_tier: UadRemovalTier,
    pub description: String,
    pub is_installed: bool,
    pub is_present_on_device: bool,
    pub estimated_drain_mah_per_day: i32,
}

/// Package record returned by the thin Android `PackageManager` bridge.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevicePackageRecord {
    pub package_name: String,
    pub label: String,
    pub is_system: bool,
    pub is_installed_for_user: bool,
    pub is_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellExecutionResult {
    pub command: String,
    pub is_success: bool,
    pub output: String,
    pub bridge_used: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone)]
pub struct TransparentCommandLog {
    pub id: u64,
    pub timestamp: String,
    pub command: String,
    pub package_name: String,
    pub action_type: String,
    pub output: String,
    pub is_success: bool,
    pub execution_bridge: String,
    pub duration_ms: u64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettingsState {
    pub is_dark_mode: bool,
    #[serde(default = "default_true")]
    pub follow_system_theme: bool,
    pub custom_design_capacity_mah: i32,
    pub confirm_before_uninstall: bool,
}

impl Default for AppSettingsState {
    fn default() -> Self {
        Self {
            is_dark_mode: true,
            follow_system_theme: true,
            custom_design_capacity_mah: 5000,
            confirm_before_uninstall: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SafeInsets {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NativeTextInputUpdate {
    pub field: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebloatPreset {
    pub id: u64,
    pub name: String,
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DrainSample {
    pub timestamp_ms: i64,
    pub level_pct: f32,
    pub current_ma: i32,
    pub is_screen_on: bool,
    pub is_charging: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppBatteryUsage {
    pub package_name: String,
    pub app_name: String,
    pub foreground_ms: i64,
    pub share_pct: f32,
    pub estimated_mah: f32,
    pub estimated_pct: f32,
}

fn default_unavailable_rate() -> f32 {
    -1.0
}

/// Live FKM-style Battery Monitor session state supplied by `BatteryMonitorService` (or desktop mock).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatteryMonitorSnapshot {
    pub is_running: bool,
    pub notification_granted: bool,
    pub usage_access_granted: bool,
    pub is_screen_on: bool,
    pub is_idle_doze: bool,
    pub is_charging: bool,
    pub current_level_pct: i32,
    pub current_ma: i32,
    pub voltage_mv: i32,
    pub temp_tenths_c: i32,
    pub started_at_ms: i64,
    pub total_elapsed_secs: i64,
    pub active_secs: i64,
    pub active_drain_pct: f32,
    pub active_drain_mah: f32,
    pub screen_off_secs: i64,
    pub screen_off_drain_pct: f32,
    pub screen_off_drain_mah: f32,
    pub idle_secs: i64,
    pub idle_drain_pct: f32,
    pub idle_drain_mah: f32,
    pub total_drain_pct: f32,
    pub total_drain_mah: f32,
    #[serde(default = "default_unavailable_rate")]
    pub live_drain_rate_pct_hr: f32,
    pub samples: Vec<DrainSample>,
    pub app_usage: Vec<AppBatteryUsage>,
}

impl BatteryMonitorSnapshot {
    pub fn rate_per_hour(drain_pct: f32, secs: i64) -> f32 {
        if secs < 15 || !drain_pct.is_finite() || drain_pct <= 0.0 {
            0.0
        } else {
            let rate = drain_pct / (secs as f32 / 3600.0);
            if rate.is_finite() {
                rate.clamp(0.0, 120.0)
            } else {
                0.0
            }
        }
    }

    /// Formats a drain rate as `x.x%/h`, never outputting `NaN`, `Infinity`, or `-0.0%/h`.
    pub fn format_pct_per_hour(rate: f32) -> String {
        let clean = if !rate.is_finite() || rate < 0.05 {
            0.0
        } else {
            rate.clamp(0.0, 120.0)
        };
        format!("{clean:.1}%/h")
    }

    pub fn active_rate_pct_hr(&self) -> f32 {
        Self::rate_per_hour(self.active_drain_pct, self.active_secs)
    }

    pub fn screen_off_rate_pct_hr(&self) -> f32 {
        Self::rate_per_hour(self.screen_off_drain_pct, self.screen_off_secs)
    }

    pub fn idle_rate_pct_hr(&self) -> f32 {
        Self::rate_per_hour(self.idle_drain_pct, self.idle_secs)
    }

    pub fn combined_rate_pct_hr(&self) -> f32 {
        Self::rate_per_hour(self.total_drain_pct, self.active_secs + self.screen_off_secs)
    }

    pub fn deep_sleep_ratio_pct(&self) -> f32 {
        if self.screen_off_secs <= 0 {
            0.0
        } else {
            ((self.idle_secs as f32 / self.screen_off_secs as f32) * 100.0).clamp(0.0, 100.0)
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApkInstallStatus {
    pub is_installing: bool,
    /// One of: "idle", "picking", "installing", "success", "error"
    pub state: String,
    pub progress: f32,
    pub message: String,
    pub output: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedState {
    pub settings: AppSettingsState,
    pub uninstalled_packages: Vec<String>,
    pub restored_packages: Vec<String>,
    #[serde(default)]
    pub presets: Vec<DebloatPreset>,
}
