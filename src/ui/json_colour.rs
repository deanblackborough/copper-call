// The colours of JSON. The response's JSON view and the request's body box both
// use this, so the two look alike.

// Lives in `src/ui/json_colour/`.
mod tokens;

use eframe::egui;
use eframe::egui::text::LayoutJob;

use crate::ui::json_colour::tokens::Kind;
use crate::ui::theme;

/// Adds `text`, a line of JSON, to `job` with each token in its own colour.
// A `LayoutJob` is one run of text in several styles, much as a line of HTML
// might hold several `<span>`s.
pub fn append(job: &mut LayoutJob, text: &str, font: &egui::FontId) {
    for token in tokens::split(text) {
        let format: egui::TextFormat = egui::TextFormat::simple(font.clone(), colour(token.kind));
        // The number is extra space to leave before the text.
        job.append(token.text, 0.0, format);
    }
}

fn colour(kind: Kind) -> egui::Color32 {
    // Add a `Kind` and this stops compiling until it has a colour.
    match kind {
        Kind::Key => theme::JSON_KEY,
        Kind::Text => theme::JSON_STRING,
        Kind::Number => theme::JSON_NUMBER,
        Kind::Word => theme::JSON_WORD,
        Kind::Punctuation => theme::JSON_PUNCTUATION,
    }
}
