use eframe::egui;

use crate::request::header_rows::{self, HeaderRow};
use crate::ui::request::pair_row::{self, RowEvent};
use crate::ui::theme;

/// Rows of name and value to type headers into.
pub fn show(ui: &mut egui::Ui, rows: &mut Vec<HeaderRow>) {
    // There is always an empty row at the bottom to type into. `|row| ...` is a
    // closure: a small function written where it is used.
    if rows.last().is_none_or(|row| !row.is_empty()) {
        rows.push(HeaderRow::default());
    }

    // Bottom up, as for the body, so the note takes its line first.
    let bottom_up: egui::Layout = egui::Layout::bottom_up(egui::Align::Min);
    ui.with_layout(bottom_up, |ui| {
        draw_note(ui, rows);

        let top_down: egui::Layout = egui::Layout::top_down(egui::Align::Min);
        ui.with_layout(top_down, |ui| draw_rows(ui, rows));
    });
}

/// One line saying what is wrong with a row, or else how the rows are used.
fn draw_note(ui: &mut egui::Ui, rows: &[HeaderRow]) {
    let message: egui::RichText = match header_rows::to_header_map(rows) {
        Ok(_) => egui::RichText::new("These replace automatic headers of the same name").weak(),
        Err(problem) => egui::RichText::new(problem).color(theme::FAILURE),
    };

    ui.add(egui::Label::new(message).truncate());
}

fn draw_rows(ui: &mut egui::Ui, rows: &mut Vec<HeaderRow>) {
    // Rust won't let a list change while a loop is going through it, so the row
    // to remove is noted, and removed afterwards.
    let mut to_remove: Option<usize> = None;
    let count: usize = rows.len();

    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
        .id_salt("request_headers")
        // Keeps the full height, however few rows there are.
        .auto_shrink(false);

    scroll_area.show(ui, |ui| {
        // `iter_mut` lends out each row to be changed; `enumerate` numbers them.
        for (index, row) in rows.iter_mut().enumerate() {
            // The last row is the empty one, so there is nothing to remove.
            let can_remove: bool = index + 1 < count;
            let event: RowEvent = pair_row::show(ui, &mut row.name, &mut row.value, can_remove);
            if event == RowEvent::Removed {
                to_remove = Some(index);
            }
        }
    });

    if let Some(index) = to_remove {
        rows.remove(index);
    }
}
