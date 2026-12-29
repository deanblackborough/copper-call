use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui;
use http::{HeaderMap, Method, header};

// `crate` means the top of this project, so `crate::ui` is `src/ui/` whichever
// file you are in.
use crate::history::{self, History, Outcome};
#[cfg(target_os = "macos")]
use crate::menu_bar::{Command, MenuBar};
use crate::performance::Performance;
use crate::performance::memory::Holdings;
use crate::performance::timings::{Part, Timings};
use crate::request::url_parts::{self, Scheme};
use crate::request::{auth, curl, header_rows};
use crate::sending::client::{self, CallState, Client, Content, Reply};
use crate::ui::about::About;
use crate::ui::history_panel::clear_button::ClearButton;
use crate::ui::response::copy_button::CopyButton;
use crate::ui::top_bar::url_suggestions;
use crate::ui::zoom;
use crate::ui::{history_panel, request, response, style, top_bar};

// A `struct` holds data, and an `impl` block gives it functions. PHP puts both in
// a class. `Default` builds the struct from each field's own default value: empty
// text, `GET` for a `Method` and `Https` for a `Scheme`.
#[derive(Default)]
pub struct CopperCallApp {
    method: Method,
    scheme: Scheme,
    // The URL without its scheme.
    // `String` is text we own and can change. `&str` is only a view of text.
    address: String,
    request_form: request::Form,
    request_tab: request::Tab,
    client: Client,
    call_state: CallState,
    response_tab: response::Tab,
    response_format: response::Format,
    // Goes up by one with each reply, so the JSON view can tell them apart.
    reply_number: u64,
    // The Copy button under the response.
    copy_button: CopyButton,
    // How long each part of the window has taken to draw.
    timings: Timings,
    history: History,
    // When a `curl` command was last copied. An `Option` is either `Some` with a
    // value, or `None`. Rust has no `null`.
    copied_at: Option<Instant>,
    // The past URLs offered under the address field.
    suggestions: url_suggestions::Suggestions,
    // Clears the history, once you say you're sure.
    clear_button: ClearButton,
    // The About button and its window.
    about: About,
    // The menu bar, once `with_menu_bar` has put it up.
    #[cfg(target_os = "macos")]
    menu_bar: Option<MenuBar>,
}

impl CopperCallApp {
    /// The app as it starts: empty, apart from the history kept from last time.
    ///
    /// `::` reaches something belonging to a type or a module, so this is called
    /// as `CopperCallApp::new()`. It is like PHP's static `::`.
    pub fn new() -> CopperCallApp {
        let history: History = match history::file::default_path() {
            Some(path) => History::kept_in(path),
            // No home folder to keep it in.
            None => History::default(),
        };

        CopperCallApp {
            history,
            ..CopperCallApp::default()
        }
    }

    /// The same app, with its menu bar put up. It is apart from `new` because
    /// this needs the window system running.
    #[cfg(target_os = "macos")]
    pub fn with_menu_bar(self, context: &egui::Context) -> muda::Result<CopperCallApp> {
        Ok(CopperCallApp {
            menu_bar: Some(MenuBar::new(context.clone())?),
            ..self
        })
    }

    /// Carries out what has been picked from the menu bar.
    #[cfg(target_os = "macos")]
    fn follow_menu_bar(&mut self, context: &egui::Context) {
        // `while let` goes round for as long as there is another.
        while let Some(command) = self.menu_bar.as_ref().and_then(MenuBar::next_command) {
            match command {
                Command::About => {
                    // It opens inside the window, which may be in the Dock.
                    context.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    self.about.open();
                }
                Command::Edit(edit) => edit.carry_out(context),
                Command::Zoom(zoom) => zoom.carry_out(context),
            }
        }
    }

    /// The headers from the Headers and Auth tabs, or what is wrong with one.
    fn typed_headers(&self) -> Result<HeaderMap, String> {
        // `?` passes an `Err` straight back to whoever called us.
        let mut headers: HeaderMap = header_rows::to_header_map(&self.request_form.headers)?;
        if let Some(value) = auth::bearer_header(&self.request_form.token)? {
            // `or_insert` leaves an `authorization` from the Headers tab alone.
            headers.entry(header::AUTHORIZATION).or_insert(value);
        }

        // A function's last line, with no `;`, is what it returns.
        Ok(headers)
    }

