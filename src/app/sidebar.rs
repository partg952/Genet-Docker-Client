use super::{
    DockerApp, container_name,
    theme::{ACCENT, MUTED, PANEL, TEXT, panel_frame, state_color},
};
use crate::core::parser::ContainerInfo;
use eframe::egui::{self, Align, Button, Color32, Layout, Margin, RichText, Ui, vec2};

fn short_name(name: &str) -> String {
    let mut parts = name.split(['-', '_', '.']).filter(|part| !part.is_empty());
    let first = parts.next().unwrap_or(name);
    match parts.next() {
        Some(second) => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
        None => first.chars().take(3).collect(),
    }
}

fn compact_row(ui: &mut Ui, container: &ContainerInfo, selected: bool) -> bool {
    let name = container_name(container);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 36.0), egui::Sense::click());
    let painter = ui.painter();
    if selected || response.hovered() || response.has_focus() {
        let style = ui.style().interact_selectable(&response, selected);
        painter.rect_filled(rect, 6, style.weak_bg_fill);
    }
    // Reserve the right edge for the status dot, even for three-letter names.
    let label = rect.with_max_x(rect.right() - 12.0);
    painter.with_clip_rect(label).text(
        label.center(),
        egui::Align2::CENTER_CENTER,
        short_name(name),
        egui::FontId::monospace(13.0),
        if selected { ACCENT } else { TEXT },
    );
    painter.circle_filled(
        rect.right_center() - vec2(7.0, 0.0),
        3.0,
        state_color(&container.state),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{name} · {}", container.state))
        .clicked()
}

fn container_row(ui: &mut Ui, container: &ContainerInfo, selected: bool) -> bool {
    let name = container_name(container);
    let painter = ui.painter().clone();
    let width = ui.available_width();
    let text_width = width - 40.0;
    let title = painter.layout(
        name.to_owned(),
        egui::FontId::proportional(15.0),
        if selected { ACCENT } else { TEXT },
        text_width,
    );
    let image = painter.layout(
        container.image.clone(),
        egui::FontId::proportional(12.0),
        MUTED,
        text_width,
    );
    let height = (title.size().y + image.size().y + 18.0).max(54.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    if selected {
        painter.rect_filled(rect, 7, Color32::from_rgb(55, 43, 36));
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min + vec2(0.0, 9.0), vec2(3.0, height - 18.0)),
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
    let origin = rect.min + vec2(30.0, 8.0);
    let image_origin = origin + vec2(0.0, title.size().y + 2.0);
    painter.galley(origin, title, TEXT);
    painter.galley(image_origin, image, MUTED);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name)
        .clicked()
}

impl DockerApp {
    pub(super) fn container_panel(&mut self, ctx: &egui::Context, width: f32) {
        if self.show_containers {
            egui::SidePanel::left("containers_list")
                .exact_width((width * 0.26).clamp(214.0, 320.0))
                .frame(panel_frame(PANEL))
                .show(ctx, |ui| {
                    self.search_bar(ui);
                    self.container_list(ui, false);
                });
        } else {
            egui::SidePanel::left("expand_containers")
                .exact_width(64.0)
                .frame(
                    egui::Frame::new()
                        .fill(PANEL)
                        .inner_margin(Margin::symmetric(8, 14)),
                )
                .show(ctx, |ui| {
                    if ui
                        .add_sized([ui.available_width(), 30.0], Button::new("»"))
                        .on_hover_text("Expand containers")
                        .clicked()
                    {
                        self.show_containers = true;
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                    self.container_list(ui, true);
                });
        }
    }

    fn search_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .add(Button::new("«").min_size(vec2(30.0, 30.0)))
                .on_hover_text("Collapse containers")
                .clicked()
            {
                self.show_containers = false;
            }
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
    }

    fn container_list(&mut self, ui: &mut Ui, compact: bool) {
        let query = self.search.trim().to_lowercase();
        let mut matches: Vec<_> = self
            .containers
            .iter()
            .filter(|c| {
                compact
                    || query.is_empty()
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
                if compact {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for container in matches {
                        let selected = self.selected_container.as_ref() == Some(&container.id);
                        if compact_row(ui, container, selected) && !selected {
                            clicked = Some(container.id.clone());
                        }
                    }
                    return;
                }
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
}
