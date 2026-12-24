use eframe::egui;

use crate::ui::text_area;

pub fn show(ui: &mut egui::Ui, body: &mut String) {
    text_area::show(ui, "request", "Request body", body);
}
