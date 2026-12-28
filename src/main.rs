mod app;
mod core;
use crate::core::events::watch_events;
use eframe::egui;

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([760.0, 360.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/genet-128.png"))
                    .expect("failed to load icon"),
            )
            .with_app_id("com.parth.genet"),
        ..Default::default()
    };
    eframe::run_native(
        "Genet",
        native_options,
        Box::new(|cc| Ok(Box::new(app::DockerApp::new(cc, watch_events())))),
    )?;
    Ok(())
}
