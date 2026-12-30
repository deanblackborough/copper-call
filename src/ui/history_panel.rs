// The Clear button and its window are in `src/ui/history_panel/clear_button.rs`.
mod clear_button;

use eframe::egui;
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::style::ScrollStyle;
use http::{Method, StatusCode};

use crate::history::order::Order;
use crate::history::{Entry, History, Outcome};
use crate::request::url_parts;
use crate::ui::about::About;
use crate::ui::history_panel::clear_button::ClearButton;
use crate::ui::{style, theme};

// How small each half of the column can be dragged.
const SMALLEST_HISTORY: f32 = 135.0;
const SMALLEST_REQUEST: f32 = 150.0;

// The row with "History" and its buttons.
const HEADING_HEIGHT: f32 = 22.0;
// The room kept at the end of the search box for its ×.
const CLEAR_SEARCH_SIZE: egui::Vec2 = egui::vec2(16.0, 16.0);
// Wide enough for "Newest first", so the box doesn't change size with the choice.
const ORDER_WIDTH: f32 = 125.0;

// Every row is this tall, which lets the list work out which ones are in view.
const ROW_HEIGHT: f32 = 24.0;
// How round a row's corners are.
const ROW_CORNERS: u8 = 4;

/// What was asked for in the history, for the app to carry out.
pub enum Action {
    /// Put this method and URL in the top bar.
    Load(Method, String),
    /// Take this method and URL off the list.
    Delete(Method, String),
    /// Take everything off it.
    Clear,
}

/// What the panel itself keeps from one redraw to the next.
#[derive(Default)]
pub struct State {
    // What is typed in the search box.
    search: String,
    // What the list is ordered by.
    order: Order,
    // Clears the history, once you say you're sure.
    clear_button: ClearButton,
}

/// The history of sent requests, across the bottom of the space it is given.
/// `&History` borrows the app's history to read it, without copying it, so
/// changes are handed back to be made. Where there is an About button, it is
/// drawn here too, beside the heading.
pub fn show(
    ui: &mut egui::Ui,
    history: &History,
    state: &mut State,
    about: &mut About,
) -> Option<Action> {
    let height: f32 = ui.available_height();

    // A gap between the dividing line and the heading. `..` fills the other
    // three sides from `ZERO`.
    let gap: egui::Margin = egui::Margin {
        top: style::SPACE,
        ..egui::Margin::ZERO
    };
    let frame: egui::Frame = egui::Frame::new().inner_margin(gap);

    let panel: egui::Panel = egui::Panel::bottom("history")
        .frame(frame)
        // The line above the panel can be dragged.
        .resizable(true)
        // Half to begin with. After that it stays where you drag it.
        .default_size(height / 2.0)
        .size_range(SMALLEST_HISTORY..=height - SMALLEST_REQUEST);

    // What the closure returns comes back in the `inner` field.
    let mut action: Option<Action> = panel
        .show(ui, |ui| {
            let anything_listed: bool = !history.entries().is_empty();
            let list_changed: bool = draw_heading(ui, anything_listed, state, about);
            if let Some(problem) = history.problem() {
                let text: egui::RichText = egui::RichText::new(problem).color(theme::WARNING);
                ui.add(egui::Label::new(text).truncate());
            }

            let mut found: Vec<&Entry> = history.search(&state.search);
            state.order.sort(&mut found);
            let nothing_to_show: &str = if anything_listed {
                "No requests match"
            } else {
                "No requests yet"
            };
            draw_list(ui, &found, nothing_to_show, list_changed)
        })
        .inner;

    // The window that asks about clearing lies over the whole app, so it matters
    // little where it is drawn from.
    if state.clear_button.confirmed(ui.ctx()) {
        // Nothing will be left to search.
        state.search.clear();
        action = Some(Action::Clear);
    }

    action
}

