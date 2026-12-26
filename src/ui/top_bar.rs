use eframe::egui;
use http::Method;

use crate::ui::theme;
use crate::url_parts::{self, Scheme};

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

/// What has just been asked for in the top row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Call,
    CopyCurl,
}

/// How the Copy curl button is to look.
pub enum CurlButton {
    Ready,
    // Has just been clicked.
    Copied,
    // Greyed out, with the reason shown when hovered.
    Blocked(String),
}

/// Draws the method and scheme selectors, address field and buttons in one row.
/// A call is asked for by clicking Call or pressing Enter in the address field.
pub fn show(
    ui: &mut egui::Ui,
    method: &mut Method,
    scheme: &mut Scheme,
    address: &mut String,
    can_call: bool,
    curl_button: &CurlButton,
) -> Option<Action> {
    // `|ui| { ... }` is a closure. egui runs it to fill the row, and unlike a
    // plain function it can use `method` and `address` from the code around it.
    ui.horizontal(|ui| {
        draw_method_selector(ui, method);
        draw_scheme_selector(ui, scheme);
        draw_address_and_buttons(ui, scheme, address, can_call, curl_button)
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

    name_for_screen_readers(ui, &response, "HTTP method");
}

fn draw_scheme_selector(ui: &mut egui::Ui, selected: &mut Scheme) {
    let combo_box: egui::ComboBox = egui::ComboBox::from_id_salt("scheme");

    let response: egui::Response = combo_box
        .selected_text(selected.prefix())
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, Scheme::Https, Scheme::Https.prefix());
            ui.selectable_value(selected, Scheme::Http, Scheme::Http.prefix());
        })
        .response;

    name_for_screen_readers(ui, &response, "URL scheme");
}

// A screen reader needs a name for a dropdown that has no visible label.
fn name_for_screen_readers(ui: &egui::Ui, response: &egui::Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

fn draw_address_and_buttons(
    ui: &mut egui::Ui,
    scheme: &mut Scheme,
    address: &mut String,
    can_call: bool,
    curl_button: &CurlButton,
) -> Option<Action> {
    // Right to left, so the buttons take their space first and the address field
    // gets everything that is left.
    let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

    ui.with_layout(layout, |ui| {
        // `clicked` is true only for the redraw in which the click happens.
        // A disabled button is greyed out and cannot be clicked.
        // Filled like the main action in Prune.
        let call_button: egui::Button<'_> = egui::Button::new("Call").fill(theme::ACCENT);
        let call_clicked: bool = ui.add_enabled(can_call, call_button).clicked();
        let curl_clicked: bool = draw_curl_button(ui, curl_button);

        // `address` is a `&mut String`, so typing changes the app's own text.
        let address_field: egui::TextEdit<'_> = egui::TextEdit::singleline(address)
            .hint_text("example.com")
            // Keeps the text in the middle of the box; this theme puts it at the top.
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(f32::INFINITY);
        // `show` instead of `ui.add`, because it also tells us where the cursor is.
        let output: egui::text_edit::TextEditOutput = address_field.show(ui);

        // A one-line field gives up the keyboard when Enter is pressed. So "it
        // just lost focus, and Enter went down" means Enter was pressed in it.
        let enter_pressed: bool =
            output.response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if enter_pressed {
            // Puts the cursor back, so that Enter can be pressed again.
            output.response.request_focus();
        }

        // `changed` is true for the redraw in which text was typed or pasted.
        if output.response.changed() {
            take_scheme_from_field(ui, output, address, scheme);
        }

        // Enter must not get round the disabled button while a call is waiting.
        // No `;`, so the `if` is the closure's value.
        if call_clicked || (enter_pressed && can_call) {
            Some(Action::Call)
        } else if curl_clicked {
            Some(Action::CopyCurl)
        } else {
            None
        }
    })
    .inner
}

/// Draws the button, and returns `true` when it has just been clicked.
fn draw_curl_button(ui: &mut egui::Ui, state: &CurlButton) -> bool {
    let label: &str = match state {
        CurlButton::Copied => "Copied",
        CurlButton::Ready | CurlButton::Blocked(_) => "Copy curl",
    };
    // Wide enough for either label, so the address field doesn't shift.
    let button: egui::Button<'_> = egui::Button::new(label).min_size(egui::vec2(104.0, 0.0));

    match state {
        CurlButton::Blocked(reason) => {
            ui.add_enabled(false, button).on_disabled_hover_text(reason);
            false
        }
        CurlButton::Ready | CurlButton::Copied => ui.add(button).clicked(),
    }
}

// Removing a typed or pasted scheme shortens the text from the front, so the
// cursor has to move back by the same amount or it lands mid-word.
fn take_scheme_from_field(
    ui: &egui::Ui,
    mut output: egui::text_edit::TextEditOutput,
    address: &mut String,
    scheme: &mut Scheme,
) {
    // `chars().count()` counts characters. `len()` would count bytes.
    let length_before: usize = address.chars().count();
    url_parts::take_scheme(address, scheme);
    let removed: usize = length_before - address.chars().count();

    if removed > 0
        && let Some(mut cursor) = output.cursor_range
    {
        // The two ends of a selection. They are equal when nothing is selected.
        cursor.primary -= removed;
        cursor.secondary -= removed;
        output.state.cursor.set_char_range(Some(cursor));
        // egui remembers the cursor between redraws under the field's id.
        output.state.store(ui.ctx(), output.response.id);
    }
}
