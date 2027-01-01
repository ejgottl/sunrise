//! The simulator in a normal window. To see what can be set: `cargo run --release -p sunrise-app -- --help`

#[cfg(not(target_arch = "wasm32"))]
mod args;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let setup = <args::Args as clap::Parser>::parse().setup();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_app_id("sunrise"),
        ..Default::default()
    };
    eframe::run_native(
        "Solar balloon launch",
        options,
        Box::new(|cc| Ok(Box::new(sunrise_app::app::App::new(cc, setup)))),
    )
}

/// The web page uses the library instead.
#[cfg(target_arch = "wasm32")]
fn main() {}