/// Draws the heading row. `true` for the redraw in which the search or the order
/// changes.
fn draw_heading(
    ui: &mut egui::Ui,
    anything_listed: bool,
    state: &mut State,
    about: &mut About,
) -> bool {
    // A `scope` is a part of the window whose changes to the style end with it.
    let row: egui::InnerResponse<bool> = ui.scope(|ui| {
        // Keeps the row about as tall as its words, so the list isn't pushed down.
        ui.spacing_mut().interact_size.y = HEADING_HEIGHT;
        ui.spacing_mut().button_padding.y = 1.0;

        ui.horizontal(|ui| {
            // Muted, like the section headings in Prune.
            ui.weak("History");

            // Right to left, which puts the buttons against the far edge: the
            // first one drawn is the furthest over. The search box, drawn last,
            // gets the room that is left.
            let right_to_left: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right_to_left, |ui| {
                about.button(ui);
                state.clear_button.button(ui, anything_listed);
                // Both are drawn before they are asked about: with `||` between
                // the calls, a `true` from the first would skip the second.
                let order_changed: bool = draw_order(ui, &mut state.order);
                let search_changed: bool = draw_search(ui, &mut state.search);
                order_changed || search_changed
            })
            .inner
        })
        .inner
    });

    row.inner
}

/// The dropdown that chooses the order. `true` for the redraw in which the choice
/// changes.
fn draw_order(ui: &mut egui::Ui, order: &mut Order) -> bool {
    let before: Order = *order;
    let combo_box: egui::ComboBox = egui::ComboBox::from_id_salt("history order");

    let response: egui::Response = combo_box
        .selected_text(order.name())
        .width(ORDER_WIDTH)
        .show_ui(ui, |ui| {
            for choice in Order::ALL {
                // Stores `choice` in `order` when clicked.
                ui.selectable_value(order, choice, choice.name());
            }
        })
        .response;
    // It has no label of its own, so a screen reader is given one.
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label("History order"));

    *order != before
}

/// The search box, with a × in it while there is something to clear. `true` for
/// the redraw in which what is in it changes.
fn draw_search(ui: &mut egui::Ui, search: &mut String) -> bool {
    // A name for the space the × goes in. egui keeps the text out of that space,
    // and says afterwards where it is.
    let clear_space: egui::IdSalt = egui::IdSalt::new("clear search");
    let something_typed: bool = !search.is_empty();

    let mut field: egui::TextEdit<'_> = egui::TextEdit::singleline(search)
        .hint_text("Search")
        .margin(egui::Margin::symmetric(8, 1))
        .desired_width(f32::INFINITY);
    if something_typed {
        // A "suffix" sits inside the box, after the text.
        field = field.suffix(egui::Atom::custom(clear_space, CLEAR_SEARCH_SIZE));
    }
    // `show` instead of `ui.add`, as it also says where that space ended up.
    let output: egui::text_edit::TextEditOutput = field.show(ui);
    let space: Option<egui::Rect> = output.response.rect(clear_space);
    let response: egui::Response = output.response.response;

    if let Some(space) = space {
        let button: egui::Button<'_> = egui::Button::new("×")
            .frame(false)
            .min_size(egui::Vec2::ZERO);
        // `place` puts it just there, without moving what is drawn after.
        let button: egui::Response = ui
            .place(space, button)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Clear search");
        // A screen reader would otherwise call it "times".
        ui.ctx()
            .accesskit_node_builder(button.id, |node| node.set_label("Clear search"));

        if button.clicked() {
            search.clear();
            // Back to the box, ready for another search.
            response.request_focus();
            // The box has been drawn for this redraw, so ask for another.
            ui.ctx().request_repaint();
            return true;
        }
    }

    // In egui, Escape takes the keyboard from a field. Here it empties it too,
    // as a Mac's search boxes do.
    if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        search.clear();
        return true;
    }

    response.changed()
}

