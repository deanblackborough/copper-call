use eframe::egui;

use crate::request::auth;
use crate::request::header_rows::HeaderRow;
use crate::ui::request::Form;
use crate::ui::theme;

/// The Auth tab.
pub fn show(ui: &mut egui::Ui, form: &mut Form) {
    // Scrolls, as the Headers tab does, so that when there isn't room for it
    // all it doesn't run into the history below.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
        .id_salt("request_auth")
        .auto_shrink(false);

    scroll_area.show(ui, |ui| draw_token_fields(ui, form));
}

/// The Bearer token field and what goes with it.
fn draw_token_fields(ui: &mut egui::Ui, form: &mut Form) {
    ui.label("Bearer token");

    ui.horizontal(|ui| {
        // Right to left, so the checkbox takes its space first.
        let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(layout, |ui| {
            ui.checkbox(&mut form.show_token, "Show");

            let field: egui::TextEdit<'_> = egui::TextEdit::singleline(&mut form.token)
                // Draws dots in place of the text, and stops it being copied.
                .password(!form.show_token)
                .hint_text("Paste a token")
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(f32::INFINITY);
            ui.add(field);
        });
    });

    draw_note(ui, &form.token, &form.headers);

    ui.checkbox(&mut form.token_in_curl, "Include the token in Copy curl");
    let hint: &str = "Unticked, the command has $TOKEN in its place.";
    ui.label(egui::RichText::new(hint).weak());
}

/// Says what will happen to the token.
fn draw_note(ui: &mut egui::Ui, token: &str, headers: &[HeaderRow]) {
    // `any` is `true` if the closure is for at least one row.
    let header_typed: bool = headers
        .iter()
        .any(|row| row.name.trim().eq_ignore_ascii_case("authorization"));

    let message: egui::RichText = match auth::bearer_header(token) {
        Err(problem) => egui::RichText::new(problem).color(theme::FAILURE),
        // An `if` on a pattern is a "guard": both must hold.
        Ok(Some(_)) if header_typed => {
            egui::RichText::new("Not sent: the Headers tab has its own Authorization")
                .color(theme::WARNING)
        }
        Ok(_) => {
            egui::RichText::new("Sent as Authorization: Bearer. Forgotten when you quit.").weak()
        }
    };

    ui.label(message);
}
