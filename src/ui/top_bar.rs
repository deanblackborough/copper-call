use eframe::egui;
use http::Method;

use crate::ui::theme;

// `&[Method]` is a "slice": a view of a list, with no length written in the type.
const METHODS: &[Method] = &[
    Method::GET,
    Method::POST,
    Method::PUT,
    Method::PATCH,
    Method::DELETE,
    Method::HEAD,
    Method::OPTIONS,
];

/// Draws the method selector, URL field and Call button in one row.
/// Returns `true` when Call has just been clicked.
pub fn show(ui: &mut egui::Ui, method: &mut Method, url: &mut String, can_call: bool) -> bool {
    // `|ui| { ... }` is a closure. egui runs it to fill the row, and unlike a
    // plain function it can use `method` and `url` from the code around it.
    ui.horizontal(|ui| {
        draw_method_selector(ui, method);
        draw_url_and_call_button(ui, url, can_call)
    })
    .inner
}

fn draw_method_selector(ui: &mut egui::Ui, selected: &mut Method) {
    // egui tells widgets apart by an id. "method" is what this one's is made from.
    let combo_box: egui::ComboBox = egui::ComboBox::from_id_salt("method");

    let response: egui::Response = combo_box
        .selected_text(selected.as_str())
        .show_ui(ui, |ui| {
            for method in METHODS {
                // Stores a copy of `method` in `selected` when clicked.
                // `Method` is not copied automatically, so we `clone` it.
                ui.selectable_value(selected, method.clone(), method.as_str());
            }
        })
        .response;

    // A screen reader needs a name for the dropdown, which has no visible label.
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label("HTTP method"));
}

fn draw_url_and_call_button(ui: &mut egui::Ui, url: &mut String, can_call: bool) -> bool {
    // Right to left, so the button takes its space first and the URL field
    // gets everything that is left.
    let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

    ui.with_layout(layout, |ui| {
        // `clicked` is true only for the redraw in which the click happens.
        // A disabled button is greyed out and cannot be clicked.
        // Filled like the main action in Prune.
        let call_button: egui::Button<'_> = egui::Button::new("Call").fill(theme::ACCENT);
        let call_clicked: bool = ui.add_enabled(can_call, call_button).clicked();

        // `url` is a `&mut String`, so typing changes the app's own text.
        let url_field: egui::TextEdit<'_> = egui::TextEdit::singleline(url)
            .hint_text("https://example.com")
            // Keeps the text in the middle of the box; this theme puts it at the top.
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(f32::INFINITY);
        ui.add(url_field);

        // No `;`, so this is the closure's value.
        call_clicked
    })
    .inner
}
