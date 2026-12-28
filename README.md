# Oxide (Rust UI + Core Edition)

A near-complete Rust rewrite of **Oxide** (`com.oxide.debloater`) using **`eframe` / `egui` (0.31)** + **`android-activity` (`GameActivity`)**.

- **100% Rust:** All UI screens, custom 250° battery arc gauge, Light / Dark / Pitch Black AMOLED / Dynamic Accent theming, animated transitions, Geist/Geist Mono typography, telemetry physics & math, UAD catalog, package merge/filtering/search, transparent execution console, confirmation dialogs, and JSON state persistence (`oxide_state.json`).
- **Minimal Kotlin bridge (~280 lines):** Only [OxideActivity.kt](android/app/src/main/java/com/oxide/debloater/OxideActivity.kt), which hosts `GameActivity` and bridges Android Java-only APIs (`BatteryManager`, `PackageManager`, `Shizuku` Binder, Monet accent color, and 60/120 Hz display mode).
- **Strictly offline:** Zero `INTERNET` or `ACCESS_NETWORK_STATE` permissions in `AndroidManifest.xml`.
- Your original Kotlin + Jetpack Compose project remains untouched in `../debloater`.

## Project Layout

- `src/lib.rs` — Android entry point (`android_main`) via `android-activity` (`game-activity`)
- `src/main.rs` — Desktop preview entry point (`cargo run`) with mock Android data
- `src/models.rs` — Shared data models & serde JSON schemas matching `OxideActivity.kt`
- `src/engine.rs` — Telemetry calculations (cathode lattice strain, time-to-full/empty, EMA smoothing, thermal current limit)
- `src/catalog.rs` — Curated built-in UAD catalog, device package merge, search/filter/sort
- `src/storage.rs` — Local JSON persistence (`oxide_state.json`)
- `src/bridge.rs` — `PlatformBridge` trait (`AndroidJniBridge` on Android, `DesktopMockBridge` on desktop)
- `src/theme.rs` — Light / Dark / Pitch Black AMOLED / Dynamic Accent palettes + embedded Geist fonts
- `src/ui/` — Shared components, Battery Dashboard, UAD Debloater, and Settings screens
- `src/app.rs` — Main `OxideApp` controller (`eframe::App`)
- `android/` — Thin Gradle + `GameActivity` + `Shizuku` APK wrapper

## Build Prerequisites

This machine does not currently have Rust or the Android SDK/NDK installed. Once installed:

1. **Install Rust + Android targets + `cargo-ndk`:**
   ```powershell
   winget install Rustlang.Rustup
   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
   cargo install cargo-ndk
   ```
2. **Install Android Studio / SDK / NDK r27c (`27.2.12479018`)** and set:
   - `ANDROID_HOME` (e.g. `C:\Users\<You>\AppData\Local\Android\Sdk`)
   - `ANDROID_NDK_HOME` (e.g. `%ANDROID_HOME%\ndk\27.2.12479018`)

## 1. Run Desktop Preview (No Android Device Needed)

From `D:\Downloads\antigravity\oxide-rust`:
```powershell
cargo run
```
Preview state is saved locally inside `./.oxide-state/oxide_state.json`.

## 2. Build Android `.so` Libraries + APK

From `D:\Downloads\antigravity\oxide-rust`:
```powershell
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o ./android/app/src/main/jniLibs build --release --lib
```
Then open `D:\Downloads\antigravity\oxide-rust\android` in Android Studio (or run Gradle if installed) and build/install the app.

## Verification Status

Because `rustc`/`cargo`, `java`, `gradle`, and the Android SDK/NDK are not installed on this machine, this project has **not** yet been compiled or run here. Run `cargo check` (desktop) and `cargo ndk ... build --release --lib` (Android) once the toolchains are installed.
