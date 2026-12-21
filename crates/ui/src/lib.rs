//! Wikkey's own window toolkit: a software canvas, the keycap lettering, an immediate-mode
//! interface layer and thin shells over the native window systems. No dependencies beyond
//! the operating system.

pub mod canvas;
pub mod headless;
pub mod legend;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod shell;
pub mod ui;

pub use canvas::{pt, rect, rgb, Color, Pixmap, Point, Rect};
pub use legend::Icon;
