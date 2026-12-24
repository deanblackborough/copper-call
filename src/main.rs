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

fn main() -> eframe::Result<()> {
    let app_name: &str = "Copper Call";
    let native_options: eframe::NativeOptions = eframe::NativeOptions::default();

    // The function that builds our app. We hand it over without calling it:
    // eframe calls it once, when it is ready.
    // `Box::new` puts it on the heap, which is the form `run_native` asks for.
    let app_creator: eframe::AppCreator = Box::new(create_app);

    eframe::run_native(app_name, native_options, app_creator)
}

/// eframe passes in a `CreationContext` holding setup information. We don't need
/// it yet, so its name starts with `_`.
fn create_app(
    _creation_context: &eframe::CreationContext<'_>,
) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
    let app: CopperCallApp = CopperCallApp {
        method: Method::GET,
        url: String::new(),
        request_body: String::new(),
        response_body: String::new(),
    };

    // `Ok` means "this worked". `Box::new` moves the app to the heap, where
    // eframe can hold it as "any type that is an `eframe::App`" (`dyn`).
    Ok(Box::new(app))
}

struct CopperCallApp {
    method: Method,
    // `String` is text we own and can change. `&str` is only a view of text.
    url: String,
    request_body: String,
    response_body: String,
}

impl CopperCallApp {
    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        // `|ui| { ... }` is a closure. egui runs it to fill the row, and unlike a
        // plain function it can use `self` from the code around it.
        ui.horizontal(|ui| {
            self.draw_method_selector(ui);
            self.draw_url_and_call_button(ui);
        });
    }

    fn draw_method_selector(&mut self, ui: &mut egui::Ui) {
        // egui tells widgets apart by an id. "method" is what this one's is made from.
        let combo_box: egui::ComboBox = egui::ComboBox::from_id_salt("method");

        combo_box
            .selected_text(self.method.as_str())
            .show_ui(ui, |ui| {
                for method in METHODS {
                    // Stores a copy of `method` in `self.method` when clicked.
                    // `Method` is not copied automatically, so we `clone` it.
                    ui.selectable_value(&mut self.method, method.clone(), method.as_str());
                }
            });
    }

    fn draw_url_and_call_button(&mut self, ui: &mut egui::Ui) {
        // Right to left, so the button takes its space first and the URL field
        // gets everything that is left.
        let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);

        ui.with_layout(layout, |ui| {
            // A button returns a `Response` saying what happened to it, and Rust
            // warns if that is ignored. The `_` says we are not using it yet.
            let _response: egui::Response = ui.button("Call");

            // `&mut self.url` lends the text to the field, so typing changes it.
            let url_field: egui::TextEdit<'_> = egui::TextEdit::singleline(&mut self.url)
                .hint_text("https://example.com")
                .desired_width(f32::INFINITY);
            ui.add(url_field);
        });
    }

    fn draw_request_and_response(&mut self, ui: &mut egui::Ui) {
        // Splits the space into two equal columns, and gives each its own name.
        ui.columns_const(|[left, right]: &mut [egui::Ui; 2]| {
            draw_text_area(left, "request", "Request body", &mut self.request_body);

            // A `&str` cannot be changed, so this area is read-only. Its text
            // can still be selected and copied.
            let mut response: &str = &self.response_body;
            draw_text_area(right, "response", "Response", &mut response);
        });
    }
}

// `impl Trait for Type` supplies what the `eframe::App` trait requires of us.
impl eframe::App for CopperCallApp {
    /// eframe calls this every time the window needs to be redrawn.
    ///
    /// `&mut self` is short for `self: &mut Self`: a borrowed `CopperCallApp`
    /// that we are allowed to change.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Panels claim space in the order they are added. The central panel
        // takes whatever is left, so it must come last.
        let top_bar: egui::Panel = egui::Panel::top("top_bar");
        top_bar.show(ui, |ui| self.draw_top_bar(ui));

        let central_panel: egui::CentralPanel = egui::CentralPanel::default();
        central_panel.show(ui, |ui| self.draw_request_and_response(ui));
    }
}

/// A scrolling text area that fills the space it is given.
fn draw_text_area(
    ui: &mut egui::Ui,
    id: &str,
    hint: &'static str,
    // Accepts any type with the `TextBuffer` trait, so one function serves both
    // the editable area and the read-only one.
    text: &mut dyn egui::TextBuffer,
) {
    // `Vec2` is a pair of numbers, here the width and height still free.
    let size: egui::Vec2 = ui.available_size();

    // Each scroll area needs its own id, or egui cannot tell them apart.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical().id_salt(id);

    scroll_area.show(ui, |ui| {
        let text_area: egui::TextEdit<'_> = egui::TextEdit::multiline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .min_size(size)
            // egui draws no background behind read-only text unless asked.
            .background_color(ui.visuals().text_edit_bg_color());
        ui.add(text_area);
    });
}
