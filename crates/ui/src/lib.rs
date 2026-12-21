//! Wikkey's own window toolkit: a software canvas, the keycap lettering, an immediate-mode
//! interface layer and thin shells over the native window systems. No dependencies beyond
//! the operating system.

pub mod canvas;
pub mod headless;
pub mod legend;
#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
pub mod mac;
#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
pub use mac as platform;
#[cfg(any(windows, wikkey_check_windows))]
pub mod win;
#[cfg(any(windows, wikkey_check_windows))]
pub use win as platform;
pub mod shell;
pub mod ui;

pub use canvas::{pt, rect, rgb, Color, Pixmap, Point, Rect};
pub use legend::Icon;
