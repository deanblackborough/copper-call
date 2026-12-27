// Text drawn a line at a time, for the JSON view and for Tidy. Only the lines on
// screen are drawn, so a long reply costs no more to draw than a short one.

use eframe::egui;
use eframe::egui::text::LayoutJob;

use crate::text_lines::{self, TextLines};
use crate::ui::response::tall_scroll::{self, line_height};
use crate::ui::text_area::Look;
use crate::ui::{json_colour, style, theme};

pub fn show(ui: &mut egui::Ui, lines: &TextLines, look: Look, reply_number: u64) {
    // The same box as the views that are still a `TextEdit`.
    let frame: egui::Frame = style::text_box_frame(ui.visuals());

    frame.show(ui, |ui| draw_rows(ui, lines, look, reply_number));
}

fn draw_rows(ui: &mut egui::Ui, lines: &TextLines, look: Look, reply_number: u64) {
    // No gap between lines, so a row is exactly as tall as its text.
    ui.spacing_mut().item_spacing.y = 0.0;
    // Every row is the same height, which is how we know where row 90,000 is
    // without drawing the ones above it.
    let row_height: f32 = line_height(ui);

    // egui can't measure lines it doesn't draw, so how far there is to scroll
    // sideways comes from the length of the widest. In a monospace font, every
    // character is as wide as a space.
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let character_width: f32 = ui.fonts_mut(|fonts| fonts.glyph_width(&font, ' '));
    let width: f32 = lines.widest() as f32 * character_width;

    let position_id: egui::Id = ui.make_persistent_id(("response_lines_position", reply_number));

    // egui remembers how far each scroll area has been scrolled by its id. A new
    // id for each reply starts each one at the top left. Tidy and JSON share it,
    // so changing between them keeps your place.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::both()
        .id_salt(("response_lines", reply_number))
        // Without this the box would shrink to the width of the lines in it.
        .auto_shrink(false);

    // One more row than there are lines, so that at the very end the sideways
    // scroll bar has a blank one to sit on.
    let height: f32 = (lines.count() + 1) as f32 * row_height;

    tall_scroll::show(
        ui,
        scroll_area,
        position_id,
        height,
        |ui, position, view| {
            ui.set_min_width(width);
            draw_rows_in_view(ui, lines, look, position, view);
        },
    );
}

/// Draws the lines on screen, placing them from the top of the view. Placed from
/// the top of the reply, millions of points above the screen, each one would be
/// rounded by a point or two.
fn draw_rows_in_view(
    ui: &mut egui::Ui,
    lines: &TextLines,
    look: Look,
    position: f64,
    view: egui::Rangef,
) {
    let row_height: f32 = line_height(ui);
    // `as usize` drops the fraction, and gives zero for a number below zero.
    let first_row: usize = (position / f64::from(row_height)) as usize;
    // How much of the first row is scrolled off the top.
    let hidden: f32 = (position - first_row as f64 * f64::from(row_height)) as f32;
    // Two more, as the first and last may each be only partly in view.
    let past_last_row: usize = first_row + (view.span() / row_height) as usize + 2;

    let top: f32 = view.min - hidden;
    let rect: egui::Rect =
        egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=top + view.span());

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        // egui numbers widgets as they are added. This keeps a line's number, and
        // so any selection on it, the same as it scrolls.
        ui.skip_ahead_auto_ids(first_row);

        // A `Range` is a start and an end, and `for` steps through it.
        for row in first_row..past_last_row {
            // `if let` runs the block only if there is a line.
            if let Some(line) = lines.line(row) {
                draw_line(ui, line, look);
            }
        }
    });
}

fn draw_line(ui: &mut egui::Ui, line: &str, look: Look) {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let mut job: LayoutJob = LayoutJob::default();
    let (shown, left_out): (&str, usize) = text_lines::cut(line);

    match look {
        Look::Json => json_colour::append(&mut job, shown, &font),
        Look::Plain => {
            let format: egui::TextFormat =
                egui::TextFormat::simple(font.clone(), ui.visuals().text_color());
            job.append(shown, 0.0, format);
        }
    }

    if left_out > 0 {
        let format: egui::TextFormat = egui::TextFormat::simple(font, theme::JSON_PUNCTUATION);
        job.append(&text_lines::note(left_out), 0.0, format);
    }

    // `extend` keeps it on one line, however long. Wrapping would make its row
    // taller than the rest.
    let label: egui::Label = egui::Label::new(job).extend();
    ui.add(label);
}