/// Draws the rows for `entries`, in the order given.
fn draw_list(
    ui: &mut egui::Ui,
    entries: &[&Entry],
    nothing_to_show: &str,
    back_to_top: bool,
) -> Option<Action> {
    let mut action: Option<Action> = None;

    // The same box as the text areas: their background and the theme's border.
    let frame: egui::Frame = egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(ui.visuals().widgets.noninteractive.corner_radius)
        .inner_margin(egui::Margin::symmetric(12, 6));

    frame.show(ui, |ui| {
        // Before the scroll area is made, because it draws its bar with the
        // style of the `ui` around it.
        style_scroll_bar(ui);
        // Rows are shorter and closer together than in the rest of the app. Also
        // set before, because `show_rows` measures with the outer `ui`.
        ui.spacing_mut().interact_size.y = ROW_HEIGHT;
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);

        let mut scroll_area: egui::ScrollArea = egui::ScrollArea::vertical()
            .id_salt("history")
            // Keeps the box full size, however few rows there are.
            .auto_shrink(false)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible);
        // A new search or order starts from the top of its list.
        if back_to_top {
            scroll_area = scroll_area.vertical_scroll_offset(0.0);
        }

        // `show_rows` hands the closure the range of rows that are in view, so
        // a long history costs no more to draw than a short one.
        scroll_area.show_rows(ui, ROW_HEIGHT, entries.len(), |ui, in_view| {
            // egui lets you select a label's text with the mouse, which would
            // take the clicks meant for the row.
            ui.style_mut().interaction.selectable_labels = false;

            if entries.is_empty() {
                ui.weak(nothing_to_show);
            }

            // `in_view` is a range, such as 40..72, which picks out that slice.
            for entry in &entries[in_view] {
                if let Some(asked) = draw_entry(ui, entry) {
                    // A closure can change a variable from around it, with no
                    // need for anything like PHP's `use (&$action)`.
                    action = Some(asked);
                }
            }
        });
    });

    action
}

/// Changes how the scroll bar looks in this `ui` and the ones inside it.
fn style_scroll_bar(ui: &mut egui::Ui) {
    // egui's usual bar floats over the content and is hidden until the mouse is
    // near. A "solid" one has a strip of its own.
    ui.spacing_mut().scroll = ScrollStyle::solid();

    // The handle takes its colour from a widget's fill. The buttons' fill barely
    // shows on this box, so use lighter Prune colours: at rest, then hovered.
    ui.visuals_mut().widgets.inactive.bg_fill = theme::BORDER;
    ui.visuals_mut().widgets.hovered.bg_fill = theme::ACCENT;
}

/// Draws one row, and answers with what was asked of it, if anything.
fn draw_entry(ui: &mut egui::Ui, entry: &Entry) -> Option<Action> {
    // A `ui` that notices clicks anywhere inside it, not only on its text.
    let clickable: egui::UiBuilder = egui::UiBuilder::new().sense(egui::Sense::click());

    let row: egui::InnerResponse<()> = ui.scope_builder(clickable, |ui| {
        // egui knows this from the frame before, so it can be asked before the
        // row is drawn. A row stays lit while its menu is open, to show which
        // one the menu is for.
        let row: egui::Response = ui.response();
        let background: egui::Color32 = if row.hovered() || row.context_menu_opened() {
            // The buttons' hover colour.
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            egui::Color32::TRANSPARENT
        };

        let frame: egui::Frame = egui::Frame::new()
            .fill(background)
            .corner_radius(ROW_CORNERS)
            .inner_margin(egui::Margin::symmetric(4, 0));

        frame.show(ui, |ui| draw_columns(ui, entry));
    });

    // Tab and the arrow keys move the keyboard from row to row.
    if row.response.has_focus() {
        draw_outline(ui, row.response.rect);
    }
    // The list follows the keyboard, with a row to spare above and below: only
    // rows near view are drawn, and the keyboard cannot move to one that isn't.
    // Only as it arrives, so that the mouse wheel can still scroll away.
    if keyboard_just_arrived(ui, &row.response) {
        let with_neighbours: egui::Rect = row.response.rect.expand2(egui::vec2(0.0, ROW_HEIGHT));
        ui.scroll_to_rect(with_neighbours, None);
    }

    let mut delete: bool = false;
    // egui opens this menu on a right-click, and draws nothing until then.
    row.response.context_menu(|ui| {
        if ui.button("Delete").clicked() {
            delete = true;
        }
    });
    // Only the row that has the keyboard listens for the delete key.
    if row.response.has_focus() && take_delete_key(ui) {
        delete = true;
    }

    let clicked: bool = row
        .response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();

    // The list is only borrowed, so `clone` makes copies to hand back.
    if delete {
        Some(Action::Delete(entry.method.clone(), entry.url.clone()))
    } else if clicked {
        Some(Action::Load(entry.method.clone(), entry.url.clone()))
    } else {
        None
    }
}

