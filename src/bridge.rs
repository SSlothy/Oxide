//! Platform bridge separating the pure Rust UI/engine from the minimal Android
//! `GameActivity` Kotlin bridge (`BatteryManager`, `PackageManager`, `Shizuku`).

use std::path::PathBuf;

#[cfg(not(target_os = "android"))]
use crate::models::{AppBatteryUsage, DrainSample, ShizukuStatus};
use crate::models::{
    ApkInstallStatus, BatteryMonitorSnapshot, DevicePackageRecord, NativeTextInputUpdate,
    RawBatterySnapshot, SafeInsets, ShellExecutionResult, ShizukuConnectionState,
};

pub trait PlatformBridge: Send + Sync {
    fn get_battery_snapshot(&self) -> RawBatterySnapshot;
    fn get_shizuku_state(&self) -> ShizukuConnectionState;
    fn get_device_packages(&self) -> Vec<DevicePackageRecord>;
    fn get_files_dir(&self) -> PathBuf;
    fn get_safe_insets(&self) -> SafeInsets;
    /// Returns `Some(0xRRGGBB)` on Android 12+ if Monet dynamic color is available.
    fn get_dynamic_accent_rgb(&self) -> Option<u32>;
    /// Returns `Some((dark_accent_rgb, light_accent_rgb))` on Android 12+ for full Material You theming.
    fn get_dynamic_palette_rgb(&self) -> Option<(u32, u32)> {
        self.get_dynamic_accent_rgb().map(|c| (c, c))
    }
    /// Returns the Android system night mode state (true = dark, false = light).
    fn is_system_dark_mode(&self) -> bool {
        true
    }
    /// Returns raw 128x128 HD RGBA pixels for an installed Android app icon (None on desktop or unavailable).
    fn get_app_icon_rgba(&self, _package_name: &str) -> Option<(usize, usize, Vec<u8>)> {
        None
    }
    fn request_shizuku_permission(&self) -> bool;
    fn execute_shell_command(&self, command: &str) -> ShellExecutionResult;
    fn apply_system_ui(&self, dark_mode: bool);
    fn get_display_refresh_rate_hz(&self) -> f32 {
        60.0
    }
    fn notify_first_frame_ready(&self);
    /// Opens a native Android soft-keyboard EditText bar (no-op on desktop where egui handles IME).
    fn open_native_text_input(
        &self,
        _field_id: &str,
        _initial: &str,
        _hint: &str,
        _is_numeric: bool,
        _dark_mode: bool,
        _pitch_black: bool,
    ) -> bool {
        false
    }
    fn poll_native_text_input(&self) -> Option<NativeTextInputUpdate> {
        None
    }
    fn get_monitor_snapshot(&self) -> BatteryMonitorSnapshot;
    fn set_monitor_running(&self, enable: bool);
    fn reset_monitor_session(&self);
    fn open_usage_access_settings(&self);
    fn request_notification_permission(&self);
    fn export_presets_json(&self, json_content: &str) -> Result<String, String>;
    fn start_import_presets(&self);
    fn poll_imported_presets_json(&self) -> Option<String> {
        None
    }
    fn poll_preset_io_status(&self) -> Option<String> {
        None
    }
    fn start_apk_install(&self, _reinstall: bool, _allow_downgrade: bool, _allow_test: bool);
    fn poll_apk_install_status(&self) -> Option<ApkInstallStatus> {
        None
    }
}

// ---------------------------------------------------------------------------
// Desktop / preview mock bridge (lets you run `cargo run` with zero Android SDK)
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "android"))]
pub struct DesktopMockBridge {
    state_dir: PathBuf,
    mock_apk_notice_pending: std::sync::atomic::AtomicBool,
}

#[cfg(not(target_os = "android"))]
impl DesktopMockBridge {
    pub fn new() -> Self {
        let dir = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".oxide-state");
        Self {
            state_dir: dir,
            mock_apk_notice_pending: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

#[cfg(not(target_os = "android"))]
impl Default for DesktopMockBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "android"))]
impl PlatformBridge for DesktopMockBridge {
    fn get_battery_snapshot(&self) -> RawBatterySnapshot {
        RawBatterySnapshot::default()
    }

    fn get_shizuku_state(&self) -> ShizukuConnectionState {
        ShizukuConnectionState {
            status: ShizukuStatus::NotRunning,
            version: 13,
            uid: -1,
            mode_badge_label: "Rootless".to_string(),
            detail_message: "Desktop preview mode (no Android Shizuku binder). Actions execute transparently in simulated rootless state.".to_string(),
        }
    }

