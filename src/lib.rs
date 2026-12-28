pub mod app;
pub mod bridge;
pub mod catalog;
pub mod engine;
pub mod models;
pub mod storage;
pub mod theme;
pub mod ui;

pub use app::OxideApp;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("OxideRust"),
    );
    std::panic::set_hook(Box::new(|info| {
        log::error!("RUST PANIC: {info}");
    }));
    log::info!("StartupTrace: android_main entry");

    let bridge: std::sync::Arc<dyn bridge::PlatformBridge> =
        match unsafe { bridge::AndroidJniBridge::from_android_app(&app) } {
            Ok(b) => std::sync::Arc::new(b),
            Err(e) => {
                log::error!("StartupTrace: AndroidJniBridge init failed: {e}");
                return;
            }
        };

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    log::info!("StartupTrace: entering eframe::run_native");
    let res = eframe::run_native(
        "Oxide",
        options,
        Box::new(move |cc| Ok(Box::new(OxideApp::new(cc, bridge)))),
    );
    match &res {
        Ok(()) => log::info!("StartupTrace: eframe::run_native exited cleanly"),
        Err(e) => log::error!("StartupTrace: eframe::run_native exited with error: {e}"),
    }
}
