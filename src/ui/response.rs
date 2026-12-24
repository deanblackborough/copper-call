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

pub fn show(ui: &mut egui::Ui, selected_tab: &mut Tab, call_state: &CallState) {
    // `match` will not compile until every case is handled. The names in
    // brackets take out the data that case carries, and `_` ignores it.
    // Each case gives back a pair, which fills the two names on the left.
    let (status, body): (String, &str) = match call_state {
        CallState::NotSent => (String::new(), ""),
        CallState::Waiting(_) => (String::from("Waiting for a reply…"), ""),
        CallState::Replied(reply) => (reply.status.to_string(), &reply.body),
        CallState::Failed(message) => (String::from("Request failed"), message),
    };

    draw_tab_row(ui, selected_tab, &status);

    match selected_tab {
        Tab::Body => draw_body(ui, body),
        // Nothing to show in these yet. `|` means "or".
        Tab::Headers | Tab::Details => {}
    }
}

fn draw_tab_row(ui: &mut egui::Ui, selected_tab: &mut Tab, status: &str) {
    ui.horizontal(|ui| {
        draw_tab(ui, selected_tab, Tab::Body, "Response");
        draw_tab(ui, selected_tab, Tab::Headers, "Headers");
        draw_tab(ui, selected_tab, Tab::Details, "Details");

        // Right to left, so the status sits against the far edge.
        let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(layout, |ui| {
            // `truncate` cuts a long status short with "…" so it never runs
            // over the tabs. Hovering shows all of it.
            ui.add(egui::Label::new(status).truncate());
        });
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

fn draw_body(ui: &mut egui::Ui, body: &str) {
    // A `&str` cannot be changed, so this area is read-only. Its text can still
    // be selected and copied.
    let mut read_only_body: &str = body;
    text_area::show(ui, "response", "", &mut read_only_body);
}
