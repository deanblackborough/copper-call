use eframe::egui;

use crate::client::CallState;
use crate::ui::text_area;

pub fn show(ui: &mut egui::Ui, call_state: &CallState) {
    // `match` will not compile until every case is handled. The names in
    // brackets take out the data that case carries, and `_` ignores it.
    match call_state {
        CallState::NotSent => show_text(ui, "Response", ""),
        CallState::Waiting(_) => show_text(ui, "Waiting for a reply…", ""),
        CallState::Replied(reply) => show_text(ui, &reply.status.to_string(), &reply.body),
        CallState::Failed(message) => show_text(ui, "Request failed", message),
    }
}

fn show_text(ui: &mut egui::Ui, heading: &str, body: &str) {
    ui.label(heading);

    // A `&str` cannot be changed, so this area is read-only. Its text can still
    // be selected and copied.
    let mut read_only_body: &str = body;
    text_area::show(ui, "response", "", &mut read_only_body);
}
