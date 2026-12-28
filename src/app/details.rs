use super::{
    DockerApp, container_name,
    theme::{ACCENT, CANVAS, GREEN, MUTED, RED, TEXT, state_color},
};
use crate::core::requests;
use eframe::egui::{self, Align, Button, Frame, Label, Layout, Margin, RichText, Ui, vec2};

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

impl DockerApp {
    pub(super) fn update_stats(&mut self) {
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

    pub(super) fn details(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Container details").size(18.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new("»").min_size(vec2(30.0, 30.0)))
                    .on_hover_text("Collapse details")
                    .clicked()
                {
                    self.show_details = false;
                }
            });
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(8.0);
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
}
