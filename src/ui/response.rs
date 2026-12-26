use std::borrow::Cow;

use eframe::egui;
use http::HeaderMap;

use crate::client::{CallState, Reply};
use crate::ui::{tabs, text_area};

/// The tabs above the response. The app keeps which one is selected, because
/// egui draws everything afresh each time and remembers nothing of ours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Body,
    Headers,
    Details,
}

/// How the response body is to be shown. Choosing one does nothing yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    Raw,
    #[default]
    Json,
}

pub fn show(
    ui: &mut egui::Ui,
    selected_tab: &mut Tab,
    selected_format: &mut Format,
    call_state: &CallState,
) {
    // `match` will not compile until every case is handled. The names in
    // brackets take out the data that case carries, and `_` ignores it.
    // Each case gives back a pair, which fills the two names on the left.
    let (status, body): (String, &str) = match call_state {
        CallState::NotSent => (String::new(), ""),
        CallState::Waiting(_) => (String::from("Waiting for a reply…"), ""),
        CallState::Replied(reply) => (reply.status.to_string(), &reply.body),
        CallState::Failed(message) => (String::from("Request failed"), message),
    };

    draw_tab_row(ui, selected_tab, selected_format);

    // Bottom up, so the status bar takes its space first and the content gets
    // what is left. The Call button does the same from right to left.
    let bottom_up: egui::Layout = egui::Layout::bottom_up(egui::Align::Min);
    ui.with_layout(bottom_up, |ui| {
        draw_status_bar(ui, &status);

        // Back to the usual direction for what sits above the bar.
        let top_down: egui::Layout = egui::Layout::top_down(egui::Align::Min);
        ui.with_layout(top_down, |ui| match selected_tab {
            Tab::Body => draw_body(ui, body),
            Tab::Headers => draw_headers(ui, call_state),
            // Nothing to show here yet.
            Tab::Details => {}
        });
    });
}

fn draw_tab_row(ui: &mut egui::Ui, selected_tab: &mut Tab, selected_format: &mut Format) {
    ui.horizontal(|ui| {
        tabs::show(ui, selected_tab, Tab::Body, "Response");
        tabs::show(ui, selected_tab, Tab::Headers, "Headers");
        tabs::show(ui, selected_tab, Tab::Details, "Details");

        // The formats only apply to the response body.
        if *selected_tab == Tab::Body {
            draw_format_choice(ui, selected_format);
        }
    });
}

fn draw_format_choice(ui: &mut egui::Ui, selected_format: &mut Format) {
    // Right to left, so these sit against the far edge. That also means the
    // first one added is the furthest right.
    let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

    ui.with_layout(layout, |ui| {
        // Each is filled in while `selected_format` equals its value, and
        // clicking it stores that value.
        ui.radio_value(selected_format, Format::Json, "JSON");
        ui.radio_value(selected_format, Format::Raw, "Raw");
    });
}

/// The dark bar under the response, holding the response code and message.
fn draw_status_bar(ui: &mut egui::Ui, status: &str) {
    // A `Frame` is a background, border and margin around what is drawn inside.
    let frame: egui::Frame = egui::Frame::new()
        // Darker than the text boxes, like Prune's status bar, so it doesn't
        // look like somewhere to type.
        .fill(ui.visuals().panel_fill)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(ui.visuals().widgets.noninteractive.corner_radius)
        // Room at the left and right, lining the text up with the body above.
        .inner_margin(egui::Margin::symmetric(12, 0));

    frame.show(ui, |ui| {
        // A row is as tall as a button, so the bar keeps its height when empty.
        ui.horizontal(|ui| {
            // Without this the bar would only be as wide as its text.
            ui.set_min_width(ui.available_width());
            // `truncate` cuts a long status short with "…". Hovering shows it all.
            ui.add(egui::Label::new(status).truncate());
        });
    });
}

fn draw_body(ui: &mut egui::Ui, body: &str) {
    // A `&str` cannot be changed, so this area is read-only. Its text can still
    // be selected and copied.
    let mut read_only_body: &str = body;
    text_area::show(ui, "response", "", &mut read_only_body);
}

fn draw_headers(ui: &mut egui::Ui, call_state: &CallState) {
    // Empty until there is a reply.
    let text: String = if let CallState::Replied(reply) = call_state {
        headers_text(reply)
    } else {
        String::new()
    };

    let mut read_only_text: &str = &text;
    text_area::show(ui, "headers", "", &mut read_only_text);
}

fn headers_text(reply: &Reply) -> String {
    let mut text: String = String::from("Reply headers\n");
    add_header_lines(&mut text, &reply.reply_headers);

    text.push_str("\nSent headers\n");
    if let Some(url) = &reply.redirected_to {
        text.push_str(&format!("(for the first address; redirected to {url})\n"));
    }
    add_header_lines(&mut text, &reply.sent_headers);

    text
}

fn add_header_lines(text: &mut String, headers: &HeaderMap) {
    for (name, value) in headers {
        // A header's value is bytes, which may not be UTF-8. A `Cow` is text that
        // is only copied if something had to be replaced, and borrowed if not.
        let value: Cow<'_, str> = String::from_utf8_lossy(value.as_bytes());
        text.push_str(&format!("{name}: {value}\n"));
    }
}
