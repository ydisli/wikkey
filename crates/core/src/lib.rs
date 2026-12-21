//! Wikkey core: keys, profiles, physical keyboard forms and the remapping engine.
//!
//! This crate has no dependencies and no platform code. It does not open files, sockets or
//! processes.

pub mod engine;
pub mod json;
pub mod key;
pub mod layout;
pub mod presets;
pub mod profile;

pub use engine::{Command, Engine, KeyEvent, Output};
pub use key::{Chord, Flavor, Group, Key, Mods};
pub use profile::{Action, Combo, HoldMode, Layer, Profile, Repeat, Scope, Settings, Shortcut, Step};
