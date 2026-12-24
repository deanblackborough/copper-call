use eframe::egui;

use crate::ui::text_area;

pub fn show(ui: &mut egui::Ui, body: &mut String) {
    // In a row, so it is as tall as the response tabs and the two boxes start level.
    ui.horizontal(|ui| ui.label("Request"));
    text_area::show(ui, "request", "Request body", body);
}
