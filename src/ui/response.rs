// Only the response uses these, so they are in `src/ui/response/`.
pub mod copy_button;
mod details_view;
mod line_view;
pub mod raw_view;
mod reply_text;
mod tall_scroll;

use eframe::egui;
use http::{HeaderMap, header};

use crate::performance::Performance;
use crate::performance::timings::Part;
use crate::sending::client::{CallState, Content, Reply};
use crate::text_lines::TextLines;
use crate::tidy::Tidied;
use crate::ui::response::copy_button::CopyButton;
use crate::ui::tabs;
use crate::ui::text_area::{self, Look};

/// The tabs above the response. egui draws everything afresh each time, so which
/// one is selected is ours to remember, and the app does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Body,
    Headers,
    Details,
}

/// How the response body is to be shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    // Exactly what the server wrote.
    Raw,
    // With line breaks and indents.
    Tidy,
    // As `Tidy`, in colour. Anything but JSON looks as in `Tidy`.
    #[default]
    Json,
}

/// What goes in the response body area. Every kind borrows from the call state,
/// which the lifetime `'a` tells the compiler.
enum Shown<'a> {
    // A short message of ours, drawn whole in a text box.
    Text(&'a str),
    // The reply as it arrived, wrapped to fit.
    Wrapped(&'a str),
    // Drawn a line at a time, in colour or not.
    Lines(&'a TextLines, Look),
}

impl Format {
    /// The view that suits a reply, going by its `Content-Type`.
    pub fn suiting(headers: &HeaderMap) -> Format {
        let content_type: &str = headers
            .get(header::CONTENT_TYPE)
            // `and_then` runs only if there is a header, and may itself give
            // `None`, here when the value isn't plain text.
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();

        // `text/html; charset=utf-8` is of the kind `text/html`.
        let kind: String = content_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();

        // A `+json` or `+xml` ending marks a special sort of JSON or XML, such
        // as `application/problem+json`.
        if kind.ends_with("/json") || kind.ends_with("+json") {
            Format::Json
        } else if kind == "text/html" || kind.ends_with("/xml") || kind.ends_with("+xml") {
            Format::Tidy
        } else {
            Format::Raw
        }
    }
}

/// Draws the response side, and gives back which timing that belongs to. `None`
/// means the body's tab had no reply body to draw.
pub fn show(
    ui: &mut egui::Ui,
    selected_tab: &mut Tab,
    selected_format: &mut Format,
    call_state: &CallState,
    reply_number: u64,
    copy_button: &mut CopyButton,
    performance: &Performance<'_>,
) -> Option<Part> {
    // Before the body is chosen, so that a click on a format shows it in this
    // same redraw, and the app's timing is filed under what was drawn.
    draw_tab_row(ui, selected_tab, selected_format);

    // `match` will not compile until every case is handled. The names in
    // brackets take out the data that case carries, and `_` ignores it.
    // Each case gives back three things, which fill the three names on the left.
    let (status, body, body_part): (String, Shown<'_>, Option<Part>) = match call_state {
        CallState::NotSent => (String::new(), Shown::Text(""), None),
        CallState::Waiting(_) => (String::from("Waiting for a reply…"), Shown::Text(""), None),
        CallState::Replied(reply) => {
            let (body, part): (Shown<'_>, Option<Part>) =
                shown_body(&reply.content, *selected_format);
            (reply.status.to_string(), body, part)
        }
        CallState::Failed(message) => (String::from("Request failed"), Shown::Text(message), None),
    };

    // Only the body's tab has it, as only there is a view chosen.
    let to_copy: Option<&str> = match selected_tab {
        Tab::Body => text_to_copy(call_state, &body),
        Tab::Headers | Tab::Details => None,
    };

    // Bottom up, so the status bar takes its space first and the content gets
    // what is left. The Call button does the same from right to left.
    let bottom_up: egui::Layout = egui::Layout::bottom_up(egui::Align::Min);
    ui.with_layout(bottom_up, |ui| {
        draw_status_bar(ui, &status, to_copy, copy_button);

        // Back to the usual direction for what sits above the bar.
        let top_down: egui::Layout = egui::Layout::top_down(egui::Align::Min);
        ui.with_layout(top_down, |ui| match selected_tab {
            Tab::Body => draw_body(ui, body, reply_number),
            Tab::Headers => draw_headers(ui, call_state),
            Tab::Details => draw_details(ui, call_state, performance),
        });
    });

    // Asked after drawing, as a click on a tab changes what was drawn.
    match selected_tab {
        Tab::Body => body_part,
        Tab::Headers => Some(Part::ResponseHeaders),
        Tab::Details => Some(Part::ResponseDetails),
    }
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
        ui.radio_value(selected_format, Format::Tidy, "Tidy");
        ui.radio_value(selected_format, Format::Raw, "Raw");
    });
}

/// The reply's body as the chosen view shows it, or `None` if there is no body
/// to copy. What we say in its place isn't offered.
// With two references coming in, Rust can't guess which the answer borrows
// from, so here the lifetime `'a` has to be written.
fn text_to_copy<'a>(call_state: &CallState, body: &Shown<'a>) -> Option<&'a str> {
    let CallState::Replied(reply) = call_state else {
        return None;
    };
    if matches!(reply.content, Content::TooLarge) {
        return None;
    }

    let text: &'a str = match body {
        Shown::Text(text) | Shown::Wrapped(text) => text,
        Shown::Lines(lines, _) => lines.text(),
    };

    // `then_some` gives `Some` if true, so an empty body leaves the clipboard be.
    (!text.is_empty()).then_some(text)
}

