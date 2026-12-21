//! What an app and a platform shell say to each other. The same types are implemented by
//! the macOS shell, the Windows shell and the headless renderer.

use crate::ui::{Ui, WindowId};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Role {
    #[default]
    None,
    Separator,
    About,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Minimize,
    Zoom,
    Close,
    FullScreen,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

#[derive(Clone, Debug, Default)]
pub struct MenuItem {
    pub title: String,
    pub id: u32,
    /// Key of the shortcut, e.g. "s", and its modifiers as `Mods` kind bits.
    pub key: String,
    pub mods: u16,
    pub checked: bool,
    pub disabled: bool,
    pub role: Role,
    pub submenu: Vec<MenuItem>,
}

impl MenuItem {
    pub fn new(title: &str, id: u32) -> MenuItem {
        MenuItem { title: title.to_string(), id, ..MenuItem::default() }
    }
    pub fn key(mut self, key: &str, mods: u16) -> MenuItem {
        self.key = key.to_string();
        self.mods = mods;
        self
    }
    pub fn checked(mut self, on: bool) -> MenuItem {
        self.checked = on;
        self
    }
    pub fn disabled(mut self, off: bool) -> MenuItem {
        self.disabled = off;
        self
    }
    pub fn role(title: &str, role: Role) -> MenuItem {
        MenuItem { title: title.to_string(), role, ..MenuItem::default() }
    }
    pub fn separator() -> MenuItem {
        MenuItem { role: Role::Separator, ..MenuItem::default() }
    }
    pub fn submenu(title: &str, items: Vec<MenuItem>) -> MenuItem {
        MenuItem { title: title.to_string(), submenu: items, ..MenuItem::default() }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Menu {
    pub title: String,
    pub items: Vec<MenuItem>,
}

#[derive(Clone, Debug)]
pub struct WindowDesc {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub min_width: f32,
    pub min_height: f32,
    /// A small window that floats above other apps and never takes the keyboard.
    pub panel: bool,
    /// Name under which the system remembers the window's place and size.
    pub autosave: String,
}

pub enum Request {
    OpenWindow(WindowId, WindowDesc),
    ShowWindow(WindowId),
    HideWindow(WindowId),
    Redraw(WindowId),
    RedrawAll,
    MenuBar(Vec<Menu>),
    /// The menu behind the menu-bar (or tray) icon.
    StatusMenu(Vec<MenuItem>),
    OpenFile { tag: u32, title: String },
    SaveFile { tag: u32, title: String, name: String },
    Copy(String),
    OpenUrl(String),
    Quit,
}

/// Wakes the interface thread from another thread; the app's `woke` is called soon after.
#[derive(Clone)]
pub struct Waker(pub Arc<dyn Fn() + Send + Sync>);

impl Waker {
    pub fn wake(&self) {
        (self.0)()
    }
    pub fn none() -> Waker {
        Waker(Arc::new(|| {}))
    }
}

/// Questions the app can ask the platform at any time.
pub trait Queries {
    fn window_visible(&self, _id: WindowId) -> bool {
        false
    }
    fn clipboard(&self) -> Option<String> {
        None
    }
}

pub struct NoQueries;
impl Queries for NoQueries {}

pub struct Host {
    pub requests: Vec<Request>,
    pub waker: Waker,
    pub queries: Box<dyn Queries>,
}

impl Host {
    pub fn headless() -> Host {
        Host { requests: Vec::new(), waker: Waker::none(), queries: Box::new(NoQueries) }
    }
    pub fn open_window(&mut self, id: WindowId, desc: WindowDesc) {
        self.requests.push(Request::OpenWindow(id, desc));
    }
    pub fn show_window(&mut self, id: WindowId) {
        self.requests.push(Request::ShowWindow(id));
    }
    pub fn hide_window(&mut self, id: WindowId) {
        self.requests.push(Request::HideWindow(id));
    }
    pub fn redraw(&mut self, id: WindowId) {
        self.requests.push(Request::Redraw(id));
    }
    pub fn redraw_all(&mut self) {
        self.requests.push(Request::RedrawAll);
    }
    pub fn set_menu_bar(&mut self, menus: Vec<Menu>) {
        self.requests.push(Request::MenuBar(menus));
    }
    pub fn set_status_menu(&mut self, items: Vec<MenuItem>) {
        self.requests.push(Request::StatusMenu(items));
    }
    pub fn open_file(&mut self, tag: u32, title: &str) {
        self.requests.push(Request::OpenFile { tag, title: title.to_string() });
    }
    pub fn save_file(&mut self, tag: u32, title: &str, name: &str) {
        self.requests.push(Request::SaveFile { tag, title: title.to_string(), name: name.to_string() });
    }
    pub fn copy(&mut self, text: &str) {
        self.requests.push(Request::Copy(text.to_string()));
    }
    pub fn open_url(&mut self, url: &str) {
        self.requests.push(Request::OpenUrl(url.to_string()));
    }
    pub fn quit(&mut self) {
        self.requests.push(Request::Quit);
    }
}

pub trait App {
    /// Called once, before the event loop starts: open windows and set menus here.
    fn start(&mut self, host: &mut Host);
    /// Describe one window. Called whenever something happened in it.
    fn frame(&mut self, window: WindowId, ui: &mut Ui, host: &mut Host);
    fn menu(&mut self, _id: u32, _host: &mut Host) {}
    /// Called a few times a second.
    fn tick(&mut self, _host: &mut Host) {}
    /// Called on the interface thread after another thread used the `Waker`.
    fn woke(&mut self, _host: &mut Host) {}
    /// Another app came to the front. The identifier is a bundle identifier or executable name.
    fn front_app(&mut self, _id: &str, _host: &mut Host) {}
    fn file_chosen(&mut self, _tag: u32, _path: Option<PathBuf>, _host: &mut Host) {}
    fn window_closed(&mut self, _window: WindowId, _host: &mut Host) {}
    fn quitting(&mut self) {}
}
