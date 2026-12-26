use eframe::egui;
use serde_json::value::RawValue;

use crate::client::BodyFormat;
use crate::header_rows::HeaderRow;
use crate::tidy;
use crate::ui::{header_editor, tabs, text_area, theme};

/// The tabs above the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Body,
    Headers,
    Authentication,
}

/// What the JSON check found in the body.
enum Check {
    Empty,
    Valid,
    // Says what is wrong, and where.
    Invalid(String),
}

pub fn show(
    ui: &mut egui::Ui,
    selected_tab: &mut Tab,
    selected_format: &mut BodyFormat,
    body: &mut String,
    headers: &mut Vec<HeaderRow>,
) {
    draw_tab_row(ui, selected_tab, selected_format, body);

    match selected_tab {
        Tab::Body => draw_body(ui, *selected_format, body),
        Tab::Headers => header_editor::show(ui, headers),
        // Nothing to show here yet.
        Tab::Authentication => {}
    }
}

fn draw_tab_row(
    ui: &mut egui::Ui,
    selected_tab: &mut Tab,
    selected_format: &mut BodyFormat,
    body: &mut String,
) {
    // A row as tall as the response tabs, so the two sides start level.
    ui.horizontal(|ui| {
        tabs::show(ui, selected_tab, Tab::Body, "Request");
        tabs::show(ui, selected_tab, Tab::Headers, "Headers");
        // The short name leaves room for the choice and button beside it.
        tabs::show(ui, selected_tab, Tab::Authentication, "Auth");

        // The formats only apply to the request body.
        if *selected_tab == Tab::Body {
            draw_format_choice(ui, selected_format, body);
        }
    });
}

fn draw_format_choice(ui: &mut egui::Ui, selected_format: &mut BodyFormat, body: &mut String) {
    // Right to left, like the choice above the response.
    let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

    ui.with_layout(layout, |ui| {
        ui.radio_value(selected_format, BodyFormat::Json, "JSON");
        ui.radio_value(selected_format, BodyFormat::Raw, "Raw");

        if *selected_format == BodyFormat::Json {
            draw_format_button(ui, body);
        }
    });
}

/// Lays the body out with line breaks and indents. It changes the text itself,
/// so it only happens when asked for.
fn draw_format_button(ui: &mut egui::Ui, body: &mut String) {
    let can_format: bool = matches!(check_json(body), Check::Valid);
    let button: egui::Button<'_> = egui::Button::new("Format");
    let clicked: bool = ui.add_enabled(can_format, button).clicked();

    // `&& let` goes on only if there is a value. `tidy` gives `None` for JSON
    // with nothing to indent, such as a lone number.
    if clicked && let Some(tidied) = tidy::tidy(body) {
        // `body` is a `&mut String`: `*` replaces the text it points at.
        *body = tidied;
    }
}

fn draw_body(ui: &mut egui::Ui, format: BodyFormat, body: &mut String) {
    match format {
        BodyFormat::Raw => text_area::show(ui, "request", "Request body", body),
        BodyFormat::Json => {
            // Bottom up, so the check takes its line first and the text area
            // gets what is left.
            let bottom_up: egui::Layout = egui::Layout::bottom_up(egui::Align::Min);
            ui.with_layout(bottom_up, |ui| {
                draw_check(ui, check_json(body));

                let top_down: egui::Layout = egui::Layout::top_down(egui::Align::Min);
                ui.with_layout(top_down, |ui| {
                    text_area::show(ui, "request", "Request body", body);
                });
            });
        }
    }
}

/// One line saying whether the body is valid JSON.
fn draw_check(ui: &mut egui::Ui, check: Check) {
    // A row keeps its height when empty, so the text area doesn't jump.
    ui.horizontal(|ui| {
        ui.set_min_width(ui.available_width());

        let message: egui::RichText = match check {
            Check::Empty => egui::RichText::new(""),
            Check::Valid => egui::RichText::new("Valid JSON").weak(),
            Check::Invalid(problem) => {
                egui::RichText::new(format!("Not valid JSON: {problem}")).color(theme::FAILURE)
            }
        };

        // `truncate` cuts a long message short with "…". Hovering shows it all.
        ui.add(egui::Label::new(message).truncate());
    });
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
        Err(error) => Check::Invalid(error.to_string()),
    }
}
