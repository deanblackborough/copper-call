// The list under the address field, in `src/ui/top_bar/`. It is `pub` because
// the app keeps its state from one redraw to the next.
pub mod url_suggestions;

use eframe::egui;
use http::Method;

// `self` means this module.
use self::url_suggestions::Suggestions;
use crate::history::History;
use crate::request::url_parts::{self, Scheme};
use crate::ui::{text_area, theme};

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

// ⌘Return on a Mac, and Ctrl+Return elsewhere: egui calls both keys `COMMAND`.
const SEND_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Enter);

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

/// How the two buttons are to be.
pub struct Buttons {
    // `false` while a call is waiting.
    pub can_call: bool,
    pub curl: CurlButton,
}

/// Draws the method and scheme selectors, address field and buttons in one row.
/// A call is asked for by clicking Call, pressing Enter in the address field, or
/// pressing ⌘Return anywhere. Typing in the field offers matching URLs from the
/// history.
pub fn show(
    ui: &mut egui::Ui,
    method: &mut Method,
    scheme: &mut Scheme,
    address: &mut String,
    buttons: &Buttons,
    history: &History,
    suggestions: &mut Suggestions,
) -> Option<Action> {
    // Asked before anything is drawn, so that no widget acts on the key as well.
    let shortcut_pressed: bool = take_send_shortcut(ui);

    // `|ui| { ... }` is a closure. egui runs it to fill the row, and unlike a
    // plain function it can use `method` and `address` from the code around it.
    ui.horizontal(|ui| {
        draw_method_selector(ui, method);
        draw_scheme_selector(ui, scheme);
        draw_address_and_buttons(
            ui,
            scheme,
            address,
            buttons,
            history,
            suggestions,
            shortcut_pressed,
        )
    })
    .inner
}

/// Whether ⌘Return has just been pressed, wherever the keyboard is. The key press
/// is used up, so nothing drawn later sees it.
fn take_send_shortcut(ui: &egui::Ui) -> bool {
    // A "modal" window, such as About, has the app to itself until it is closed.
    if ui.memory(|memory| memory.top_modal_layer().is_some()) {
        return false;
    }

    ui.input_mut(|input| input.consume_shortcut(&SEND_SHORTCUT))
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
    buttons: &Buttons,
    history: &History,
    suggestions: &mut Suggestions,
    shortcut_pressed: bool,
) -> Option<Action> {
    // Right to left, so the buttons take their space first and the address field
    // gets everything that is left.
    let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

    ui.with_layout(layout, |ui| {
        // `clicked` is true only for the redraw in which the click happens.
        // A disabled button is greyed out and cannot be clicked.
        // Filled like the main action in Prune.
        let call_button: egui::Button<'_> = egui::Button::new("Call").fill(theme::ACCENT);
        let call_clicked: bool = ui.add_enabled(buttons.can_call, call_button).clicked();
        let curl_clicked: bool = draw_curl_button(ui, &buttons.curl);

        // Before the field is drawn, so that it never sees the keys meant for
        // the list of suggestions.
        let chosen_by_key: Option<String> = suggestions.handle_keys(ui);

        // The field is given an id of our own, so that it can be asked about
        // before it is drawn.
        let field_id: egui::Id = egui::Id::unique("address");
        trim_pasted_text(ui, field_id);

        // `address` is a `&mut String`, so typing changes the app's own text.
        let address_field: egui::TextEdit<'_> = egui::TextEdit::singleline(address)
            .id(field_id)
            .hint_text("example.com")
            // Keeps the text in the middle of the box; this theme puts it at the top.
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(f32::INFINITY)
            // The keys the field keeps to itself. With `escape`, Escape closes
            // the list without also taking the keyboard from the field.
            .event_filter(egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                tab: false,
                escape: suggestions.is_open(),
            });
        // `show` instead of `ui.add`, because it also tells us where the cursor is.
        let output: egui::text_edit::TextEditOutput = address_field.show(ui);
        // What the field did, copied because `output` is handed on below.
        let field: egui::Response = output.response.response.clone();

        // A one-line field gives up the keyboard when Enter is pressed. So "it
        // just lost focus, and Enter went down" means Enter was pressed in it.
        let enter_pressed: bool =
            field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if enter_pressed {
            // Puts the cursor back, so that Enter can be pressed again.
            field.request_focus();
        }

        // `changed` is true for the redraw in which text was typed or pasted.
        if field.changed() {
            take_scheme_from_field(ui, output, address, scheme);
            let current: String = url_parts::full_url(*scheme, address);
            suggestions.offer(history.urls_matching(address, &current, url_suggestions::LIMIT));
        }

        // `or` falls back to the second if the first is `None`.
        let chosen: Option<String> = suggestions.show(&field).or(chosen_by_key);
        let was_chosen: bool = chosen.is_some();
        if let Some(url) = chosen {
            fill_field(ui, &field, url, address, scheme);
        }

        // Either key asks for what is typed to be sent.
        let key_pressed: bool = enter_pressed || shortcut_pressed;

        // The list goes once one is chosen, once a key has asked to send what is
        // there, or once the keyboard is somewhere else.
        if was_chosen || key_pressed || (suggestions.is_open() && !field.has_focus()) {
            suggestions.close();
            // It may have been drawn already, so draw again without it.
            ui.ctx().request_repaint();
        }

        // A key must not get round the disabled button while a call is waiting.
        // No `;`, so the `if` is the closure's value.
        if call_clicked || (key_pressed && buttons.can_call) {
            Some(Action::Call)
        } else if curl_clicked {
            Some(Action::CopyCurl)
        } else {
            None
        }
    })
    .inner
}

/// Takes spaces and line breaks off the ends of text pasted into the field. A
/// copied line often ends with a line break, which the field turns into a space,
/// and that space is left in the middle of the URL once more is added after it.
fn trim_pasted_text(ui: &egui::Ui, field_id: egui::Id) {
    // A paste goes to whatever has the keyboard, so other fields' are left alone.
    if !ui.memory(|memory| memory.has_focus(field_id)) {
        return;
    }

    // `events` is what has happened since the last redraw. Changing it here
    // changes what the field is about to be given.
    ui.input_mut(|input| {
        for event in &mut input.events {
            if let egui::Event::Paste(text) = event {
                *text = text.trim().to_string();
            }
        }
    });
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

/// Puts a chosen URL in the field, ready to be sent or added to.
fn fill_field(
    ui: &egui::Ui,
    field: &egui::Response,
    url: String,
    address: &mut String,
    scheme: &mut Scheme,
) {
    *address = url;
    url_parts::take_scheme(address, scheme);
    // A click on the list takes the keyboard from the field, so give it back.
    field.request_focus();

    text_area::cursor_to_end(ui, field.id, address);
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
