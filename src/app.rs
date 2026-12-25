use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use crate::core::{
    events::DockerEvents, logs::LogStream, parser::ContainerInfo, requests, stats::ContainerStats,
};
use eframe::egui::{
    self, Align, Button, Color32, Frame, Label, Layout, Margin, RichText, Stroke, Ui, pos2, vec2,
};

const PANEL: Color32 = Color32::from_rgb(24, 29, 38);
const CANVAS: Color32 = Color32::from_rgb(15, 19, 26);
const BORDER: Color32 = Color32::from_rgb(46, 54, 66);
const TEXT: Color32 = Color32::from_rgb(235, 239, 246);
const MUTED: Color32 = Color32::from_rgb(158, 171, 190);
const ACCENT: Color32 = Color32::from_rgb(255, 156, 82);
const GREEN: Color32 = Color32::from_rgb(75, 211, 160);
const RED: Color32 = Color32::from_rgb(255, 125, 128);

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
    show_details: bool,
    follow_logs: bool,
    error: Option<String>,
}

fn panel_frame(fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(16, 14))
}

fn format_bytes(bytes: u64) -> String {
    let mut value = bytes as f64;
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

fn metric(ui: &mut Ui, label: &str, value: &str) {
    let value = ui
        .painter()
        .layout_no_wrap(value.to_owned(), egui::FontId::monospace(13.0), TEXT);
    let label_width = ui
        .painter()
        .layout_no_wrap(
            label.to_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            MUTED,
        )
        .size()
        .x;
    if label_width + ui.spacing().item_spacing.x + value.size().x > ui.available_width() {
        ui.colored_label(MUTED, label);
        ui.label(value);
        return;
    }
    ui.horizontal(|ui| {
        ui.colored_label(MUTED, label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(value);
        });
    });
}

fn io_totals(ui: &mut Ui, label: &str, totals: Option<(u64, u64)>) {
    let value = totals.map_or_else(
        || "—".to_owned(),
        |(first, second)| format!("{} / {}", format_bytes(first), format_bytes(second)),
    );
    metric(ui, label, &value);
}

fn state_color(state: &str) -> Color32 {
    match state {
        "running" => GREEN,
        "exited" | "dead" => MUTED,
        _ => ACCENT,
    }
}

fn container_name(container: &ContainerInfo) -> &str {
    container
        .names
        .first()
        .map_or("Unnamed", |name| name.trim_start_matches('/'))
}

fn container_row(ui: &mut Ui, container: &ContainerInfo, selected: bool) -> bool {
    let name = container_name(container);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 54.0), egui::Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 7, Color32::from_rgb(55, 43, 36));
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min + vec2(0.0, 9.0), vec2(3.0, 36.0)),
            2,
            ACCENT,
        );
    } else if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, 7, Color32::from_rgb(35, 42, 54));
    }
    painter.circle_filled(
        rect.min + vec2(16.0, 18.0),
        4.0,
        state_color(&container.state),
    );
    let text_rect = rect.shrink2(vec2(10.0, 8.0)).with_min_x(rect.left() + 30.0);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    row.spacing_mut().item_spacing.y = 2.0;
    let title = RichText::new(name)
        .size(15.0)
        .color(if selected { ACCENT } else { TEXT });
    row.add(Label::new(title).truncate().selectable(false));
    let image = RichText::new(&container.image).size(12.0).color(MUTED);
    row.add(Label::new(image).truncate().selectable(false));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name)
        .clicked()
}

impl DockerApp {
    pub fn new(cc: &eframe::CreationContext, rx: mpsc::Receiver<DockerEvents>) -> Self {
        let ctx = &cc.egui_ctx;
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(11.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = PANEL;
        style.visuals.extreme_bg_color = CANVAS;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        style.visuals.widgets.inactive.corner_radius = 6.into();
        style.visuals.widgets.hovered.corner_radius = 6.into();
        style.visuals.widgets.active.corner_radius = 6.into();
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(36, 43, 55);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(36, 43, 55);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 57, 71);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MUTED);
        style.visuals.selection.bg_fill = Color32::from_rgb(87, 59, 41);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        ctx.set_style(style);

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
            show_details: true,
            follow_logs: true,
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

    fn open_logs(&mut self) {
        self.logs_rx = self.selected_container.as_deref().map(requests::get_logs);
        self.retry_logs_at = None;
        self.replacing_logs = true;
    }

