// The About window: which version this is, where to find help, and the licences
// of the code and fonts the app is built from. The Mac opens it from its menu
// bar, and other systems from a button.

use std::sync::LazyLock;

use eframe::egui;

use crate::ui::style;

// Also given in the App Store listing. The page is `PRIVACY.md`, on `main`.
const PRIVACY_URL: &str = "https://github.com/deanblackborough/copper-call/blob/main/PRIVACY.md";
const SOURCE_URL: &str = "https://github.com/deanblackborough/copper-call";
const SUPPORT_URL: &str = "https://github.com/deanblackborough/copper-call/issues";

// As in `LICENSE`, which the licences page starts with.
const COPYRIGHT: &str = "© 2026 Dean Blackborough";

// `env!` reads a value while the program is compiled. Cargo sets this one from
// `version` in `Cargo.toml`, so the two can't disagree.
const VERSION: &str = env!("CARGO_PKG_VERSION");

// Made by `licences/generate.sh`. `include_str!` builds the file's text into the
// program.
const LICENCES: &str = include_str!("../../licences/third-party.txt");

// The text cut into its lines. A `LazyLock` works its value out the first time
// it is asked for, and then keeps it.
static LICENCE_LINES: LazyLock<Vec<&str>> = LazyLock::new(|| LICENCES.lines().collect());

const WIDTH: f32 = 260.0;
// Wide enough for the licences, whose lines are folded at 80 characters.
const LICENCES_WIDTH: f32 = 740.0;
// What the licences leave of the window's height for everything round them.
const LICENCES_MARGIN: f32 = 140.0;
// Between the edge of the window and what is in it.
const PADDING: i8 = 12;

/// What the window is showing, if it is open.
#[derive(Clone, Copy, Default)]
enum Page {
    #[default]
    Closed,
    Summary,
    Licences,
}

/// The page to show, kept from one redraw to the next.
#[derive(Default)]
pub struct About {
    page: Page,
}

impl About {
    /// Opens the window, on its first page.
    pub fn open(&mut self) {
        self.page = Page::Summary;
    }

    /// Draws the button that opens the window, except on the Mac.
    pub fn button(&mut self, ui: &mut egui::Ui) {
        // The Mac has "About Copper Call" in its menu bar. `cfg!` is a `true` or
        // `false` settled while compiling, unlike `#[cfg]`, which leaves code out.
        if cfg!(target_os = "macos") {
            return;
        }

        if ui.button("About").clicked() {
            self.open();
        }
    }

    /// Draws the window, if it is open.
    pub fn window(&mut self, context: &egui::Context) {
        if matches!(self.page, Page::Closed) {
            return;
        }

        // A "modal" dims the rest of the app, and takes every click until it is
        // closed.
        let modal: egui::Modal = egui::Modal::new(egui::Id::unique("about"));
        let padding: egui::Frame = egui::Frame::new().inner_margin(PADDING);
        let response: egui::ModalResponse<()> = modal.show(context, |ui| {
            padding.show(ui, |ui| match self.page {
                Page::Licences => draw_licences(ui, &mut self.page),
                Page::Summary | Page::Closed => draw_summary(ui, &mut self.page),
            });
        });

        // True after Escape, a click outside it, or `ui.close()` from inside.
        if response.should_close() {
            self.page = Page::Closed;
        }
    }
}

fn draw_summary(ui: &mut egui::Ui, page: &mut Page) {
    // `SPACE` is a small whole number (`i8`), and `add_space` wants an `f32`.
    let gap: f32 = f32::from(style::SPACE);

    ui.set_width(WIDTH);
    ui.heading("Copper Call");
    ui.label(format!("Version {VERSION}"));
    ui.label(COPYRIGHT);
    ui.label("Open source under the MIT licence");

    ui.add_space(gap);
    // egui opens these in your browser.
    ui.hyperlink_to("Source code", SOURCE_URL);
    ui.hyperlink_to("Support", SUPPORT_URL);
    ui.hyperlink_to("Privacy policy", PRIVACY_URL);

    ui.add_space(gap);
    ui.horizontal(|ui| {
        if ui.button("Licences").clicked() {
            *page = Page::Licences;
        }
        if ui.button("Close").clicked() {
            ui.close();
        }
    });
}

fn draw_licences(ui: &mut egui::Ui, page: &mut Page) {
    ui.set_width(LICENCES_WIDTH);
    ui.horizontal(|ui| {
        ui.heading("Licences");
        let right_to_left: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right_to_left, |ui| {
            if ui.button("Back").clicked() {
                *page = Page::Summary;
            }
        });
    });

    // As tall as the app's window allows.
    let height: f32 = ui.ctx().content_rect().height() - LICENCES_MARGIN;
    let row_height: f32 = ui.text_style_height(&egui::TextStyle::Monospace);
    // The lines of a licence sit together, without the usual gap between them.
    ui.spacing_mut().item_spacing.y = 0.0;

    // Both heights are needed. egui sizes a window from what was in it on the
    // last redraw, so without a minimum this stays as small as the page before.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
        .min_scrolled_height(height)
        .max_height(height)
        .auto_shrink(false);
    // `show_rows` draws only the lines in view, however long the text is.
    scroll_area.show_rows(ui, row_height, LICENCE_LINES.len(), |ui, in_view| {
        // `in_view` is a range, such as 40..72, which picks out that slice.
        for line in &LICENCE_LINES[in_view] {
            let text: egui::RichText = egui::RichText::new(*line).monospace();
            // `extend` keeps a long line on one row, as every row is one height.
            ui.add(egui::Label::new(text).extend());
        }
    });
}
