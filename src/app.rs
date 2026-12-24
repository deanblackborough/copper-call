use eframe::egui;
use http::Method;

// `crate` means the top of this project, so this is `src/ui/` from anywhere.
use crate::client::{CallState, Client};
use crate::ui::{request, response, style, top_bar};
use crate::url_parts::{self, Scheme};

// `Default` builds the struct from each field's own default value: empty text,
// `GET` for a `Method` and `Https` for a `Scheme`.
#[derive(Default)]
pub struct CopperCallApp {
    method: Method,
    scheme: Scheme,
    // The URL without its scheme.
    // `String` is text we own and can change. `&str` is only a view of text.
    address: String,
    request_body: String,
    request_tab: request::Tab,
    client: Client,
    call_state: CallState,
    response_tab: response::Tab,
    response_format: response::Format,
}

impl CopperCallApp {
    fn start_call(&mut self, context: &egui::Context) {
        // egui only redraws when something happens, so the other thread has to
        // ask for a redraw when the reply is in.
        let context: egui::Context = context.clone();
        let wake_window = move || context.request_repaint();

        // The thread gets its own copies, so you can keep editing while it works.
        let url: String = url_parts::full_url(self.scheme, &self.address);
        let receiver = self.client.send_in_background(
            self.method.clone(),
            url,
            self.request_body.clone(),
            wake_window,
        );
        self.call_state = CallState::Waiting(receiver);
    }
}

// `impl Trait for Type` supplies what the `eframe::App` trait requires of us.
impl eframe::App for CopperCallApp {
    /// eframe calls this before each redraw. It is the place for work that is
    /// not drawing.
    fn logic(&mut self, _context: &egui::Context, _frame: &mut eframe::Frame) {
        self.call_state.check_for_reply();
    }

    /// eframe calls this every time the window needs to be redrawn.
    ///
    /// `&mut self` is short for `self: &mut Self`: a borrowed `CopperCallApp`
    /// that we are allowed to change.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Panels claim space in the order they are added. The central panel
        // takes whatever is left, so it must come last.
        let top_panel: egui::Panel =
            egui::Panel::top("top_bar").frame(style::panel_frame(ui.style()));
        // One call at a time. `matches!` is true while we are in that case.
        let can_call: bool = !matches!(self.call_state, CallState::Waiting(_));

        // What the closure returns comes back in the `inner` field.
        let call_clicked: bool = top_panel
            .show(ui, |ui| {
                top_bar::show(
                    ui,
                    &mut self.method,
                    &mut self.scheme,
                    &mut self.address,
                    can_call,
                )
            })
            .inner;

        if call_clicked {
            self.start_call(ui.ctx());
        }

        let central_panel: egui::CentralPanel =
            egui::CentralPanel::default().frame(style::panel_frame(ui.style()));
        central_panel.show(ui, |ui| {
            // Splits the space into two equal columns, and names each one.
            ui.columns_const(|[left, right]: &mut [egui::Ui; 2]| {
                request::show(left, &mut self.request_tab, &mut self.request_body);
                response::show(
                    right,
                    &mut self.response_tab,
                    &mut self.response_format,
                    &self.call_state,
                );
            });
        });
    }
}
