use super::{
    DockerApp,
    theme::{MUTED, RED},
};
use eframe::egui::{self, Align, Layout, RichText, Ui, pos2, vec2};

impl DockerApp {
    pub(super) fn header(&mut self, ui: &mut Ui) {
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
            });
        });
        if let Some(error) = &self.error {
            ui.colored_label(RED, error);
        }
    }
}
