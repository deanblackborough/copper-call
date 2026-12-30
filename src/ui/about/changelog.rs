// The change log, for the About window's "What's new" page. `CHANGELOG.md` is
// built into the program, so it always matches the build. Only the shapes that
// file is written in are understood, which saves needing a Markdown library.

use eframe::egui;

use crate::ui::style;

const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

// Between one change and the next.
const LINE_SPACE: f32 = 4.0;

/// A line of the file that is shown.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    /// `## 1.1.0`
    Version(&'static str),
    /// `- Something that is new`
    Change(&'static str),
}

/// What a line of the file is, or `None` for one that isn't shown.
fn read_line(line: &'static str) -> Option<Line> {
    // `strip_prefix` gives the rest of the line, if it starts that way.
    if let Some(version) = line.strip_prefix("## ") {
        return Some(Line::Version(version));
    }

    // A case that holds a value can be used as a function, so this puts the
    // rest of the line inside `Line::Change`.
    line.strip_prefix("- ").map(Line::Change)
}

/// Draws each version and its changes, in the order the file has them.
pub fn draw(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = LINE_SPACE;

    for line in CHANGELOG.lines().filter_map(read_line) {
        match line {
            Line::Version(version) => {
                ui.add_space(f32::from(style::SPACE));
                ui.strong(format!("Version {version}"));
            }
            Line::Change(change) => {
                // The bullet stands apart, so that a long change carries on
                // under its own first word.
                ui.horizontal_top(|ui| {
                    ui.label("•");
                    ui.add(egui::Label::new(change).wrap());
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_changes_are_told_apart() {
        assert_eq!(read_line("## 1.1.0"), Some(Line::Version("1.1.0")));
        assert_eq!(read_line("- Search"), Some(Line::Change("Search")));
        assert_eq!(read_line("# Changelog"), None);
        assert_eq!(read_line(""), None);
    }

    // Guards the file itself: a change wrapped onto a second line, say, would
    // be missing from the app without anyone noticing.
    #[test]
    fn the_app_can_show_every_line_of_the_change_log() {
        for line in CHANGELOG.lines() {
            // The file's own title and the blank lines are meant to be left out.
            let left_out: bool = line.is_empty() || line.starts_with("# ");

            assert!(
                left_out || read_line(line).is_some(),
                "CHANGELOG.md has a line the app can't show: {line}"
            );
        }
    }
}
