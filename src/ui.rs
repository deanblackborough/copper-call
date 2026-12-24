// Each line is a file in `src/ui/`. `pub` lets code outside `ui` use it, so
// `tabs` and `text_area`, without it, are helpers for the files in here only.
pub mod history_panel;
pub mod request;
pub mod response;
pub mod style;
mod tabs;
mod text_area;
mod theme;
pub mod top_bar;
