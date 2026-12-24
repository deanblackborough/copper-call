use eframe::egui;

use crate::client::CallState;
use crate::ui::text_area;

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
            // Nothing to show in these yet. `|` means "or".
            Tab::Headers | Tab::Details => {}
        });
    });
}

fn draw_tab_row(ui: &mut egui::Ui, selected_tab: &mut Tab, selected_format: &mut Format) {
    ui.horizontal(|ui| {
        draw_tab(ui, selected_tab, Tab::Body, "Response");
        draw_tab(ui, selected_tab, Tab::Headers, "Headers");
        draw_tab(ui, selected_tab, Tab::Details, "Details");

        // The formats only apply to the response body.
        if *selected_tab == Tab::Body {
            draw_format_choice(ui, selected_format);
        }
    });
}

fn draw_tab(ui: &mut egui::Ui, selected_tab: &mut Tab, tab: Tab, label: &str) {
    // `*` follows the reference to the value it points at, to compare it.
    let is_selected: bool = *selected_tab == tab;

    // Filled even when not selected, and without a border, like Prune's tabs.
    let button: egui::Button<'_> = egui::Button::selectable(is_selected, label)
        .frame_when_inactive(true)
        .stroke(egui::Stroke::NONE);

    if ui.add(button).clicked() {
        *selected_tab = tab;
    }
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
