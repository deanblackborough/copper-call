// The Details tab: what the app itself is costing, and then about the reply.

use std::time::Duration;

use eframe::egui;

use crate::performance::Performance;
use crate::performance::memory::{self, Footprint, Holdings};
use crate::performance::timings::{Part, Timing, Timings};
use crate::sending::client::Reply;
use crate::ui::response::reply_text;
use crate::ui::style;

pub fn show(ui: &mut egui::Ui, reply: Option<&Reply>, performance: &Performance<'_>) {
    // The numbers change as the app runs, so while they are on screen redraw once
    // a second. Otherwise egui waits until something happens.
    ui.ctx().request_repaint_after(Duration::from_secs(1));

    let frame: egui::Frame = style::text_box_frame(ui.visuals());
    frame.show(ui, |ui| {
        let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
            .id_salt("details")
            .auto_shrink(false);

        scroll_area.show(ui, |ui| {
            draw_memory(ui, performance.holdings);
            ui.separator();
            draw_timings(ui, performance.timings);
            if let Some(reply) = reply {
                ui.separator();
                ui.label(reply_text::details(reply).trim_end());
            }
        });
    });
}

fn draw_timings(ui: &mut egui::Ui, timings: &Timings) {
    ui.strong("Drawing time");

    table("timings", 3).show(ui, |ui| {
        ui.weak("Part");
        ui.weak("Last");
        ui.weak("Slowest");
        ui.end_row();

        for part in Part::ALL {
            // A part that has not been on screen has no time yet.
            let timing: Option<Timing> = timings.get(part);
            ui.label(part.name());
            ui.label(time_text(timing.map(|timing| timing.last)));
            ui.label(time_text(timing.map(|timing| timing.slowest)));
            ui.end_row();
        }
    });

    ui.weak("Times are since the last reply. A dash: not shown since then.");
}

fn draw_memory(ui: &mut egui::Ui, holdings: Holdings) {
    ui.strong("Memory");

    table("memory", 2).show(ui, |ui| {
        draw_size(ui, "Reply body", holdings.reply_body);
        draw_size(ui, "Tidied copy of the reply", holdings.laid_out_copy);
        draw_size(ui, "Where its lines start", holdings.line_positions);
        draw_size(
            ui,
            "Where the Raw view's rows start",
            holdings.row_positions,
        );
        draw_size(ui, "Request body", holdings.request_body);
        draw_size(ui, "History", holdings.history);

        // `saturating_sub` stops at 0, where a `usize` can't go below.
        let in_use: usize = memory::in_use();
        let rest: usize = in_use.saturating_sub(holdings.total());
        draw_size(ui, "Rest of the app: fonts, text on screen", rest);

        let footprint: Option<Footprint> = memory::footprint();
        match footprint {
            Some(footprint) => {
                let outside: usize = footprint.now.saturating_sub(in_use);
                draw_size(ui, "Window, graphics and macOS", outside);
                draw_size(ui, "Total", footprint.now);
                draw_size(ui, "Highest since the app started", footprint.highest);
            }
            None => draw_size(ui, "Total for the app's code", in_use),
        }
    });
}

/// A `Grid` lines things up in columns, like an HTML table.
fn table(id: &str, columns: usize) -> egui::Grid {
    egui::Grid::new(id)
        .num_columns(columns)
        .striped(true)
        // Across and down. Rows are only as tall as their text, not as a button.
        .spacing(egui::vec2(24.0, 3.0))
        .min_row_height(0.0)
}

/// One row of the memory table.
fn draw_size(ui: &mut egui::Ui, name: &str, bytes: usize) {
    ui.label(name);
    ui.label(reply_text::short_size(bytes));
    ui.end_row();
}

fn time_text(time: Option<Duration>) -> String {
    match time {
        // Two decimal places, as most are under a millisecond.
        Some(time) => format!("{:.2} ms", time.as_secs_f64() * 1000.0),
        None => "–".to_string(),
    }
}
