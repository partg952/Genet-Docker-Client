mod details;
mod header;
mod logs;
mod sidebar;
mod theme;

use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use crate::core::{
    events::DockerEvents, logs::LogStream, parser::ContainerInfo, requests, stats::ContainerStats,
};
use eframe::egui;
use theme::{CANVAS, PANEL, panel_frame};

struct PendingAction {
    id: String,
    running: bool,
    confirmed_by_event: bool,
    result: mpsc::Receiver<Result<(), String>>,
}

pub struct DockerApp {
    containers: Vec<ContainerInfo>,
    selected_container: Option<String>,
    rx: mpsc::Receiver<DockerEvents>,
    pending_action: Option<PendingAction>,
    logs: Vec<String>,
    logs_rx: Option<LogStream>,
    log_error: Option<String>,
    retry_logs_at: Option<Instant>,
    replacing_logs: bool,
    stats_rx: Option<mpsc::Receiver<Result<ContainerStats, String>>>,
    stats: Option<Result<ContainerStats, String>>,
    logo: egui::TextureHandle,
    search: String,
    show_containers: bool,
    show_details: bool,
    follow_logs: bool,
    wrap_logs: bool,
    error: Option<String>,
}

fn container_name(container: &ContainerInfo) -> &str {
    container
        .names
        .first()
        .map_or("Unnamed", |name| name.trim_start_matches('/'))
}

impl DockerApp {
    pub fn new(cc: &eframe::CreationContext, rx: mpsc::Receiver<DockerEvents>) -> Self {
        let ctx = &cc.egui_ctx;
        theme::configure(ctx);

        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png"))
            .expect("valid Genet icon");
        let logo = ctx.load_texture(
            "Genet",
            egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        let mut app = Self {
            containers: Vec::new(),
            selected_container: None,
            rx,
            pending_action: None,
            logs: Vec::new(),
            logs_rx: None,
            log_error: None,
            retry_logs_at: None,
            replacing_logs: false,
            stats_rx: None,
            stats: None,
            logo,
            search: String::new(),
            show_containers: true,
            show_details: true,
            follow_logs: true,
            wrap_logs: true,
            error: None,
        };
        app.refresh_containers();
        app
    }

    fn refresh_containers(&mut self) {
        match requests::get_containers() {
            Ok(containers) => self.replace_containers(containers),
            Err(error) => self.error = Some(format!("Could not load containers. {error}")),
        }
    }

    fn replace_containers(&mut self, containers: Vec<ContainerInfo>) {
        let was_running = self.selected().is_some_and(|c| c.state == "running");
        self.containers = containers;
        self.error = None;
        if self.selected().is_none() {
            self.selected_container = None;
            self.logs_rx = None;
            self.logs.clear();
            self.log_error = None;
            self.retry_logs_at = None;
        } else if self.logs_rx.is_none()
            || (!was_running && self.selected().is_some_and(|c| c.state == "running"))
        {
            self.open_logs();
        }
    }

    fn selected(&self) -> Option<&ContainerInfo> {
        let id = self.selected_container.as_ref()?;
        self.containers.iter().find(|c| &c.id == id)
    }

    fn set_running(&mut self, id: &str, running: bool) {
        let Some(container) = self.containers.iter_mut().find(|c| c.id == id) else {
            return;
        };
        let state = if running { "running" } else { "exited" };
        if container.state == state {
            return;
        }
        container.state = state.to_owned();
        if self.selected_container.as_deref() == Some(id) {
            if running {
                self.open_logs();
            } else {
                self.retry_logs_at = None;
            }
        }
    }

    fn run_action(&mut self, id: String, running: bool) {
        let (tx, result) = mpsc::channel();
        let target = id.clone();
        std::thread::spawn(move || {
            let response = requests::set_container_running(&target, running)
                .map_err(|error| error.to_string());
            let _ = tx.send(response);
        });
        self.error = None;
        self.pending_action = Some(PendingAction {
            id,
            running,
            confirmed_by_event: false,
            result,
        });
    }

    fn update_container_states(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            let (details, running) = match event {
                DockerEvents::StartContainer(details) => (details, true),
                DockerEvents::StopContainer(details) => (details, false),
                DockerEvents::Resync(containers) => {
                    self.replace_containers(containers);
                    continue;
                }
            };
            if let Some(action) = &mut self.pending_action {
                if action.id == details.container_id && action.running == running {
                    action.confirmed_by_event = true;
                }
            }
            self.set_running(&details.container_id, running);
        }
        let Some(action) = &self.pending_action else {
            return;
        };
        let result = match action.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Container request interrupted".to_owned())
            }
        };
        // A later event may already have changed the state again.
        match result {
            Ok(()) if !action.confirmed_by_event => {
                let id = action.id.clone();
                self.set_running(&id, action.running);
            }
            Err(error) => self.error = Some(error),
            Ok(()) => {}
        }
        self.pending_action = None;
    }
}

impl eframe::App for DockerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(200));
        self.update_container_states();
        egui::TopBottomPanel::top("header")
            .frame(panel_frame(PANEL))
            .show(ctx, |ui| self.header(ui));
        let width = ctx.content_rect().width();
        self.container_panel(ctx, width);
        if self.show_details && self.selected_container.is_some() {
            self.update_stats();
            egui::SidePanel::right("container_info")
                .default_width(286.0)
                .min_width(240.0)
                .max_width((width * 0.32).clamp(240.0, 460.0))
                .frame(panel_frame(PANEL))
                .show(ctx, |ui| self.details(ui));
        } else {
            self.stats_rx = None;
            self.stats = None;
            if self.selected_container.is_some() {
                egui::SidePanel::right("expand_details")
                    .exact_width(44.0)
                    .frame(
                        egui::Frame::new()
                            .fill(PANEL)
                            .inner_margin(egui::Margin::symmetric(7, 14)),
                    )
                    .show(ctx, |ui| {
                        self.show_details = ui
                            .add_sized([30.0, 30.0], egui::Button::new("«"))
                            .on_hover_text("Expand details")
                            .clicked();
                    });
            }
        }
        let replaced = self.poll_logs(ctx);
        egui::CentralPanel::default()
            .frame(panel_frame(CANVAS))
            .show(ctx, |ui| self.log_view(ui, replaced));
    }
}
