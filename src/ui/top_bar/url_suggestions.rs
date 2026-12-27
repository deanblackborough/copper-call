use eframe::egui;

use crate::request::url_parts;

/// The most URLs offered at once.
pub const LIMIT: usize = 8;

/// The list of past URLs under the address field.
#[derive(Default)]
pub struct Suggestions {
    // The list is showing whenever this isn't empty.
    urls: Vec<String>,
    // The row the arrow keys are on. `None` leaves Enter to send what is typed.
    highlighted: Option<usize>,
}

impl Suggestions {
    /// Shows these URLs, with none highlighted.
    pub fn offer(&mut self, urls: Vec<String>) {
        self.urls = urls;
        self.highlighted = None;
    }

    pub fn close(&mut self) {
        self.offer(Vec::new());
    }

    pub fn is_open(&self) -> bool {
        !self.urls.is_empty()
    }

    /// Takes the keys that work the list, so that the field never sees them.
    /// Call this before the field is drawn. Hands back a URL if Enter chose one.
    pub fn handle_keys(&mut self, ui: &egui::Ui) -> Option<String> {
        if !self.is_open() {
            return None;
        }

        // Tab moves on to the next control, so the key is only looked at, not
        // taken. The list closes now, before its rows are drawn, or the keyboard
        // would go to a row that is about to vanish.
        if ui.input(|input| input.key_pressed(egui::Key::Tab)) {
            self.close();
            return None;
        }

        if take_key(ui, egui::Key::ArrowDown) {
            self.highlighted = row_below(self.highlighted, self.urls.len());
        }
        if take_key(ui, egui::Key::ArrowUp) {
            self.highlighted = row_above(self.highlighted, self.urls.len());
        }
        if take_key(ui, egui::Key::Escape) {
            self.close();
            return None;
        }

        // With nothing highlighted, `?` leaves here and Enter is left alone.
        let row: usize = self.highlighted?;
        if !take_key(ui, egui::Key::Enter) {
            return None;
        }
        // `get` gives `None` if there is no such row, rather than panic.
        let url: Option<String> = self.urls.get(row).cloned();
        self.close();
        url
    }

    /// Draws the list under `field`. Hands back a URL if one was clicked.
    pub fn show(&self, field: &egui::Response) -> Option<String> {
        if !self.is_open() {
            return None;
        }

        let mut clicked: Option<String> = None;
        // A popup floats above everything else, here just below the field.
        let popup: egui::Popup<'_> = egui::Popup::from_response(field)
            .gap(4.0)
            // Closing is up to us: we empty the list.
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks);

        popup.show(|ui| {
            // As wide as the field, allowing for the popup's own margin.
            ui.set_width(field.rect.width() - ui.spacing().menu_margin.sum().x);
            ui.spacing_mut().item_spacing.y = 2.0;

            for (row, url) in self.urls.iter().enumerate() {
                let highlighted: bool = self.highlighted == Some(row);
                let full_width: egui::Vec2 = egui::vec2(ui.available_width(), 0.0);
                let button: egui::Button<'_> =
                    egui::Button::selectable(highlighted, url_parts::without_https(url))
                        // Cut short with "…" if it doesn't fit.
                        .truncate()
                        .min_size(full_width);

                if ui.add(button).clicked() {
                    clicked = Some(url.clone());
                }
            }
        });

        clicked
    }
}

/// Whether `key` was pressed. If it was, nothing drawn later will see it.
fn take_key(ui: &egui::Ui, key: egui::Key) -> bool {
    ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key))
}

/// Down goes from the field to the first row, and from the last back to the field.
fn row_below(current: Option<usize>, count: usize) -> Option<usize> {
    let next: usize = match current {
        Some(row) => row + 1,
        None => 0,
    };
    // `then_some` gives `Some(next)` if true, and `None` if not.
    (next < count).then_some(next)
}

/// Up is the same the other way round.
fn row_above(current: Option<usize>, count: usize) -> Option<usize> {
    match current {
        // `checked_sub` gives `None` for 0 minus 1, as a `usize` can't be negative.
        Some(row) => row.checked_sub(1),
        None => count.checked_sub(1),
    }
}