    /// What the app's own data takes up just now.
    fn holdings(&self, context: &egui::Context) -> Holdings {
        let mut holdings: Holdings = Holdings {
            request_body: self.request_form.body.capacity(),
            history: self.history.held_bytes(),
            // egui keeps these for the Raw view, so they are asked for there.
            row_positions: response::raw_view::held_bytes(context),
            // The rest stay at 0 unless there is a reply with a body.
            ..Holdings::default()
        };

        if let CallState::Replied(reply) = &self.call_state
            && let Content::Read { text, tidied, .. } = &reply.content
        {
            holdings.reply_body = text.capacity();
            if let Some(tidied) = tidied {
                (holdings.laid_out_copy, holdings.line_positions) = tidied.held_bytes();
            }
        }

        holdings
    }

    /// How the Copy curl button should look just now.
    fn curl_button(&self, context: &egui::Context) -> top_bar::CurlButton {
        // `checked_sub` gives `None` once more time than that has passed.
        if let Some(copied_at) = self.copied_at
            && let Some(time_left) = style::COPIED_FOR.checked_sub(copied_at.elapsed())
        {
            // egui only redraws when something happens, or when asked. Asking on
            // every redraw while the label is up means the change back isn't
            // missed.
            context.request_repaint_after(time_left);
            return top_bar::CurlButton::Copied;
        }
        if let Some(problem) = url_parts::problem(&self.address) {
            return top_bar::CurlButton::Blocked(problem.to_string());
        }

        match self.typed_headers() {
            Ok(_) => top_bar::CurlButton::Ready,
            Err(problem) => top_bar::CurlButton::Blocked(problem),
        }
    }

    /// Puts the request on the clipboard as a `curl` command. Nothing is sent.
    fn copy_curl(&mut self, context: &egui::Context) {
        // The button is greyed out when this would fail.
        let Ok(typed_headers) = self.typed_headers() else {
            return;
        };
        let form: &request::Form = &self.request_form;
        let command: String = curl::command(
            &self.method,
            &url_parts::full_url(self.scheme, &self.address),
            &client::headers_to_send(form.format, &form.body, typed_headers),
            &form.body,
            form.token_in_curl,
        );

        context.copy_text(command);
        self.copied_at = Some(Instant::now());
        // The button has been drawn for this redraw, so ask for another.
        context.request_repaint();
    }

    fn start_call(&mut self, context: &egui::Context) {
        // Whatever happens next, the reply on show is going.
        response::raw_view::forget(context);

        // Left to the sending code, a bad URL gets an answer such as "invalid uri
        // character", so it is checked here first.
        if let Some(problem) = url_parts::problem(&self.address) {
            self.call_state = CallState::Failed(problem.to_string());
            return;
        }

        // Checked before anything is sent, so a mistake in a header sends
        // nothing, rather than a request without it.
        let typed_headers: HeaderMap = match self.typed_headers() {
            Ok(headers) => headers,
            Err(problem) => {
                self.call_state = CallState::Failed(problem);
                return;
            }
        };

        // egui only redraws when something happens, so the other thread has to
        // ask for a redraw when the reply is in.
        let context: egui::Context = context.clone();
        let wake_window = move || context.request_repaint();

        // The thread gets its own copies, so you can keep editing while it works.
        let url: String = url_parts::full_url(self.scheme, &self.address);

        // Noted as it is sent, whatever comes back.
        self.history.record(self.method.clone(), url.clone());

        // Our end of the channel that the reply will come back on.
        let receiver: Receiver<Result<Reply, ureq::Error>> = self.client.send_in_background(
            self.method.clone(),
            url,
            self.request_form.body.clone(),
            self.request_form.format,
            typed_headers,
            wake_window,
        );
        self.call_state = CallState::Waiting(receiver);
    }

    /// Puts a method and URL from the history into the top bar. Nothing is sent.
    fn load(&mut self, method: Method, url: String) {
        self.method = method;
        self.address = url;
        // Moves the `https://` or `http://` out of the text and into the
        // dropdown, the same as when you paste a whole URL.
        url_parts::take_scheme(&mut self.address, &mut self.scheme);
    }
}

// `impl Trait for Type` supplies what the `eframe::App` trait requires of us.
impl eframe::App for CopperCallApp {
    /// eframe calls this before each redraw. It is the place for work that is
    /// not drawing.
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        self.follow_menu_bar(context);

        // Each new reply picks the view that suits it. You can still click another.
        if let Some(reply) = self.call_state.check_for_reply() {
            self.response_format = response::Format::suiting(&reply.reply_headers);
            self.reply_number += 1;
            // This one hasn't been copied, so the button must not say it has.
            self.copy_button = CopyButton::default();
            // So that no time left over from the reply before is shown with this.
            self.timings.clear();
        }

