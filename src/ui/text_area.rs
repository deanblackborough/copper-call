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

/// How a JSON box was last coloured.
// `Clone` lets egui's memory hand out a copy, here of a number and a pointer.
#[derive(Clone)]
struct Coloured {
    wrap_width: f32,
    // The text, and the colour of each part of it.
    job: Arc<LayoutJob>,
}

/// Drops the kept colouring. Called while there is no JSON box on screen, as it
/// runs to several megabytes for a large body.
pub fn forget_colouring(context: &egui::Context) {
    context.data_mut(|data| data.remove::<Coloured>(coloured_id()));
}

/// Where egui keeps the colouring.
fn coloured_id() -> egui::Id {
    egui::Id::unique("coloured_json")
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

/// Lays out the text of a JSON box, each token in its colour. egui asks for this
/// on every redraw, changed or not.
// `Arc` is a shared pointer: egui keeps the laid out text, and we get a handle on
// the same one rather than a copy.
fn lay_out_json(ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32) -> Arc<egui::Galley> {
    // Colouring a large body takes a while, so it is done again only when the
    // text or the width changes.
    let kept: Option<Coloured> = ui.data(|data| data.get_temp(coloured_id()));

    let job: LayoutJob = match kept {
        // An `if` on an arm of a `match` must pass for that arm to be taken.
        Some(kept) if kept.wrap_width == wrap_width && kept.job.text == text.as_str() => {
            // egui takes a job to keep, so it is given a copy of ours.
            LayoutJob::clone(&kept.job)
        }
        _ => colour_json(ui, text.as_str(), wrap_width),
    };

    // This is asked every time, though egui usually has the answer already. It
    // forgets any text that a redraw doesn't ask for, and would then have to lay
    // out every line again at the next key press.
    let galley: Arc<egui::Galley> = ui.fonts_mut(|fonts| fonts.layout_job(job));

    // What is laid out holds on to its job, so keeping that costs no more memory.
    let coloured: Coloured = Coloured {
        wrap_width,
        job: Arc::clone(&galley.job),
    };
    ui.data_mut(|data| data.insert_temp(coloured_id(), coloured));

    galley
}

/// The text, with a colour for each token.
fn colour_json(ui: &egui::Ui, text: &str, wrap_width: f32) -> LayoutJob {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let mut job: LayoutJob = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    // Without this a space typed at the end of a line wouldn't move the cursor.
    job.keep_trailing_whitespace = true;

    // With no text at all there would be nothing to say how tall the cursor is.
    if text.is_empty() {
        let format: egui::TextFormat =
            egui::TextFormat::simple(font.clone(), theme::JSON_PUNCTUATION);
        job.append("", 0.0, format);
    }

    // A line at a time, so that a quote not yet closed colours only its own line.
    // `split_inclusive` leaves each line its break, which must stay: egui places
    // the cursor by counting the characters in here.
    for line in text.split_inclusive('\n') {
        json_colour::append(&mut job, line, &font);
    }

    job
}
