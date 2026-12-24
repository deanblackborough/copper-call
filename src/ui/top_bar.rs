use eframe::egui;
use http::Method;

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
pub fn show(ui: &mut egui::Ui, method: &mut Method, url: &mut String) {
    // `|ui| { ... }` is a closure. egui runs it to fill the row, and unlike a
    // plain function it can use `method` and `url` from the code around it.
    ui.horizontal(|ui| {
        draw_method_selector(ui, method);
        draw_url_and_call_button(ui, url);
    });
}

fn draw_method_selector(ui: &mut egui::Ui, selected: &mut Method) {
    // egui tells widgets apart by an id. "method" is what this one's is made from.
    let combo_box: egui::ComboBox = egui::ComboBox::from_id_salt("method");

    combo_box
        .selected_text(selected.as_str())
        .show_ui(ui, |ui| {
            for method in METHODS {
                // Stores a copy of `method` in `selected` when clicked.
                // `Method` is not copied automatically, so we `clone` it.
                ui.selectable_value(selected, method.clone(), method.as_str());
            }
        });
}

fn draw_url_and_call_button(ui: &mut egui::Ui, url: &mut String) {
    // Right to left, so the button takes its space first and the URL field
    // gets everything that is left.
    let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

    ui.with_layout(layout, |ui| {
        // A button returns a `Response` saying what happened to it, and Rust
        // warns if that is ignored. The `_` says we are not using it yet.
        let _response: egui::Response = ui.button("Call");

        // `url` is a `&mut String`, so typing changes the app's own text.
        let url_field: egui::TextEdit<'_> = egui::TextEdit::singleline(url)
            .hint_text("https://example.com")
            .desired_width(f32::INFINITY);
        ui.add(url_field);
    });
}
