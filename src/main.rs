mod app;
mod core;
use eframe::egui;
use std::sync::mpsc;
use std::{
    io::{BufRead, BufReader},
    thread,
};

use crate::core::events::{DockerEvents, convert_to_event};
use crate::core::long_connection::EventsSocket;

fn main() -> eframe::Result {
    let (tx, rx) = mpsc::channel::<DockerEvents>();
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([760.0, 360.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png"))
                    .expect("failed to load icon"),
            )
            .with_app_id("com.parth.genet"),
        ..Default::default()
    };
    thread::spawn(move || {
        let Ok(event_socket) = EventsSocket::connect() else {
            return;
        };
        let buffer = BufReader::new(event_socket.socket_connection);
        let mut ingest_data = false;
        for line in buffer.lines() {
            let Ok(line) = line else { break };
            if !ingest_data && line == "" {
                ingest_data = !ingest_data;
                continue;
            }
            if ingest_data {
                let event = convert_to_event(&line);
                if tx.send(event).is_err() {
                    break;
                }
            }
        }
    });
    eframe::run_native(
        "Genet",
        native_options,
        Box::new(|cc| Ok(Box::new(app::DockerApp::new(cc, rx)))),
    )?;
    Ok(())
}
