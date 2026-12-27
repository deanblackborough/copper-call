use eframe::egui;

use crate::request::url_parts::{self, Param};
use crate::ui::request::pair_row::{self, RowEvent};

/// Rows of name and value that stand for the query on the end of the URL.
pub fn show(ui: &mut egui::Ui, address: &mut String) {
    // Bottom up, as for headers, so the note takes its line first.
    let bottom_up: egui::Layout = egui::Layout::bottom_up(egui::Align::Min);
    ui.with_layout(bottom_up, |ui| {
        let note: egui::RichText = egui::RichText::new("These are the URL after the ?").weak();
        ui.add(egui::Label::new(note).truncate());

        let top_down: egui::Layout = egui::Layout::top_down(egui::Align::Min);
        ui.with_layout(top_down, |ui| draw_rows(ui, address));
    });
}

fn draw_rows(ui: &mut egui::Ui, address: &mut String) {
    // Read from the address on every redraw. The URL is the only copy, so there
    // is nothing to keep in step with it.
    let mut params: Vec<Param> = url_parts::params(address);
    // There is always an empty row at the bottom to type into.
    if params.last().is_none_or(|param| !param.is_empty()) {
        params.push(Param::default());
    }
    let count: usize = params.len();

    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
        .id_salt("request_params")
        .auto_shrink(false);

    scroll_area.show(ui, |ui| {
        for (index, param) in params.iter_mut().enumerate() {
            // The last row is the empty one, so there is nothing to remove.
            let can_remove: bool = index + 1 < count;
            match pair_row::show(ui, &mut param.name, &mut param.value, can_remove) {
                RowEvent::Nothing => {}
                RowEvent::Edited => url_parts::set_param(address, index, param),
                RowEvent::Removed => url_parts::remove_param(address, index),
            }
        }
    });
}