/// Whether the delete key has just been pressed. If it was, nothing drawn later
/// will see it.
fn take_delete_key(ui: &egui::Ui) -> bool {
    ui.input_mut(|input| {
        // The key marked "delete" on a Mac is egui's `Backspace`, and its
        // `Delete` is the forward delete key of a full-size keyboard.
        input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace)
            || input.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
    })
}

/// True for the first redraw in which this row has the keyboard, however it got
/// there. egui's own `gained_focus` misses a move made with the arrow keys.
fn keyboard_just_arrived(ui: &egui::Ui, row: &egui::Response) -> bool {
    let has_it: bool = row.has_focus();
    // egui can keep a value for us from one redraw to the next, filed under an
    // id. This one is made from the row's own.
    let id: egui::Id = row.id.with("had the keyboard");
    let had_it: bool = ui.data(|data| data.get_temp(id)).unwrap_or(false);
    ui.data_mut(|data| data.insert_temp(id, has_it));

    has_it && !had_it
}

/// Marks the row that Enter would load.
fn draw_outline(ui: &egui::Ui, row: egui::Rect) {
    // Painted over the row rather than given to its frame, which would make it
    // taller, and `show_rows` counts on every row being `ROW_HEIGHT`.
    ui.painter().rect_stroke(
        row,
        ROW_CORNERS,
        // The border the buttons and dropdowns get when they have the keyboard.
        ui.visuals().widgets.active.bg_stroke,
        egui::StrokeKind::Inside,
    );
}

fn draw_columns(ui: &mut egui::Ui, entry: &Entry) {
    ui.horizontal(|ui| {
        // The method gets a fixed width, so the URLs line up.
        let method_size: egui::Vec2 = egui::vec2(72.0, ui.spacing().interact_size.y);
        let left_to_right: egui::Layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(method_size, left_to_right, |ui| {
            ui.set_min_width(method_size.x);
            ui.label(entry.method.as_str());
        });

        // From the far edge inwards: the time, then the badge. The URL gets the
        // space left over.
        let right_to_left: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right_to_left, |ui| {
            // `%d %b` gives "24 Dec" and `%H:%M:%S` gives "21:05:33".
            let sent_at: String = entry.sent_at.format("%d %b %H:%M:%S").to_string();
            ui.weak(sent_at);
            draw_badge(ui, entry.outcome);

            ui.with_layout(left_to_right, |ui| {
                // Cut short with "…" if it doesn't fit. Hovering shows it all.
                let shown_url: &str = url_parts::without_https(&entry.url);
                ui.add(egui::Label::new(shown_url).truncate());
            });
        });
    });
}

/// egui has no badge widget, so this is a small rounded box with text in it.
fn draw_badge(ui: &mut egui::Ui, outcome: Outcome) {
    // A tuple: two values handed back together, and named on the left.
    let text: &str = outcome.label();
    let colour: egui::Color32 = match outcome {
        Outcome::Waiting => ui.visuals().weak_text_color(),
        Outcome::Replied(status) => status_colour(status),
        Outcome::Failed => theme::FAILURE,
    };

    let frame: egui::Frame = egui::Frame::new()
        // The text's own colour, faded, behind it.
        .fill(colour.gamma_multiply(0.2))
        .corner_radius(6);

    frame.show(ui, |ui| {
        // The same size for "…" as for "404", so the badges line up.
        let size: egui::Vec2 = egui::vec2(38.0, 20.0);
        let centred: egui::Layout =
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
        ui.allocate_ui_with_layout(size, centred, |ui| {
            ui.label(egui::RichText::new(text).size(13.0).color(colour));
        });
    });
}

fn status_colour(status: StatusCode) -> egui::Color32 {
    // A `match` can test ranges. `..=` includes the last number.
    match status.as_u16() {
        200..=299 => theme::SUCCESS,
        400..=499 => theme::WARNING,
        500..=599 => theme::FAILURE,
        // Such as a redirect: it neither worked nor went wrong.
        _ => theme::INFO,
    }
}
