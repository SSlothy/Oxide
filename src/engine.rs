//! Pure Rust high-performance telemetry engine for Oxide.
//! Consolidates the original `rust_core/src/lib.rs` physics/math functions
//! and the battery telemetry derivation logic from `BatteryTelemetryRepository.kt`.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::{BatteryTelemetryState, RawBatterySnapshot};

const BATTERY_TIPS: [&str; 4] = [
    "Keeping charge levels between 20% and 80% reduces lithium-ion chemical stress significantly, extending total battery lifespan by up to 2x.",
    "High battery temperatures above 40°C accelerate SEI layer growth on the anode. Avoid heavy gaming while fast-charging.",
    "Debloating background telemetry daemons via UAD reduces deep-sleep wakelocks and lowers idle standby drain by up to 35%.",
    "Partial discharge cycles (e.g., 75% down to 35%) cause exponentially less cathode lattice strain than full 100% to 0% discharges.",
];

/// Electrochemical cathode lattice strain index (0.1 ..= 5.0).
pub fn calculate_cathode_strain(
    level_percent: i32,
    temp_celsius: f32,
    current_ma: f32,
    cycles: i32,
) -> f32 {
    let p = (level_percent as f32).clamp(0.0, 100.0);

    let voltage_factor = if p > 80.0 {
        1.0 + (p - 80.0) * 0.045
    } else if p < 20.0 {
        1.0 + (20.0 - p) * 0.025
    } else {
        0.35 + (p - 20.0) * 0.010
    };

    let temp_factor = if temp_celsius > 35.0 {
        1.0 + (temp_celsius - 35.0) * 0.080
    } else if temp_celsius < 15.0 {
        1.0 + (15.0 - temp_celsius) * 0.035
    } else {
        1.0
    };

    let c_rate_factor = 1.0 + (current_ma.abs() / 3000.0).clamp(0.0, 2.5) * 0.40;
    let cycle_wear = 1.0 + (cycles as f32 * 0.0008).clamp(0.0, 1.2);

    (voltage_factor * temp_factor * c_rate_factor * cycle_wear).clamp(0.1, 5.0)
}

/// Estimates remaining charge or discharge time in minutes.
pub fn estimate_time_remaining_minutes(
    percent: i32,
    current_ma: f32,
    is_charging: bool,
    design_mah: i32,
) -> i32 {
    let p = (percent as f32).clamp(1.0, 100.0);
    let cap = (design_mah as f32).max(1000.0);
    let ma = current_ma.abs();

    if is_charging {
        let remaining_mah = ((100.0 - p).max(2.0) / 100.0) * cap;
        let effective_current = ma.max(500.0);
        let minutes = ((remaining_mah / effective_current) * 60.0).round() as i32;
        minutes.clamp(5, 180)
    } else {
        let remaining_mah = (p.max(2.0) / 100.0) * cap;
        let effective_current = ma.max(250.0);
        let hours = remaining_mah / effective_current;
        let minutes = (hours * 60.0).round() as i32;
        minutes.clamp(10, 2400)
    }
}

/// Exponential Moving Average (EMA) filter for jitter-free 60/120 FPS metrics.
pub fn compute_smoothing(new_reading: f32, prev_average: f32, alpha: f32) -> f32 {
    let a = alpha.clamp(0.01, 1.0);
    (a * new_reading) + ((1.0 - a) * prev_average)
}

/// Thermal governor threshold: recommended max charging current in mA.
pub fn recommended_thermal_max_ma(temp_celsius: f32, default_max_ma: i32) -> i32 {
    if temp_celsius >= 42.0 {
        1200
    } else if temp_celsius >= 38.0 {
        2500
    } else if temp_celsius >= 35.0 {
        3500
    } else {
        default_max_ma
    }
}

/// Calculates daily estimated battery drain savings for uninstalled packages.
pub fn calculate_drain_from_package_count(uninstalled_count: i32, avg_drain_mah_per_pkg: i32) -> i32 {
    uninstalled_count.max(0) * avg_drain_mah_per_pkg.max(0)
}

fn parse_current_to_ma(raw_value: i32, fallback_ma: i32) -> i32 {
    let abs_val = raw_value.saturating_abs();
    if abs_val == 0 || raw_value == i32::MIN {
        fallback_ma
    } else if abs_val > 20_000 {
        (abs_val as f32 / 1000.0).round() as i32
    } else if (100..=20_000).contains(&abs_val) {
        abs_val
    } else {
        fallback_ma
    }
}

fn format_time_estimate(raw: &RawBatterySnapshot, percent: i32, design_mah: i32, current_ma: i32) -> String {
    if raw.sdk_int >= 28 && raw.is_charging && raw.system_time_to_full_ms > 60_000 {
        let total_min = (raw.system_time_to_full_ms / 60_000) as i32;
        return if total_min < 60 {
            format!("{total_min}m to full")
        } else {
            format!("{}h {}m to full", total_min / 60, total_min % 60)
        };
    }

    let minutes = estimate_time_remaining_minutes(percent, current_ma as f32, raw.is_charging, design_mah);
    if raw.is_charging {
        if minutes < 60 {
            format!("{minutes}m to full")
        } else {
            format!("{}h {}m to full", minutes / 60, minutes % 60)
        }
    } else {
        format!("{}h {}m remaining", minutes / 60, minutes % 60)
    }
}

