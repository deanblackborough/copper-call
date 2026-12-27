// The Raw view, for a reply exactly as it arrived. Long lines are wrapped to fit,
// and only the rows around those on screen are given to egui, so a long reply
// costs no more to draw than a short one.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui;
use eframe::egui::text::LayoutJob;

use crate::text_lines::wrap;
use crate::ui::response::tall_scroll::{self, line_height};
use crate::ui::style;

// egui is given this many rows twice over, starting at a whole number of them.
// It must be more than the rows a screen can show.
const CHUNK: usize = 200;

/// Where the rows of one reply start, at one width. Working that out means
/// reading the whole reply, so it is kept from one redraw to the next.
struct Rows {
    reply_number: u64,
    width: f32,
    starts: Vec<usize>,
}

/// The bytes held by the note of where the rows start, for the Details tab.
pub fn held_bytes(context: &egui::Context) -> usize {
    let kept: Option<Arc<Rows>> = context.data(|data| data.get_temp(rows_id()));

    // `map_or` gives the first value for `None`, or else runs the closure.
    kept.map_or(0, |rows| {
        rows.starts.capacity() * std::mem::size_of::<usize>()
    })
}

/// Drops that note. Called when the reply it was made for is on its way out.
pub fn forget(context: &egui::Context) {
    // The type in `::<>` says which of the values under this id to remove.
    context.data_mut(|data| data.remove::<Arc<Rows>>(rows_id()));
}

/// Where egui keeps the `Rows`. `unique` gives the same id wherever it is asked
/// for, so they can be reached from outside the view. There is only one, so only
/// the latest reply's rows are kept.
fn rows_id() -> egui::Id {
    egui::Id::unique("response_raw_rows")
}

pub fn show(ui: &mut egui::Ui, text: &str, reply_number: u64) {
    // The same box as the other views.
    let frame: egui::Frame = style::text_box_frame(ui.visuals());

    frame.show(ui, |ui| draw(ui, text, reply_number));
}

fn draw(ui: &mut egui::Ui, text: &str, reply_number: u64) {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let character_width: f32 = ui.fonts_mut(|fonts| fonts.glyph_width(&font, ' '));
    // Room for the scroll bar, which is drawn over the right hand edge.
    let room: f32 = ui.available_width() - ui.spacing().scroll.bar_width;
    // A whole number of characters and a half. With the edge midway through a
    // character, a tiny rounding difference can't move one to the next row.
    let characters: f32 = (room / character_width - 0.5).floor().max(1.0);
    let wrap_width: f32 = (characters + 0.5) * character_width;

    let rows: Arc<Rows> = rows(ui, text, reply_number, wrap_width);
    let row_height: f32 = line_height(ui);
    let height: f32 = rows.starts.len() as f32 * row_height;

    let position_id: egui::Id = ui.make_persistent_id(("response_raw_position", reply_number));
    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
        .id_salt(("response_raw", reply_number))
        .auto_shrink(false);

    tall_scroll::show(
        ui,
        scroll_area,
        position_id,
        height,
        |ui, position, view| {
            draw_rows_in_view(ui, text, &rows, position, view);
        },
    );
}

/// The rows for this reply at this width, worked out only when either changes.
// An `Arc` is a shared pointer: egui's memory and we hold the same `Rows`, and
// cloning it copies the pointer, not the list.
fn rows(ui: &egui::Ui, text: &str, reply_number: u64, width: f32) -> Arc<Rows> {
    let kept: Option<Arc<Rows>> = ui.data(|data| data.get_temp(rows_id()));

    // `if let ... && ...` goes on only if there is a value and it passes.
    if let Some(kept) = kept
        && kept.reply_number == reply_number
        && kept.width == width
    {
        return kept;
    }

    let worked_out: Arc<Rows> = Arc::new(Rows {
        reply_number,
        width,
        starts: wrap::row_starts(text, width, character_widths(ui)),
    });
    ui.data_mut(|data| data.insert_temp(rows_id(), Arc::clone(&worked_out)));

    worked_out
}