    fn get_device_packages(&self) -> Vec<DevicePackageRecord> {
        Vec::new()
    }

    fn get_files_dir(&self) -> PathBuf {
        self.state_dir.clone()
    }

    fn get_safe_insets(&self) -> SafeInsets {
        SafeInsets::default()
    }

    fn get_dynamic_accent_rgb(&self) -> Option<u32> {
        Some(0xA8C7FA)
    }

    fn get_dynamic_palette_rgb(&self) -> Option<(u32, u32)> {
        Some((0xA8C7FA, 0x1B6EF3))
    }

    fn request_shizuku_permission(&self) -> bool {
        false
    }

    fn execute_shell_command(&self, command: &str) -> ShellExecutionResult {
        ShellExecutionResult {
            command: command.to_string(),
            is_success: true,
            output: "[Simulated Desktop Preview] Command validated & recorded in local registry.".to_string(),
            bridge_used: "Rootless Preview".to_string(),
            duration_ms: 14,
        }
    }

    fn apply_system_ui(&self, _dark_mode: bool) {}

    fn get_display_refresh_rate_hz(&self) -> f32 {
        60.0
    }

    fn notify_first_frame_ready(&self) {}

    fn get_monitor_snapshot(&self) -> BatteryMonitorSnapshot {
        let mut samples = Vec::new();
        for i in 0..16 {
            let screen_on = i % 3 != 1;
            samples.push(DrainSample {
                timestamp_ms: i * 600_000,
                level_pct: 92.0 - (i as f32 * if screen_on { 1.3 } else { 0.3 }),
                current_ma: if screen_on { 460 } else { 62 },
                is_screen_on: screen_on,
                is_charging: false,
            });
        }
        BatteryMonitorSnapshot {
            is_running: true,
            notification_granted: true,
            usage_access_granted: true,
            is_screen_on: true,
            is_idle_doze: false,
            is_charging: false,
            current_level_pct: 72,
            current_ma: 485,
            voltage_mv: 4100,
            temp_tenths_c: 310,
            started_at_ms: 1,
            total_elapsed_secs: 16_200,
            active_secs: 5_040,
            active_drain_pct: 11.4,
            active_drain_mah: 570.0,
            screen_off_secs: 11_160,
            screen_off_drain_pct: 3.6,
            screen_off_drain_mah: 180.0,
            idle_secs: 8_940,
            idle_drain_pct: 1.5,
            idle_drain_mah: 75.0,
            total_drain_pct: 15.0,
            total_drain_mah: 750.0,
            live_drain_rate_pct_hr: 9.7,
            samples,
            app_usage: vec![
                AppBatteryUsage {
                    package_name: "com.android.chrome".to_string(),
                    app_name: "Chrome".to_string(),
                    foreground_ms: 2_280_000,
                    share_pct: 45.2,
                    estimated_mah: 257.6,
                    estimated_pct: 5.15,
                },
                AppBatteryUsage {
                    package_name: "com.google.android.youtube".to_string(),
                    app_name: "YouTube".to_string(),
                    foreground_ms: 1_560_000,
                    share_pct: 31.0,
                    estimated_mah: 176.7,
                    estimated_pct: 3.53,
                },
                AppBatteryUsage {
                    package_name: "com.oxide.debloater".to_string(),
                    app_name: "Oxide".to_string(),
                    foreground_ms: 660_000,
                    share_pct: 13.1,
                    estimated_mah: 74.7,
                    estimated_pct: 1.49,
                },
            ],
        }
    }

    fn set_monitor_running(&self, _enable: bool) {}
    fn reset_monitor_session(&self) {}
    fn open_usage_access_settings(&self) {}
    fn request_notification_permission(&self) {}

    fn export_presets_json(&self, json_content: &str) -> Result<String, String> {
        let path = self.state_dir.join("oxide-presets.json");
        std::fs::create_dir_all(&self.state_dir).map_err(|e| e.to_string())?;
        std::fs::write(&path, json_content).map_err(|e| e.to_string())?;
        Ok(format!("Exported presets to {}", path.display()))
    }

    fn start_import_presets(&self) {}

    fn poll_imported_presets_json(&self) -> Option<String> {
        None
    }