        // Once the call has ended, the history notes how. On later frames there
        // is nothing left waiting, so this changes nothing.
        match &self.call_state {
            CallState::Replied(reply) => self.history.finish(Outcome::Replied(reply.status)),
            CallState::Failed(_) => self.history.finish(Outcome::Failed),
            CallState::NotSent | CallState::Waiting(_) => {}
        }
    }

    /// eframe calls this every time the window needs to be redrawn.
    ///
    /// `&mut self` is short for `self: &mut Self`: a borrowed `CopperCallApp`
    /// that we are allowed to change.
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // eframe's own timing of the redraw before this one, in seconds.
        if let Some(seconds) = frame.info().cpu_usage {
            let took: Duration = Duration::from_secs_f32(seconds);
            self.timings.note(Part::WholeRedraw, took);
        }

        zoom::keep_within_window(ui.ctx());
        #[cfg(target_os = "macos")]
        if let Some(menu_bar) = &self.menu_bar {
            menu_bar.allow_zoom_in(zoom::can_zoom_in(ui.ctx()));
        }

        // Panels claim space in the order they are added. The central panel
        // takes whatever is left, so it must come last.
        let top_panel: egui::Panel =
            egui::Panel::top("top_bar").frame(style::panel_frame(ui.style()));
        // One call at a time. `matches!` is true while we are in that case.
        let can_call: bool = !matches!(self.call_state, CallState::Waiting(_));

        let buttons: top_bar::Buttons = top_bar::Buttons {
            can_call,
            curl: self.curl_button(ui.ctx()),
        };

        // Each part of the window is timed from just before it is drawn.
        let started: Instant = Instant::now();
        // What the closure returns comes back in the `inner` field.
        let action: Option<top_bar::Action> = top_panel
            .show(ui, |ui| {
                top_bar::show(
                    ui,
                    &mut self.method,
                    &mut self.scheme,
                    &mut self.address,
                    &buttons,
                    &self.history,
                    &mut self.suggestions,
                )
            })
            .inner;
        self.timings.note(Part::TopBar, started.elapsed());

        match action {
            Some(top_bar::Action::Call) => self.start_call(ui.ctx()),
            Some(top_bar::Action::CopyCurl) => self.copy_curl(ui.ctx()),
            None => {}
        }

        let central_panel: egui::CentralPanel =
            egui::CentralPanel::default().frame(style::panel_frame(ui.style()));
        central_panel.show(ui, |ui| {
            // Splits the space into two equal columns, and names each one.
            ui.columns_const(|[left, right]: &mut [egui::Ui; 2]| {
                // A panel claims its space first, so this goes before the request.
                let started: Instant = Instant::now();
                let asked: Option<history_panel::Action> = history_panel::show(
                    left,
                    &self.history,
                    &mut self.clear_button,
                    &mut self.about,
                );
                self.timings.note(Part::History, started.elapsed());
                match asked {
                    Some(history_panel::Action::Load(method, url)) => self.load(method, url),
                    // The list has been drawn for this redraw, so after a change
                    // another is asked for.
                    Some(history_panel::Action::Delete(method, url)) => {
                        self.history.remove(&method, &url);
                        left.ctx().request_repaint();
                    }
                    Some(history_panel::Action::Clear) => {
                        self.history.clear();
                        left.ctx().request_repaint();
                    }
                    None => {}
                }

                // The margin keeps the request clear of the line below it.
                let gap_below: egui::Margin = egui::Margin {
                    bottom: style::SPACE,
                    ..egui::Margin::ZERO
                };
                let started: Instant = Instant::now();
                egui::Frame::new().inner_margin(gap_below).show(left, |ui| {
                    request::show(
                        ui,
                        &mut self.request_tab,
                        &mut self.request_form,
                        &mut self.address,
                    );
                });
                self.timings.note(Part::Request, started.elapsed());

                let started: Instant = Instant::now();
                let performance: Performance<'_> = Performance {
                    holdings: self.holdings(right.ctx()),
                    timings: &self.timings,
                };
                let drawn: Option<Part> = response::show(
                    right,
                    &mut self.response_tab,
                    &mut self.response_format,
                    &self.call_state,
                    self.reply_number,
                    &mut self.copy_button,
                    &performance,
                );
                // With no reply body drawn, there is no view to time.
                if let Some(part) = drawn {
                    self.timings.note(part, started.elapsed());
                }
            });
        });

        // Drawn last, so that it lies over everything else.
        self.about.window(ui.ctx());
    }
}
