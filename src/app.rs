use eframe::egui;
use http::Method;

// `crate` means the top of this project, so this is `src/ui/` from anywhere.
use crate::ui::{request, response, top_bar};

// `Default` builds the struct from each field's own default value: empty text,
// and `GET` for a `Method`.
#[derive(Default)]
pub struct CopperCallApp {
    method: Method,
    // `String` is text we own and can change. `&str` is only a view of text.
    url: String,
    request_body: String,
    response_body: String,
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
        let top_panel: egui::Panel = egui::Panel::top("top_bar");
        top_panel.show(ui, |ui| top_bar::show(ui, &mut self.method, &mut self.url));

        let central_panel: egui::CentralPanel = egui::CentralPanel::default();
        central_panel.show(ui, |ui| {
            // Splits the space into two equal columns, and names each one.
            ui.columns_const(|[left, right]: &mut [egui::Ui; 2]| {
                request::show(left, &mut self.request_body);
                response::show(right, &self.response_body);
            });
        });
    }
}
