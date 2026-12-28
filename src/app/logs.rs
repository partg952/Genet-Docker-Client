use super::{
    DockerApp, container_name,
    theme::{MUTED, RED},
};
use crate::core::requests;
use eframe::egui::{self, Align, Button, Label, Layout, RichText, Ui};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

impl DockerApp {
    pub(super) fn open_logs(&mut self) {
        self.logs_rx = self.selected_container.as_deref().map(requests::get_logs);
        self.retry_logs_at = None;
        self.replacing_logs = true;
    }

    pub(super) fn poll_logs(&mut self, ctx: &egui::Context) -> bool {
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

    pub(super) fn log_view(&mut self, ui: &mut Ui, replaced: bool) {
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
        let controls = |ui: &mut Ui| {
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
            let follow_changed = ui.checkbox(&mut self.follow_logs, "Follow").changed();
            let wrap_changed = ui
                .checkbox(&mut self.wrap_logs, "Wrap")
                .on_hover_text("Wrap long log lines to fit the panel")
                .changed();
            resume = self.follow_logs && (follow_changed || wrap_changed);
        };
        let title = RichText::new("Logs").size(18.0).strong();
        if ui.available_width() >= 340.0 {
            ui.horizontal(|ui| {
                ui.label(title);
                ui.with_layout(Layout::right_to_left(Align::Center), controls);
            });
        } else {
            ui.label(title);
            ui.horizontal_wrapped(controls);
        }
        ui.add(Label::new(RichText::new(name).size(14.0).color(MUTED)).wrap());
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
        let scroll = egui::ScrollArea::new([!self.wrap_logs, true])
            .id_salt((&self.selected_container, self.wrap_logs))
            .auto_shrink([false, false])
            .animated(false)
            .stick_to_bottom(self.follow_logs);
        let output = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for line in &self.logs {
                let label = Label::new(RichText::new(line).monospace().size(13.0));
                ui.add(if self.wrap_logs {
                    label.wrap()
                } else {
                    label.extend()
                });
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