/// The dark bar under the response, holding the response code and message, and
/// the Copy button.
fn draw_status_bar(
    ui: &mut egui::Ui,
    status: &str,
    to_copy: Option<&str>,
    copy_button: &mut CopyButton,
) {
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

            // Right to left, so the button takes its space first and the status
            // gets the rest.
            let right_to_left: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right_to_left, |ui| {
                if let Some(text) = to_copy {
                    copy_button.show(ui, text);
                }

                let left_to_right: egui::Layout = egui::Layout::left_to_right(egui::Align::Center);
                // `truncate` cuts a long status short with "…". Hovering shows
                // it all.
                ui.with_layout(left_to_right, |ui| {
                    ui.add(egui::Label::new(status).truncate());
                });
            });
        });
    });
}

fn draw_body(ui: &mut egui::Ui, body: Shown<'_>, reply_number: u64) {
    match body {
        Shown::Text(text) => draw_text(ui, text),
        Shown::Wrapped(text) => raw_view::show(ui, text, reply_number),
        Shown::Lines(lines, look) => line_view::show(ui, lines, look, reply_number),
    }
}

fn draw_text(ui: &mut egui::Ui, text: &str) {
    // egui asks for a `&mut` to something holding text. The text behind a `&str`
    // can't be changed, so given one, egui makes the area read-only. The text
    // can still be selected and copied.
    let mut read_only_text: &str = text;
    text_area::show(ui, "response", "", &mut read_only_text, Look::Plain);
}

/// What goes in the body area, and the timing that drawing it belongs to, which
/// goes by what is drawn rather than by which view is chosen.
fn shown_body(content: &Content, format: Format) -> (Shown<'_>, Option<Part>) {
    match content {
        // `..` ignores the other fields. Matching on a pair looks at both at
        // once, and the first arm that fits is the one taken.
        Content::Read { text, tidied, .. } => match (format, tidied) {
            (Format::Json, Some(Tidied::Json(lines))) => {
                (Shown::Lines(lines, Look::Json), Some(Part::ResponseJson))
            }
            (Format::Tidy, Some(Tidied::Json(lines)))
            | (Format::Tidy | Format::Json, Some(Tidied::Markup(lines))) => {
                (Shown::Lines(lines, Look::Plain), Some(Part::ResponseTidy))
            }
            // Raw, or nothing tidied: the text as it arrived. With none, there
            // is nothing to time.
            (Format::Raw, _) | (_, None) => {
                let part: Option<Part> = (!text.is_empty()).then_some(Part::ResponseRaw);
                (Shown::Wrapped(text), part)
            }
        },
        Content::TooLarge => (
            Shown::Text("The reply is larger than 10 MB, so it isn't shown."),
            None,
        ),
    }
}

fn draw_headers(ui: &mut egui::Ui, call_state: &CallState) {
    // Empty until there is a reply.
    let text: String = if let CallState::Replied(reply) = call_state {
        reply_text::headers(reply)
    } else {
        String::new()
    };

    let mut read_only_text: &str = &text;
    text_area::show(ui, "headers", "", &mut read_only_text, Look::Plain);
}

fn draw_details(ui: &mut egui::Ui, call_state: &CallState, performance: &Performance<'_>) {
    let reply: Option<&Reply> = match call_state {
        CallState::Replied(reply) => Some(reply),
        CallState::NotSent | CallState::Waiting(_) | CallState::Failed(_) => None,
    };

    details_view::show(ui, reply, performance);
}
