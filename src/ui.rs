// Each line is a file in `src/ui/`. `pub` lets code outside `ui` use it, so
// those without it are helpers for the files in here only. A part of the window
// with helpers of its own has a folder too, such as `ui/request/`.
pub mod about;
pub mod history_panel;
mod json_colour;
pub mod request;
pub mod response;
pub mod style;
mod tabs;
mod text_area;
mod theme;
pub mod top_bar;
pub mod zoom;
