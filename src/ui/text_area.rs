use std::sync::Arc;

use eframe::egui;
use eframe::egui::text::LayoutJob;

use crate::ui::{json_colour, theme};

/// How the text in a text area is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Plain,
    // Monospace, in JSON's colours.
    Json,
}

/// A scrolling text area that fills the space it is given.
pub fn show(
    ui: &mut egui::Ui,
    id: &str,
    hint: &'static str,
    // A "trait" is much like a PHP interface. `dyn` accepts any type that has
    // this one, found out while the program runs, so one function serves both
    // editable and read-only text.
    text: &mut dyn egui::TextBuffer,
    look: Look,
) -> egui::Response {
    // `Vec2` is a pair of numbers, here the width and height still free.
    let size: egui::Vec2 = ui.available_size();

    // Each scroll area needs its own id, or egui cannot tell them apart.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical().id_salt(id);

    // A "layouter" is a function egui calls to turn the text into what it draws.
    // It is put in a variable so that the text box can borrow it.
    let mut layouter: fn(&egui::Ui, &dyn egui::TextBuffer, f32) -> Arc<egui::Galley> = lay_out_json;

    let output: egui::scroll_area::ScrollAreaOutput<egui::Response> = scroll_area.show(ui, |ui| {
        let mut text_edit: egui::TextEdit<'_> = egui::TextEdit::multiline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .min_size(size)
            // egui draws no background behind read-only text unless asked. Large
            // areas take the darker shade, not the one for small fields.
            .background_color(ui.visuals().extreme_bg_color);
        if look == Look::Json {
            // These take the box and hand back a changed one.
            text_edit = text_edit
                .font(egui::TextStyle::Monospace)
                .layouter(&mut layouter);
        }
        ui.add(text_edit)
    });

    output.inner
}

/// Puts a field's cursor after its last character. When we change its text,
/// egui would otherwise leave the cursor where it was in the old one.
pub fn cursor_to_end(ui: &egui::Ui, field_id: egui::Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field_id) {
        // egui counts characters, where `len` would count bytes.
        let end: egui::text::CCursor = egui::text::CCursor::new(text.chars().count());
        let cursor: egui::text::CCursorRange = egui::text::CCursorRange::one(end);
        state.cursor.set_char_range(Some(cursor));
        state.store(ui.ctx(), field_id);
    }
}

/// Lays out the text of a JSON box, each token in its colour.
// `Arc` is a shared pointer: egui keeps the laid out text, and we get a handle on
// the same one rather than a copy.
fn lay_out_json(ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32) -> Arc<egui::Galley> {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let mut job: LayoutJob = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    // Without this a space typed at the end of a line wouldn't move the cursor.
    job.keep_trailing_whitespace = true;

    // With no text at all there would be nothing to say how tall the cursor is.
    if text.as_str().is_empty() {
        let format: egui::TextFormat =
            egui::TextFormat::simple(font.clone(), theme::JSON_PUNCTUATION);
        job.append("", 0.0, format);
    }

    // A line at a time, so that a quote not yet closed colours only its own line.
    // `split_inclusive` leaves each line its break, which must stay: egui places
    // the cursor by counting the characters in here.
    for line in text.as_str().split_inclusive('\n') {
        json_colour::append(&mut job, line, &font);
    }

    ui.fonts_mut(|fonts| fonts.layout_job(job))
}