/// Gives a closure that says how wide egui draws a character.
// `+ '_` says the closure borrows from `ui`, so it can't outlive it.
fn character_widths(ui: &egui::Ui) -> impl FnMut(char) -> f32 + '_ {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());

    // The only sure way to know is to have egui lay the character out: one the
    // font lacks, such as Chinese, is drawn with a system font instead.
    let measure = move |character: char| -> f32 {
        let galley: Arc<egui::Galley> =
            ui.painter()
                .layout_no_wrap(character.to_string(), font.clone(), egui::Color32::WHITE);
        // Some, such as `\r`, are never drawn, and so have no width.
        galley
            .rows
            .first()
            .and_then(|row| row.glyphs.first())
            .map_or(0.0, |glyph| glyph.advance_width)
    };

    // Almost every character is ASCII, so those are measured first, into a list
    // indexed by the character's number. The rest are remembered as they turn up.
    let ascii: [f32; 128] = std::array::from_fn(|code| measure(char::from(code as u8)));
    let mut others: HashMap<char, f32> = HashMap::new();

    // `move` hands `ascii`, `others` and `measure` to the closure to keep.
    move |character: char| {
        if character.is_ascii() {
            ascii[character as usize]
        } else if joins_the_one_before(character) {
            0.0
        } else {
            *others
                .entry(character)
                .or_insert_with(|| measure(character))
        }
    }
}

/// Whether egui draws this as part of the character before it, taking no room
/// of its own: an accent sent separately from its letter, or an emoji's skin
/// tone.
fn joins_the_one_before(character: char) -> bool {
    // A range of characters, by their numbers in Unicode.
    matches!(character, '\u{0300}'..='\u{036F}' | '\u{1F3FB}'..='\u{1F3FF}')
}

/// Gives egui the rows around the view, as one read-only text box.
fn draw_rows_in_view(
    ui: &mut egui::Ui,
    text: &str,
    rows: &Rows,
    position: f64,
    view: egui::Rangef,
) {
    let row_height: f64 = f64::from(line_height(ui));
    let row_count: usize = rows.starts.len();

    // A short reply is given to egui whole. A longer one is given from a whole
    // number of `CHUNK`s, so what egui holds changes only every so often, and a
    // selection lasts while you scroll.
    let whole: bool = row_count <= 2 * CHUNK;
    let first_in_view: usize = ((position / row_height) as usize).min(row_count - 1);
    let first: usize = if whole {
        0
    } else {
        first_in_view / CHUNK * CHUNK
    };
    let past_last: usize = (first + 2 * CHUNK).min(row_count);

    let start: usize = rows.starts[first];
    let end: usize = rows.starts.get(past_last).copied().unwrap_or(text.len());
    let mut shown: &str = &text[start..end];
    // A line break at the very end would add an empty row, which belongs to the
    // rows after these.
    if past_last < row_count {
        shown = shown.strip_suffix('\n').unwrap_or(shown);
    }

    // A new id with each new lot of rows, so an old selection isn't laid over
    // different text.
    let id: egui::Id = ui.make_persistent_id(("response_raw_text", rows.reply_number, first));
    // Select All would only take the rows egui holds, which would mislead.
    if !whole && ui.memory(|memory| memory.has_focus(id)) {
        ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::A));
    }

    let wrap_width: f32 = rows.width;
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _: f32| {
        lay_out(ui, buffer.as_str(), wrap_width)
    };

    let width: f32 = ui.available_width();
    let text_edit: egui::TextEdit<'_> = egui::TextEdit::multiline(&mut shown)
        .id(id)
        .layouter(&mut layouter)
        // The box and its margin are drawn around the scroll area instead.
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(width)
        .desired_rows(1);

    let top: f32 = view.min - (position - first as f64 * row_height) as f32;
    let rect: egui::Rect =
        egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=top + view.span());
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.add(text_edit);
    });
}

/// Lays the text out to match what `wrap::row_starts` expects.
fn lay_out(ui: &egui::Ui, text: &str, wrap_width: f32) -> Arc<egui::Galley> {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    let format: egui::TextFormat = egui::TextFormat::simple(font, ui.visuals().text_color());

    let mut job: LayoutJob = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    // Break in the middle of a word if that is where the edge falls.
    job.wrap.break_anywhere = true;
    // Spaces at the end of a row count towards its width, as any character does.
    job.keep_trailing_whitespace = true;
    job.append(text, 0.0, format);

    ui.fonts_mut(|fonts| fonts.layout_job(job))
}
