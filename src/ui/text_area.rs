use eframe::egui;

/// A scrolling text area that fills the space it is given.
pub fn show(
    ui: &mut egui::Ui,
    id: &str,
    hint: &'static str,
    // A "trait" is much like a PHP interface. `dyn` accepts any type that has
    // this one, found out while the program runs, so one function serves both
    // editable and read-only text.
    text: &mut dyn egui::TextBuffer,
) {
    // `Vec2` is a pair of numbers, here the width and height still free.
    let size: egui::Vec2 = ui.available_size();

    // Each scroll area needs its own id, or egui cannot tell them apart.
    let scroll_area: egui::ScrollArea = egui::ScrollArea::vertical().id_salt(id);

    scroll_area.show(ui, |ui| {
        let text_edit: egui::TextEdit<'_> = egui::TextEdit::multiline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .min_size(size)
            // egui draws no background behind read-only text unless asked. Large
            // areas take the darker shade, not the one for small fields.
            .background_color(ui.visuals().extreme_bg_color);
        ui.add(text_edit);
    });
}
