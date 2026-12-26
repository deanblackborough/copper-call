// Each line is a file in `src/ui/`. `pub` lets code outside `ui` use it, so
// those without it are helpers for the files in here only.
mod auth_editor;
mod header_editor;
pub mod history_panel;
mod pair_row;
mod params_editor;
mod reply_text;
pub mod request;
pub mod response;
pub mod style;
mod tabs;
mod text_area;
mod theme;
pub mod top_bar;
pub mod url_suggestions;
