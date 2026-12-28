use eframe::egui::{self, Color32, Frame, Margin, Stroke, vec2};

pub(super) const PANEL: Color32 = Color32::from_rgb(24, 29, 38);
pub(super) const CANVAS: Color32 = Color32::from_rgb(15, 19, 26);
pub(super) const BORDER: Color32 = Color32::from_rgb(46, 54, 66);
pub(super) const TEXT: Color32 = Color32::from_rgb(235, 239, 246);
pub(super) const MUTED: Color32 = Color32::from_rgb(158, 171, 190);
pub(super) const ACCENT: Color32 = Color32::from_rgb(255, 156, 82);
pub(super) const GREEN: Color32 = Color32::from_rgb(75, 211, 160);
pub(super) const RED: Color32 = Color32::from_rgb(255, 125, 128);

pub(super) fn panel_frame(fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(16, 14))
}

pub(super) fn state_color(state: &str) -> Color32 {
    match state {
        "running" => GREEN,
        "exited" | "dead" => MUTED,
        _ => ACCENT,
    }
}

pub(super) fn configure(ctx: &egui::Context) {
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
}