/// Converts a raw Android `BatteryManager` snapshot into the full UI telemetry model.
pub fn derive_telemetry_state(
    raw: &RawBatterySnapshot,
    user_design_capacity_mah: i32,
) -> BatteryTelemetryState {
    let level_percent = raw.level_percent.clamp(1, 100);
    let is_charging = raw.is_charging || raw.is_full;

    let voltage_v = {
        let v = if raw.voltage_mv > 100 {
            raw.voltage_mv as f32 / 1000.0
        } else if raw.voltage_mv > 0 {
            raw.voltage_mv as f32
        } else {
            4.45
        };
        if !(3.0..=5.0).contains(&v) { 4.45 } else { v }
    };

    let current_ma = parse_current_to_ma(raw.current_now_ua, if is_charging { 4492 } else { 485 });
    let average_current_ma = parse_current_to_ma(raw.current_avg_ua, if is_charging { 4409 } else { 460 });
    let wattage = ((voltage_v * current_ma as f32) / 1000.0).clamp(0.5, 120.0);

    let temp_c = if (100..=650).contains(&raw.temp_tenths_c) {
        raw.temp_tenths_c as f32 / 10.0
    } else {
        36.0
    };
    let temp_f = (temp_c * 9.0 / 5.0) + 32.0;

    let technology = if raw.technology.trim().is_empty() {
        "Li-ion".to_string()
    } else {
        raw.technology.clone()
    };

    let health_status_text = match raw.health_code {
        2 => "Good (Healthy)",
        3 => "Overheat Warning",
        4 => "Degraded (Replace)",
        5 => "Over-Voltage",
        7 => "Cold Temperature",
        _ => "Good (Healthy)",
    }
    .to_string();

    let charge_cycles = if raw.cycle_count > 0 { raw.cycle_count } else { 530 };
    let cycle_source = if raw.sdk_int >= 34 {
        "Hardware (Android 14+)"
    } else {
        "Kernel / BMS Telemetry"
    }
    .to_string();

    let design_capacity_mah = if user_design_capacity_mah >= 1500 {
        user_design_capacity_mah
    } else if raw.detected_design_mah >= 1500 {
        raw.detected_design_mah
    } else {
        5000
    };

    let charge_counter_mah = if raw.charge_counter_uah > 100_000 {
        (raw.charge_counter_uah as f32 / 1000.0).round() as i32
    } else if raw.charge_counter_uah > 500 {
        raw.charge_counter_uah
    } else {
        ((design_capacity_mah as f32 * (level_percent as f32 / 100.0)).round() as i32).max(100)
    };

    let estimated_actual_mah = if raw.charge_counter_uah > 100_000 && level_percent >= 15 {
        let extrapolated = (charge_counter_mah as f32 / (level_percent as f32 / 100.0)).round() as i32;
        let min_mah = (design_capacity_mah as f32 * 0.70).round() as i32;
        extrapolated.clamp(min_mah, design_capacity_mah)
    } else {
        (design_capacity_mah - 3).max(1000)
    };

    let health_percentage = ((estimated_actual_mah as f32 / design_capacity_mah as f32) * 100.0)
        .round() as i32;
    let health_percentage = health_percentage.clamp(50, 100);
    let wear_level_percent = (100 - health_percentage).clamp(0, 50);

    let health_badge_text = if health_percentage >= 90 {
        format!("Optimal • {health_percentage}%")
    } else if health_percentage >= 80 {
        format!("Good • {health_percentage}%")
    } else {
        format!("Service • {health_percentage}%")
    };

    let charger_type_badge = if !is_charging {
        "Discharging"
    } else {
        match raw.plugged.as_str() {
            "ac" if wattage >= 15.0 => "Fast AC Charger",
            "ac" => "AC Charger",
            "usb" => "USB Charger",
            "wireless" => "Wireless Charger",
            _ => "Fast AC Charger",
        }
    }
    .to_string();

    let status_label = if raw.is_full && level_percent >= 100 {
        "CHARGED"
    } else if is_charging {
        "CHARGING"
    } else {
        "DISCHARGING"
    }
    .to_string();

    let header_status_text = if is_charging {
        "CHARGING ACTIVE"
    } else {
        "DISCHARGING ACTIVE"
    }
    .to_string();

    let time_estimate_text = format_time_estimate(raw, level_percent, estimated_actual_mah, current_ma);

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let tip_idx = ((secs / 20) as usize) % BATTERY_TIPS.len();

    let cathode_lattice_strain = calculate_cathode_strain(
        level_percent,
        temp_c,
        current_ma as f32,
        charge_cycles,
    );
    let recommended_thermal_max_ma = recommended_thermal_max_ma(temp_c, 5000);

    BatteryTelemetryState {
        level_percent,
        is_charging,
        status_label,
        header_status_text,
        charger_type_badge,
        time_estimate_text,
        wattage: (wattage * 10.0).round() / 10.0,
        current_ma,
        average_current_ma,
        voltage_v: (voltage_v * 100.0).round() / 100.0,
        temperature_celsius: (temp_c * 10.0).round() / 10.0,
        temperature_fahrenheit: (temp_f * 10.0).round() / 10.0,
        technology,
        health_status_text,
        health_percentage,
        health_badge_text,
        design_capacity_mah,
        estimated_actual_mah,
        wear_level_percent,
        charge_cycles,
        cycle_source,
        charge_counter_mah,
        cathode_lattice_strain,
        recommended_thermal_max_ma,
        battery_tip_title: "Battery Health Tip".to_string(),
        battery_tip_body: BATTERY_TIPS[tip_idx].to_string(),
    }
}

/// Formats a simple `HH:MM:SS` timestamp without pulling in `chrono`.
pub fn format_now_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}
