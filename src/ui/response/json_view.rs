// The JSON view. It draws only the lines that are on screen, so a long reply costs
// no more to draw than a short one.

use std::ops::Range;

use eframe::egui;
use eframe::egui::text::LayoutJob;

use crate::json_lines::tokens::{self, Kind};
use crate::json_lines::{self, JsonLines};
use crate::ui::theme;

pub fn show(ui: &mut egui::Ui, lines: &JsonLines, reply_number: u64) {
    // The same box as the Raw and Tidy views. The border is 1 point wide, so the
    // text starts 12 in and 6 down, as it does there.
    let frame: egui::Frame = egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(ui.visuals().widgets.inactive.bg_stroke)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .inner_margin(egui::Margin::symmetric(11, 5));

    frame.show(ui, |ui| draw_rows(ui, lines, reply_number));
}

fn draw_rows(ui: &mut egui::Ui, lines: &JsonLines, reply_number: u64) {
    // No gap between lines. `show_rows` reads this spacing to work out where each
    // row goes, so it is set first.
    ui.spacing_mut().item_spacing.y = 0.0;
    // Every row is the same height, which is how egui knows where row 90,000 is
    // without drawing the ones above it.
    let row_height: f32 = ui.text_style_height(&egui::TextStyle::Monospace);

    // egui can't measure lines it doesn't draw, so how far there is to scroll
    // sideways comes from the length of the widest. In a monospace font, every
    // character is as wide as a space.
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let character_width: f32 = ui.fonts_mut(|fonts| fonts.glyph_width(&font, ' '));
    let width: f32 = lines.widest() as f32 * character_width;

    // egui remembers how far each scroll area has been scrolled by its id. A new
    // id for each reply starts each one at the top left.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::both()
        .id_salt(("response_json", reply_number))
        // Without this the box would shrink to the width of the lines in it.
        .auto_shrink(false);

    // One more row than there are lines, so that at the very end the sideways
    // scroll bar has a blank one to sit on.
    let row_count: usize = lines.count() + 1;

    // The closure is handed the numbers of the rows in view. A `Range` is a
    // start and an end, and `for` steps through it.
    scroll_area.show_rows(ui, row_height, row_count, |ui, rows: Range<usize>| {
        ui.set_min_width(width);

        for row in rows {
            // `if let` runs the block only if there is a line.
            if let Some(line) = lines.line(row) {
                draw_line(ui, line);
            }
        }
    });
}

fn draw_line(ui: &mut egui::Ui, line: &str) {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    // A `LayoutJob` is one run of text in several styles, much as a line of HTML
    // might hold several `<span>`s.
    let mut job: LayoutJob = LayoutJob::default();
    let (shown, left_out): (&str, usize) = json_lines::cut(line);

    for token in tokens::split(shown) {
        let format: egui::TextFormat = egui::TextFormat::simple(font.clone(), colour(token.kind));
        // The number is extra space to leave before the text.
        job.append(token.text, 0.0, format);
    }

    if left_out > 0 {
        let format: egui::TextFormat = egui::TextFormat::simple(font, theme::JSON_PUNCTUATION);
        job.append(&json_lines::note(left_out), 0.0, format);
    }

    // `extend` keeps it on one line, however long. Wrapping would make its row
    // taller than the rest.
    let label: egui::Label = egui::Label::new(job).extend();
    ui.add(label);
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
