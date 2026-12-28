//! Desktop preview runner for Oxide Rust UI (`cargo run`).
//! Uses a mock `DesktopMockBridge` so you can inspect and test every screen without an Android device.

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    let bridge = std::sync::Arc::new(oxide_app::bridge::DesktopMockBridge::new());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Oxide — Rust Preview")
            .with_inner_size([412.0, 892.0])
            .with_min_inner_size([360.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Oxide",
        options,
        Box::new(move |cc| Ok(Box::new(oxide_app::OxideApp::new(cc, bridge)))),
    )
}

#[cfg(target_os = "android")]
fn main() {}