    fn poll_logs(&mut self, ctx: &egui::Context) -> bool {
        if self
            .retry_logs_at
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.open_logs();
        }
        let Some(stream) = &self.logs_rx else {
            return false;
        };
        // Limit work per frame even when the container is writing continuously.
        let mut received = 0;
        let mut replaced = false;
        for _ in 0..512 {
            match stream.receiver.try_recv() {
                Ok(Ok(line)) => {
                    if self.replacing_logs {
                        self.logs.clear();
                        self.log_error = None;
                        self.replacing_logs = false;
                        replaced = true;
                    }
                    received += 1;
                    self.logs.push(line);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                result => {
                    self.logs_rx = None;
                    if let Ok(Err(error)) = result {
                        self.log_error = Some(error);
                    }
                    if self.selected().is_some_and(|c| c.state == "running") {
                        self.retry_logs_at = Some(Instant::now() + Duration::from_secs(2));
                    }
                    break;
                }
            }
        }
        if self.logs.len() > 1000 {
            self.logs.drain(..self.logs.len() - 1000);
        }
        if received == 512 {
            ctx.request_repaint();
        }
        replaced
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            // Show the paw above the wordmark in the application icon.
            ui.add(
                egui::Image::from_texture(&self.logo)
                    .uv(egui::Rect::from_min_max(pos2(0.30, 0.19), pos2(0.70, 0.56)))
                    .fit_to_exact_size(vec2(34.0, 32.0)),
            );
            ui.label(RichText::new("Genet").size(23.0).strong());
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(RichText::new("Containers").size(15.0));
            ui.label(RichText::new(self.containers.len().to_string()).color(MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    self.refresh_containers();
                }
                if self.selected_container.is_some() {
                    ui.toggle_value(&mut self.show_details, "Details");
                }
            });
        });
        if let Some(error) = &self.error {
            ui.colored_label(RED, error);
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let margin = Margin::symmetric(10, 8);
            let clear_width = if self.search.is_empty() { 0.0 } else { 38.0 };
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(RichText::new("Search containers").color(MUTED))
                    .desired_width(ui.available_width() - clear_width - margin.sum().x)
                    .margin(margin),
            );
            if clear_width > 0.0 && ui.button("×").on_hover_text("Clear search").clicked() {
                self.search.clear();
            }
        });
        ui.add_space(6.0);
        let query = self.search.trim().to_lowercase();
        let mut matches: Vec<_> = self
            .containers
            .iter()
            .filter(|c| {
                query.is_empty()
                    || container_name(c).to_lowercase().contains(&query)
                    || c.image.to_lowercase().contains(&query)
                    || c.id.starts_with(&query)
            })
            .collect();
        matches.sort_by_key(|c| match c.state.as_str() {
            "running" => (0, ""),
            "exited" => (1, ""),
            state => (2, state),
        });

        let mut clicked = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if matches.is_empty() {
                    ui.colored_label(
                        MUTED,
                        if query.is_empty() {
                            "No containers"
                        } else {
                            "No matches"
                        },
                    );
                }
                for group in matches.chunk_by(|a, b| a.state == b.state) {
                    let state = &group[0].state;
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(state.to_uppercase())
                                .strong()
                                .size(12.0)
                                .color(state_color(state)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(group.len().to_string())
                                    .size(13.0)
                                    .color(MUTED),
                            );
                        });
                    });
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for container in group {
                        let selected = self.selected_container.as_ref() == Some(&container.id);
                        if container_row(ui, container, selected) && !selected {
                            clicked = Some(container.id.clone());
                        }
                    }
                    ui.add_space(12.0);
                }
            });
        if let Some(id) = clicked {
            self.stats_rx = None;
            self.stats = None;
            self.selected_container = Some(id);
            self.logs.clear();
            self.log_error = None;
            self.open_logs();
            self.follow_logs = true;
            self.error = None;
        }
    }

    fn update_stats(&mut self) {
        let Some(container) = self.selected().filter(|c| c.state == "running") else {
            self.stats_rx = None;
            self.stats = None;
            return;
        };
        if self.stats_rx.is_none() {
            self.stats_rx = Some(requests::get_stats(container.id.clone()));
        }
        if let Some(rx) = &self.stats_rx {
            while let Ok(sample) = rx.try_recv() {
                self.stats = Some(sample);
            }
        }
    }

    fn render_stats(&self, ui: &mut Ui) {
        ui.label(RichText::new("Live stats").size(16.0).strong());
        let stats = match &self.stats {
            Some(Ok(stats)) => stats,
            Some(Err(error)) => {
                ui.colored_label(MUTED, "Stats unavailable. Retrying…")
                    .on_hover_text(error);
                return;
            }
            None => {
                ui.colored_label(MUTED, "Loading stats…");
                return;
            }
        };
        let cpu = stats
            .cpu_percent
            .map_or_else(|| "—".to_owned(), |value| format!("{value:.1}%"));
        metric(ui, "CPU", &cpu);
        let memory = stats.memory.map_or_else(|| "—".to_owned(), format_bytes);
        if let Some((used, limit)) = stats.memory.zip(stats.memory_limit) {
            let fraction = used as f32 / limit as f32;
            metric(ui, "Memory", &format!("{memory} / {}", format_bytes(limit)));
            ui.add(
                egui::ProgressBar::new(fraction)
                    .fill(ACCENT)
                    .desired_height(6.0),
            );
        } else {
            metric(ui, "Memory", &memory);
        }
        io_totals(ui, "Net RX / TX", stats.network);
        io_totals(ui, "Disk R / W", stats.block_io);
        metric(
            ui,
            "PIDs",
            &stats.pids.map_or_else(|| "—".to_owned(), |n| n.to_string()),
        );
    }

    fn details(&mut self, ui: &mut Ui) {
        let Some(container) = self.selected() else {
            return;
        };
        let id = &container.id;
        let running = container.state == "running";
        let available = self.pending_action.is_none();
        let mut action = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(RichText::new("Container details").size(18.0).strong());
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);
                ui.add(
                    Label::new(RichText::new(container_name(container)).size(19.0).strong()).wrap(),
                );
                let color = state_color(&container.state);
                Frame::new()
                    .fill(color.gamma_multiply(0.13))
                    .corner_radius(6)
                    .inner_margin(Margin::symmetric(9, 4))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(container.state.to_uppercase())
                                .size(12.0)
                                .strong()
                                .color(color),
                        );
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                    let pending = self.pending_action.as_ref().filter(|a| a.id == *id);
                    let start_label = if pending.is_some_and(|a| a.running) {
                        "Starting…"
                    } else {
                        "Start"
                    };
                    let stop_label = if pending.is_some_and(|a| !a.running) {
                        "Stopping…"
                    } else {
                        "Stop"
                    };
                    let start = Button::new(RichText::new(start_label).strong().color(GREEN))
                        .fill(GREEN.gamma_multiply(0.12));
                    let stop = Button::new(RichText::new(stop_label).strong().color(RED))
                        .fill(RED.gamma_multiply(0.12));
                    if ui
                        .add_enabled(available && !running, start.min_size(vec2(width, 36.0)))
                        .clicked()
                    {
                        action = Some(true);
                    }
                    if ui
                        .add_enabled(
                            available && (running || container.state == "paused"),
                            stop.min_size(vec2(width, 36.0)),
                        )
                        .clicked()
                    {
                        action = Some(false);
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                if running {
                    self.render_stats(ui);
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);
                }
                ui.colored_label(MUTED, "Image");
                ui.add(Label::new(RichText::new(&container.image).size(15.0)).wrap());
                ui.add_space(12.0);
                ui.colored_label(MUTED, "Container ID");
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(id.chars().take(12).collect::<String>())
                            .monospace()
                            .size(14.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Copy ID").clicked() {
                            ui.ctx().copy_text(id.clone());
                        }
                    });
                });
                ui.add_space(12.0);
                ui.colored_label(MUTED, "Command");
                Frame::new()
                    .fill(CANVAS)
                    .corner_radius(6)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.take_available_width();
                        ui.add(
                            Label::new(RichText::new(&container.command).monospace().size(13.0))
                                .wrap(),
                        );
                    });
            });
        if let Some(running) = action {
            self.run_action(id.clone(), running);
        }
    }

    fn log_view(&mut self, ui: &mut Ui, replaced: bool) {
        let Some(container) = self.selected() else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Select a container to view its logs")
                        .size(17.0)
                        .color(MUTED),
                );
            });
            return;
        };
        let name = container_name(container).to_owned();
        let mut resume = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Logs").size(18.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!self.logs.is_empty(), Button::new("Copy logs"))
                    .clicked()
                {
                    ui.ctx().copy_text(self.logs.join("\n"));
                }
                if ui
                    .add_enabled(!self.logs.is_empty(), Button::new("Clear"))
                    .on_hover_text("Clear the log view")
                    .clicked()
                {
                    self.logs.clear();
                }
                resume = ui.checkbox(&mut self.follow_logs, "Follow").changed() && self.follow_logs;
            });
        });
        ui.add(Label::new(RichText::new(name).size(14.0).color(MUTED)).truncate());
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(6.0);
        if let Some(error) = &self.log_error {
            ui.colored_label(RED, format!("Could not load logs. {error}"));
        }
        if self.retry_logs_at.is_some() {
            ui.colored_label(MUTED, "Reconnecting to logs…");
        }
        if self.logs.is_empty() {
            if self.log_error.is_none() && self.retry_logs_at.is_none() {
                ui.colored_label(MUTED, "No logs yet");
            }
            return;
        }
        resume |= self.follow_logs && replaced;
        let scroll = egui::ScrollArea::vertical()
            .id_salt(&self.selected_container)
            .auto_shrink([false, false])
            .animated(false)
            .stick_to_bottom(self.follow_logs);
        let output = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for line in &self.logs {
                ui.add(Label::new(RichText::new(line).monospace().size(13.0)).wrap());
            }
            if resume {
                ui.scroll_to_cursor(Some(Align::Max));
            }
        });
        if !resume
            && output.state.offset.y + output.inner_rect.height() + 1.0 < output.content_size.y
        {
            self.follow_logs = false;
        }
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
        egui::SidePanel::left("containers_list")
            .exact_width((width * 0.26).clamp(214.0, 320.0))
            .frame(panel_frame(PANEL))
            .show(ctx, |ui| self.sidebar(ui));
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
        }
        let replaced = self.poll_logs(ctx);
        egui::CentralPanel::default()
            .frame(panel_frame(CANVAS))
            .show(ctx, |ui| self.log_view(ui, replaced));
    }
}
