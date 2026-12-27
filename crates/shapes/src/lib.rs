//! Colours, palettes and rectangles: the vocabulary shared by the drawing code and the shell.
pub mod color;
pub mod geom;
pub mod script;

pub use geom::{rect, Rect};
pub use script::{is_rtl, rtl};
