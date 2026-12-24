use eframe::egui;

use crate::ui::text_area;

pub fn show(ui: &mut egui::Ui, body: &str) {
    // A `&str` cannot be changed, so this area is read-only. Its text can still
    // be selected and copied.
    let mut read_only_body: &str = body;
    text_area::show(ui, "response", "Response", &mut read_only_body);
}
