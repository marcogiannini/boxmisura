#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod detect;
mod export;
mod geom;
mod i18n;
mod icons;
mod net;
mod project;
mod rectify;
mod style;

fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("BoxMisura {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let config = config::Config::load();
    i18n::set_english(config.english.unwrap_or_else(i18n::detect));
    let open = std::env::args_os().skip(1).map(std::path::PathBuf::from).find(|p| p.is_file());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BoxMisura")
            .with_app_id("boxmisura")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/boxmisura.png")).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("BoxMisura", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, config, open)))))
}
