use eframe::egui;

use crate::ui::text_area;

pub fn show(ui: &mut egui::Ui, body: &mut String) {
    // Matches the line above the response, so the two boxes start level.
    ui.label("Request");
    text_area::show(ui, "request", "Request body", body);
}