    fn start_apk_install(&self, _reinstall: bool, _allow_downgrade: bool, _allow_test: bool) {
        self.mock_apk_notice_pending
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    fn poll_apk_install_status(&self) -> Option<ApkInstallStatus> {
        if !self
            .mock_apk_notice_pending
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            return None;
        }
        Some(ApkInstallStatus {
            is_installing: false,
            state: "error".to_string(),
            progress: 0.0,
            message: "Desktop preview mode: connect an Android device with Shizuku to install APKs.".to_string(),
            output: "[Simulated Desktop Preview] Shizuku pm install-create/write/commit requires Android.".to_string(),
            files: Vec::new(),
            elapsed_ms: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// Android JNI bridge calling the thin `OxideActivity` (GameActivity) methods
// ---------------------------------------------------------------------------

#[cfg(target_os = "android")]
pub struct AndroidJniBridge {
    vm: jni::JavaVM,
    activity: jni::objects::GlobalRef,
}

#[cfg(target_os = "android")]
impl AndroidJniBridge {
    /// Creates a bridge holding a `GlobalRef` to the running `OxideActivity`.
    ///
    /// # Safety
    /// Must be called from `android_main` with the active `AndroidApp` provided by `android-activity`.
    pub unsafe fn from_android_app(
        app: &winit::platform::android::activity::AndroidApp,
    ) -> Result<Self, jni::errors::Error> {
        let vm = jni::JavaVM::from_raw(app.vm_as_ptr().cast())?;
        let global_ref = {
            let env = vm.attach_current_thread()?;
            let activity_obj = jni::objects::JObject::from_raw(app.activity_as_ptr().cast());
            env.new_global_ref(activity_obj)?
        };
        Ok(Self {
            vm,
            activity: global_ref,
        })
    }

    fn call_string_method(&self, method: &str) -> Option<String> {
        let mut env = self.vm.attach_current_thread().ok()?;
        let out = env.with_local_frame(16, |env| -> jni::errors::Result<Option<String>> {
            let obj = env
                .call_method(&self.activity, method, "()Ljava/lang/String;", &[])?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let jstr = jni::objects::JString::from(obj);
            let s = String::from(env.get_string(&jstr)?);
            Ok(Some(s))
        });
        match out {
            Ok(val) => val,
            Err(e) => {
                log::warn!("JNI call {method} failed: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                None
            }
        }
    }

    fn call_string_method_with_arg(&self, method: &str, arg: &str) -> Option<String> {
        let mut env = self.vm.attach_current_thread().ok()?;
        let out = env.with_local_frame(16, |env| -> jni::errors::Result<Option<String>> {
            let jarg = env.new_string(arg)?;
            let obj = env
                .call_method(
                    &self.activity,
                    method,
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[jni::objects::JValue::Object(&jarg)],
                )?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let jstr = jni::objects::JString::from(obj);
            let s = String::from(env.get_string(&jstr)?);
            Ok(Some(s))
        });
        match out {
            Ok(val) => val,
            Err(e) => {
                log::warn!("JNI call {method} failed: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                None
            }
        }
    }

    fn call_void_method(&self, method: &str, sig: &str, args: &[jni::objects::JValue<'_, '_>]) {
        let mut env = match self.vm.attach_current_thread() {
            Ok(e) => e,
            Err(_) => return,
        };
        let res = env.with_local_frame(8, |env| -> jni::errors::Result<()> {
            let _ = env.call_method(&self.activity, method, sig, args)?;
            Ok(())
        });
        if let Err(e) = res {
            log::warn!("JNI void call {method} failed: {e}");
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
        }
    }
}

#[cfg(target_os = "android")]
impl PlatformBridge for AndroidJniBridge {
    fn get_battery_snapshot(&self) -> RawBatterySnapshot {
        self.call_string_method("getBatterySnapshotJson")
            .and_then(|json| serde_json::from_str::<RawBatterySnapshot>(&json).ok())
            .unwrap_or_default()
    }

    fn get_shizuku_state(&self) -> ShizukuConnectionState {
        self.call_string_method("getShizukuStateJson")
            .and_then(|json| serde_json::from_str::<ShizukuConnectionState>(&json).ok())
            .unwrap_or_default()
    }

    fn get_device_packages(&self) -> Vec<DevicePackageRecord> {
        self.call_string_method("getDevicePackagesJson")
            .and_then(|json| serde_json::from_str::<Vec<DevicePackageRecord>>(&json).ok())
            .unwrap_or_default()
    }

    fn get_files_dir(&self) -> PathBuf {
        self.call_string_method("getFilesDirPath")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp/oxide"))
    }

    fn get_safe_insets(&self) -> SafeInsets {
        self.call_string_method("getSystemInsetsJson")
            .and_then(|json| serde_json::from_str::<SafeInsets>(&json).ok())
            .unwrap_or_default()
    }

    fn get_dynamic_accent_rgb(&self) -> Option<u32> {
        let mut env = self.vm.attach_current_thread().ok()?;
        let res = env.with_local_frame(8, |env| -> jni::errors::Result<i32> {
            env.call_method(&self.activity, "getDynamicAccentHex", "()I", &[])?
                .i()
        });
        match res {
            Ok(rgb) if rgb > 0 => Some(rgb as u32),
            Ok(_) => None,
            Err(e) => {
                log::warn!("JNI getDynamicAccentHex failed: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                None
            }
        }
    }

    fn get_dynamic_palette_rgb(&self) -> Option<(u32, u32)> {
        if let Some(json) = self.call_string_method("getDynamicPaletteJson") {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) {
                let dark = v.get("dark_accent").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                let light = v.get("light_accent").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                if dark > 0 && light > 0 {
                    return Some((dark, light));
                }
            }
        }
        self.get_dynamic_accent_rgb().map(|c| (c, c))
    }

    fn is_system_dark_mode(&self) -> bool {
        let mut env = match self.vm.attach_current_thread() {
            Ok(e) => e,
            Err(_) => return true,
        };
        let res = env.with_local_frame(8, |env| -> jni::errors::Result<bool> {
            env.call_method(&self.activity, "isSystemDarkMode", "()Z", &[])?
                .z()
        });
        match res {
            Ok(v) => v,
            Err(e) => {
                log::warn!("JNI isSystemDarkMode failed: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                true
            }
        }
    }

    fn get_app_icon_rgba(&self, package_name: &str) -> Option<(usize, usize, Vec<u8>)> {
        let mut env = self.vm.attach_current_thread().ok()?;
        let out = env.with_local_frame(8, |env| -> jni::errors::Result<Option<Vec<u8>>> {
            let jpkg = env.new_string(package_name)?;
            let obj = env
                .call_method(
                    &self.activity,
                    "getAppIconRgba",
                    "(Ljava/lang/String;)[B",
                    &[jni::objects::JValue::Object(&jpkg)],
                )?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let jarr = jni::objects::JByteArray::from(obj);
            let bytes = env.convert_byte_array(jarr)?;
            Ok(Some(bytes))
        });
        match out {
            Ok(Some(bytes)) if bytes.len() == 128 * 128 * 4 => Some((128, 128, bytes)),
            Ok(_) => None,
            Err(e) => {
                log::warn!("JNI getAppIconRgba failed for {package_name}: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                None
            }
        }
    }

    fn request_shizuku_permission(&self) -> bool {
        let mut env = match self.vm.attach_current_thread() {
            Ok(e) => e,
            Err(_) => return false,
        };
        let res = env.with_local_frame(8, |env| -> jni::errors::Result<bool> {
            env.call_method(&self.activity, "requestShizukuPermission", "()Z", &[])?
                .z()
        });
        match res {
            Ok(v) => v,
            Err(e) => {
                log::warn!("JNI requestShizukuPermission failed: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                false
            }
        }
    }

    fn execute_shell_command(&self, command: &str) -> ShellExecutionResult {
        self.call_string_method_with_arg("executeShellCommandJson", command)
            .and_then(|json| serde_json::from_str::<ShellExecutionResult>(&json).ok())
            .unwrap_or_else(|| ShellExecutionResult {
                command: command.to_string(),
                is_success: false,
                output: "JNI bridge failed to execute shell command.".to_string(),
                bridge_used: "JNI Error".to_string(),
                duration_ms: 0,
            })
    }

    fn apply_system_ui(&self, dark_mode: bool) {
        self.call_void_method(
            "applySystemUi",
            "(Z)V",
            &[jni::objects::JValue::Bool(if dark_mode { 1 } else { 0 })],
        );
    }

    fn get_display_refresh_rate_hz(&self) -> f32 {
        let mut env = match self.vm.attach_current_thread() {
            Ok(e) => e,
            Err(_) => return 60.0,
        };
        let res = env.with_local_frame(8, |env| -> jni::errors::Result<f32> {
            env.call_method(&self.activity, "getActiveDisplayRefreshRate", "()F", &[])?
                .f()
        });
        match res {
            Ok(hz) if hz.is_finite() && hz > 1.0 => hz.clamp(30.0, 240.0),
            Ok(_) => 60.0,
            Err(e) => {
                log::warn!("JNI getActiveDisplayRefreshRate failed: {e}");
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                60.0
            }
        }
    }

    fn notify_first_frame_ready(&self) {
        self.call_void_method("onFirstFrameRendered", "()V", &[]);
    }

    fn open_native_text_input(
        &self,
        field_id: &str,
        initial: &str,
        hint: &str,
        is_numeric: bool,
        dark_mode: bool,
        pitch_black: bool,
    ) -> bool {
        let mut env = match self.vm.attach_current_thread() {
            Ok(e) => e,
            Err(_) => return false,
        };
        let res = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
            let j_field = env.new_string(field_id)?;
            let j_init = env.new_string(initial)?;
            let j_hint = env.new_string(hint)?;
            let _ = env.call_method(
                &self.activity,
                "openNativeTextInput",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZ)V",
                &[
                    jni::objects::JValue::Object(&j_field),
                    jni::objects::JValue::Object(&j_init),
                    jni::objects::JValue::Object(&j_hint),
                    jni::objects::JValue::Bool(if is_numeric { 1 } else { 0 }),
                    jni::objects::JValue::Bool(if dark_mode { 1 } else { 0 }),
                    jni::objects::JValue::Bool(if pitch_black { 1 } else { 0 }),
                ],
            )?;
            Ok(())
        });
        if let Err(e) = res {
            log::warn!("JNI openNativeTextInput failed: {e}");
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            return false;
        }
        true
    }

    fn poll_native_text_input(&self) -> Option<NativeTextInputUpdate> {
        let json = self.call_string_method("pollNativeTextInput")?;
        if json.is_empty() {
            return None;
        }
        serde_json::from_str::<NativeTextInputUpdate>(&json).ok()
    }

    fn get_monitor_snapshot(&self) -> BatteryMonitorSnapshot {
        self.call_string_method("getMonitorSnapshotJson")
            .and_then(|json| serde_json::from_str::<BatteryMonitorSnapshot>(&json).ok())
            .unwrap_or_default()
    }

    fn set_monitor_running(&self, enable: bool) {
        self.call_void_method(
            "setMonitorRunning",
            "(Z)V",
            &[jni::objects::JValue::Bool(if enable { 1 } else { 0 })],
        );
    }

    fn reset_monitor_session(&self) {
        self.call_void_method("resetMonitorSession", "()V", &[]);
    }

    fn open_usage_access_settings(&self) {
        self.call_void_method("openUsageAccessSettings", "()V", &[]);
    }

    fn request_notification_permission(&self) {
        self.call_void_method("requestNotificationPermission", "()V", &[]);
    }

    fn export_presets_json(&self, json_content: &str) -> Result<String, String> {
        let mut env = self
            .vm
            .attach_current_thread()
            .map_err(|e| format!("JNI attach failed: {e}"))?;
        let res = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
            let jjson = env.new_string(json_content)?;
            let _ = env.call_method(
                &self.activity,
                "exportPresetsJson",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&jjson)],
            )?;
            Ok(())
        });
        if let Err(e) = res {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            return Err(format!("Export launch failed: {e}"));
        }
        Ok("Choose where to save oxide-presets.json...".to_string())
    }

    fn start_import_presets(&self) {
        self.call_void_method("importPresetsJson", "()V", &[]);
    }

    fn poll_imported_presets_json(&self) -> Option<String> {
        let s = self.call_string_method("pollPresetImportJson")?;
        if s.is_empty() { None } else { Some(s) }
    }

    fn poll_preset_io_status(&self) -> Option<String> {
        let s = self.call_string_method("pollPresetStatus")?;
        if s.is_empty() { None } else { Some(s) }
    }

    fn start_apk_install(&self, reinstall: bool, allow_downgrade: bool, allow_test: bool) {
        self.call_void_method(
            "startApkInstall",
            "(ZZZ)V",
            &[
                jni::objects::JValue::Bool(if reinstall { 1 } else { 0 }),
                jni::objects::JValue::Bool(if allow_downgrade { 1 } else { 0 }),
                jni::objects::JValue::Bool(if allow_test { 1 } else { 0 }),
            ],
        );
    }

    fn poll_apk_install_status(&self) -> Option<ApkInstallStatus> {
        let json = self.call_string_method("pollApkInstallStatus")?;
        if json.is_empty() {
            return None;
        }
        serde_json::from_str::<ApkInstallStatus>(&json).ok()
    }
}
