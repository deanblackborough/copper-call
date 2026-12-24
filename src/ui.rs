// Each line is a file in `src/ui/`. `pub` lets code outside `ui` use it, so
// `text_area`, without it, is a helper for the other files in here only.
pub mod request;
pub mod response;
pub mod style;
mod text_area;
mod theme;
pub mod top_bar;
