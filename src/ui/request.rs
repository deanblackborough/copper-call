// The other tabs, and the row of name and value that two of them share. Only
// this side of the window uses them, so they are in `src/ui/request/`.
mod auth_editor;
mod header_editor;
mod pair_row;
mod params_editor;

use eframe::egui;
use serde_json::value::RawValue;

use crate::request::header_rows::HeaderRow;
use crate::sending::client::BodyFormat;
use crate::tidy;
use crate::ui::{tabs, text_area, theme};

/// The tabs above the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Body,
    Params,
    Headers,
    Authentication,
}

/// What has been typed on the request side. It is kept in memory only.
#[derive(Default)]
pub struct Form {
    pub body: String,
    pub format: BodyFormat,
    pub headers: Vec<HeaderRow>,
    pub token: String,
    // Both start as `false`: a token is hidden, and left out of a copied
    // command, until you ask.
    pub show_token: bool,
    pub token_in_curl: bool,
}

/// What the JSON check found in the body.
enum Check {
    Empty,
    Valid,
    // Says where, and what is wrong.
    Invalid(String),
}

pub fn show(ui: &mut egui::Ui, selected_tab: &mut Tab, form: &mut Form, address: &mut String) {
    draw_tab_row(ui, selected_tab);

    match selected_tab {
        Tab::Body => draw_body(ui, &mut form.format, &mut form.body),
        Tab::Params => params_editor::show(ui, address),
        Tab::Headers => header_editor::show(ui, &mut form.headers),
        Tab::Authentication => auth_editor::show(ui, form),
    }
}

fn draw_tab_row(ui: &mut egui::Ui, selected_tab: &mut Tab) {
    // A row as tall as the response tabs, so the two sides start level.
    ui.horizontal(|ui| {
        tabs::show(ui, selected_tab, Tab::Body, "Request");
        tabs::show(ui, selected_tab, Tab::Params, "Params");
        tabs::show(ui, selected_tab, Tab::Headers, "Headers");
        // Short, so that four tabs sit comfortably.
        tabs::show(ui, selected_tab, Tab::Authentication, "Auth");
    });
}

/// The body's text area, with a bar under it for its format.
fn draw_body(ui: &mut egui::Ui, selected_format: &mut BodyFormat, body: &mut String) {
    // Bottom up, so the bar takes its line first and the text area gets what
    // is left.
    let bottom_up: egui::Layout = egui::Layout::bottom_up(egui::Align::Min);
    ui.with_layout(bottom_up, |ui| {
        draw_body_bar(ui, selected_format, body);

        let top_down: egui::Layout = egui::Layout::top_down(egui::Align::Min);
        ui.with_layout(top_down, |ui| {
            text_area::show(ui, "request", "Request body", body);
        });
    });
}

fn draw_body_bar(ui: &mut egui::Ui, selected_format: &mut BodyFormat, body: &mut String) {
    ui.horizontal(|ui| {
        ui.radio_value(selected_format, BodyFormat::Raw, "Raw");
        ui.radio_value(selected_format, BodyFormat::Json, "JSON");

        if *selected_format == BodyFormat::Json {
            draw_json_tools(ui, body);
        }
    });
}

/// The check on the body, and the button that lays it out.
fn draw_json_tools(ui: &mut egui::Ui, body: &mut String) {
    let check: Check = check_json(body);

    // Right to left, so the button sits at the far edge and takes its space
    // before the message.
    let right_to_left: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(right_to_left, |ui| {
        draw_format_button(ui, body, matches!(check, Check::Valid));

        let left_to_right: egui::Layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.with_layout(left_to_right, |ui| draw_check(ui, check));
    });
}

/// Lays the body out with line breaks and indents. It changes the text itself,
/// so it only happens when asked for.
fn draw_format_button(ui: &mut egui::Ui, body: &mut String, can_format: bool) {
    let button: egui::Button<'_> = egui::Button::new("Format");
    let clicked: bool = ui.add_enabled(can_format, button).clicked();

    // `&& let` goes on only if there is a value. `tidy` gives `None` for JSON
    // with nothing to indent, such as a lone number.
    if clicked && let Some(tidied) = tidy::tidy(body) {
        // `body` is a `&mut String`: `*` replaces the text it points at.
        *body = tidied.into_text();
    }
}

/// Says whether the body is valid JSON.
fn draw_check(ui: &mut egui::Ui, check: Check) {
    let message: egui::RichText = match check {
        Check::Empty => egui::RichText::new(""),
        Check::Valid => egui::RichText::new("Valid JSON").weak(),
        Check::Invalid(problem) => egui::RichText::new(problem).color(theme::FAILURE),
    };

    // `truncate` cuts a long message short with "…". Hovering shows it all.
    ui.add(egui::Label::new(message).truncate());
}

fn check_json(text: &str) -> Check {
    if text.trim().is_empty() {
        return Check::Empty;
    }

    // A `Result` is either `Ok` with a value or `Err` with what went wrong. Rust
    // has no exceptions, so this is how a function says it failed. A `RawValue`
    // checks that the text is JSON without building anything from it.
    let checked: Result<&RawValue, serde_json::Error> = serde_json::from_str(text);

    match checked {
        Ok(_) => Check::Valid,
        Err(error) => Check::Invalid(where_and_what(&error)),
    }
}

/// The error with its position first, so that survives if the line is cut short.
fn where_and_what(error: &serde_json::Error) -> String {
    // As written by `serde_json`, the position comes last.
    let message: String = error.to_string();
    let reason: &str = message
        .rsplit_once(" at line ")
        .map_or(message.as_str(), |(reason, _)| reason);

    format!("Line {}, column {}: {reason}", error.line(), error.column())
}
