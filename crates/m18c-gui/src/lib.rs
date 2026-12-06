//! m18c GUI application (desktop + Android).

pub mod app;

pub use app::M18cApp;

use eframe::egui;

/// Launch the native application.
pub fn run_native() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([720.0, 480.0])
            .with_title("m18c"),
        ..Default::default()
    };

    eframe::run_native(
        "m18c",
        options,
        Box::new(|cc| Ok(Box::new(M18cApp::new(cc)))),
    )
}

#[cfg(target_os = "android")]
mod android {
    use winit::platform::android::activity::AndroidApp;

    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    fn android_main(app: AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("m18c"),
        );

        let options = eframe::NativeOptions {
            android_app: Some(app),
            ..Default::default()
        };

        eframe::run_native(
            "m18c",
            options,
            Box::new(|cc| Ok(Box::new(crate::M18cApp::new(cc)))),
        )
        .expect("failed to start m18c on Android");
    }
}
