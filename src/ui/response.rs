use eframe::egui;

use crate::client::Reply;
use crate::ui::text_area;

pub fn show(ui: &mut egui::Ui, result: Option<&Result<Reply, ureq::Error>>) {
    // `Option` is something or nothing, `Result` is success or failure, and
    // `match` will not compile until every case is handled.
    match result {
        None => show_text(ui, "Response", ""),
        Some(Ok(reply)) => show_text(ui, &reply.status.to_string(), &reply.body),
        Some(Err(error)) => show_text(ui, "Request failed", &error.to_string()),
    }
}

fn show_text(ui: &mut egui::Ui, heading: &str, body: &str) {
    ui.label(heading);

    // A `&str` cannot be changed, so this area is read-only. Its text can still
    // be selected and copied.
    let mut read_only_body: &str = body;
    text_area::show(ui, "response", "", &mut read_only_body);
}
