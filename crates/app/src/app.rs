//! The app: its state, its menus, and how it talks to the key reader.

use crate::board::{flavor_for, form_for, Legends};
use crate::editor::Pick;
use crate::store::Store;
use crate::tester::Tester;
use std::path::PathBuf;
use wikkey_core::layout::Form;
use wikkey_core::presets::PRESETS;
use wikkey_core::{Action, Command, Flavor, Key, Mods, Profile};
use wikkey_hook::{Hook, Snapshot};
use wikkey_ui::shell::{App, Host, Menu, MenuItem, Role, WindowDesc};
use wikkey_ui::ui::{Ui, WindowId};

pub const MAIN: WindowId = 1;
pub const ONSCREEN: WindowId = 2;

pub const VIEWS: [&str; 5] = ["Keys", "Shortcuts", "Combinations", "Options", "Try"];
pub const V_KEYS: usize = 0;
pub const V_SHORTCUTS: usize = 1;
pub const V_COMBOS: usize = 2;
pub const V_OPTIONS: usize = 3;
pub const V_TRY: usize = 4;

const M_NEW: u32 = 10;
const M_DUPLICATE: u32 = 11;
const M_IMPORT: u32 = 12;
const M_EXPORT: u32 = 13;
const M_DELETE: u32 = 14;
const M_UNDO: u32 = 20;
const M_REDO: u32 = 21;
const M_VIEW: u32 = 30;
const M_SIDEBAR: u32 = 40;
const M_INSPECTOR: u32 = 41;
const M_BOTTOM: u32 = 42;
const M_ONSCREEN: u32 = 43;
const M_PAUSE: u32 = 50;
const M_LOCK: u32 = 51;
const M_NEXT: u32 = 52;
const M_OPEN: u32 = 53;
const M_FOLDER: u32 = 54;
const M_PROFILE: u32 = 1000;

const F_IMPORT: u32 = 1;
const F_EXPORT: u32 = 2;

pub const OWN_ID: &str = "com.slipperysign.wikkey";

pub struct Wikkey {
    pub store: Store,
    pub(crate) hook: Option<Hook>,
    /// False when drawing pictures without a screen: no key reader, nothing written.
    pub(crate) live: bool,
    pub(crate) hidden: bool,
    pub sel: usize,
    pub layer: usize,
    pub key: Option<Key>,
    pub row: Option<usize>,
    pub(crate) pick: Pick,
    pub(crate) legends: Legends,
    pub(crate) hardware: Option<&'static str>,
    pub(crate) perm: bool,
    pub(crate) snap: Snapshot,
    sent_pause: bool,
    pub(crate) in_front: bool,
    pub(crate) front: String,
    last: Profile,
    undo: Vec<(usize, Profile)>,
    redo: Vec<(usize, Profile)>,
    last_edit: f64,
    save_at: Option<f64>,
    pushed: Option<Profile>,
    menu_state: String,
    pub(crate) tester: Tester,
    pub(crate) latched: Vec<Key>,
    pub(crate) osk_down: Option<Key>,
    pub(crate) notice: Option<(String, f64)>,
    pub(crate) confirm_delete: bool,
    pub(crate) search: String,
    pub(crate) time: f64,
    pub(crate) autostart: bool,
    pub(crate) inspector_h: f32,
    pub(crate) options_h: f32,
    /// Where the Keys view last drew the keyboard, and the size of its keys.
    pub(crate) board_at: Option<crate::board::Placement>,
    pub(crate) board_unit: f32,
    /// Where the key inspector last drew its "What it does" menu.
    pub(crate) what_it_does: Option<wikkey_ui::Rect>,
    /// How far the strip of profiles is scrolled, the profile it last scrolled into view,
    /// and the profile its pop-up menu is for.
    pub(crate) strip_off: f32,
    pub(crate) strip_sel: usize,
    pub(crate) strip_menu: usize,
    /// The height of the content of the key behaviour panel, for its scrolling.
    pub(crate) deck_h: f32,
    /// The key and the way a new "switched on by" for a layer is being set up with.
    pub(crate) switch_key: Key,
    pub(crate) switch_how: usize,
    /// The layer whose menu is open in the layer tabs.
    pub(crate) layer_menu: usize,
    /// When macOS was last asked for the permission.
    pub(crate) asked_at: Option<f64>,
    /// The keyboard layouts the system has, read when the language list is first opened,
    /// and what is typed in its search box.
    pub(crate) layout_list: Vec<(String, String)>,
    pub(crate) lang_search: String,
    /// Which level of a layout a fill takes: 0 plain and Shift, 1 Option and Option-Shift.
    pub(crate) fill_level: usize,
}

impl Wikkey {
    pub fn new(dir: PathBuf, live: bool, hidden: bool) -> Wikkey {
        let store = Store::open(&dir, live);
        let sel = store.active_index();
        let last = store.entries[sel].profile.clone();
        let mut app = Wikkey {
            tester: Tester::new(last.clone()),
            last,
            store,
            hook: None,
            live,
            hidden,
            sel,
            layer: 0,
            key: None,
            row: None,
            pick: Pick::default(),
            legends: Legends::default(),
            hardware: None,
            perm: !live,
            snap: Snapshot::default(),
            sent_pause: false,
            in_front: true,
            front: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: 0.0,
            save_at: None,
            pushed: None,
            menu_state: String::new(),
            latched: Vec::new(),
            osk_down: None,
            notice: None,
            confirm_delete: false,
            search: String::new(),
            time: 0.0,
            autostart: live && crate::autostart::enabled(),
            inspector_h: 0.0,
            options_h: 0.0,
            board_at: None,
            board_unit: 48.0,
            what_it_does: None,
            strip_off: 0.0,
            strip_sel: usize::MAX,
            strip_menu: 0,
            deck_h: 0.0,
            switch_key: Key::RIGHT_ALT,
            switch_how: 0,
            layer_menu: 0,
            asked_at: None,
            layout_list: Vec::new(),
            lang_search: String::new(),
            fill_level: 0,
        };
        app.store.prefs.active = app.profile().name.clone();
        app.read_layout();
        app
    }

    pub fn profile(&self) -> &Profile {
        &self.store.entries[self.sel].profile
    }
    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.store.entries[self.sel].profile
    }
    pub fn form(&self) -> Form {
        form_for(self.profile(), self.hardware)
    }
    pub fn flavor(&self) -> Flavor {
        flavor_for(self.profile(), &self.form())
    }

    /// Reads what the system's layout prints on the keys, if it changed.
    /// Without a screen (pictures, tests) the built-in US legends and the ANSI shape are
    /// used, so that nothing depends on the machine.
    pub(crate) fn read_layout(&mut self) {
        if !self.live {
            return;
        }
        let name = wikkey_hook::layout_name();
        if name != self.legends.layout || self.legends.layout.is_empty() {
            self.legends = Legends::load(name, |k| wikkey_hook::legend(k, false, false));
            self.hardware = wikkey_hook::hardware_form();
        }
    }

    pub(crate) fn say(&mut self, text: &str) {
        self.notice = Some((text.to_string(), self.time + 5.0));
    }

    pub fn select(&mut self, index: usize) {
        if index >= self.store.entries.len() {
            return;
        }
        self.sel = index;
        self.layer = 0;
        self.key = None;
        self.row = None;
        self.confirm_delete = false;
        self.last = self.profile().clone();
        self.store.prefs.active = self.last.name.clone();
        self.save_at = Some(self.time);
    }

    pub(crate) fn add_profile(&mut self, profile: Profile) {
        let i = self.store.add(profile);
        self.undo.clear();
        self.redo.clear();
        self.select(i);
    }

    pub(crate) fn delete_profile(&mut self) {
        self.store.remove(self.sel);
        self.undo.clear();
        self.redo.clear();
        self.select(self.sel.min(self.store.entries.len() - 1));
    }

    pub(crate) fn add_preset(&mut self, index: usize) {
        if let Some(p) = PRESETS.get(index) {
            self.add_profile(p.profile());
        }
    }

    /// Notices that the profile was edited: remembers the old state for Undo and schedules
    /// saving. Edits close together count as one step.
    pub(crate) fn after_frame(&mut self) {
        let layers = self.profile().layers.len();
        if self.layer >= layers {
            self.layer = layers - 1;
        }
        if *self.profile() == self.last {
            return;
        }
        let fresh = self.time - self.last_edit > 0.8 || self.undo.last().map(|u| u.0) != Some(self.sel);
        if fresh {
            self.undo.push((self.sel, self.last.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_edit = self.time;
        self.last = self.profile().clone();
        self.store.prefs.active = self.last.name.clone();
        self.save_at = Some(self.time + 0.5);
    }

    fn step_history(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some((index, profile)) = from.pop() else { return };
        if index >= self.store.entries.len() {
            return;
        }
        to.push((index, self.store.entries[index].profile.clone()));
        self.store.entries[index].profile = profile;
        self.sel = index;
        self.last = self.profile().clone();
        self.store.prefs.active = self.last.name.clone();
        self.last_edit = 0.0;
        self.save_at = Some(self.time);
    }

    pub(crate) fn bypass(&self) -> bool {
        self.in_front && (self.store.prefs.view == V_TRY || self.pick.capture)
    }

    pub(crate) fn toggle_onscreen(&mut self, host: &mut Host) {
        self.store.prefs.onscreen = !self.store.prefs.onscreen;
        if self.store.prefs.onscreen {
            host.show_window(ONSCREEN);
        } else {
            host.hide_window(ONSCREEN);
        }
        self.save_at = Some(self.time);
    }

    /// Brings the key reader in step with the app, and the app with the key reader.
    pub(crate) fn sync(&mut self, host: &mut Host) {
        if let Some(hook) = &self.hook {
            self.perm = Hook::permission();
            if self.pushed.as_ref() != Some(&self.store.entries[self.sel].profile) {
                let p = self.store.entries[self.sel].profile.clone();
                hook.set_profile(p.clone());
                self.pushed = Some(p);
            }
            if self.perm && !hook.running() {
                if let Err(e) = hook.start() {
                    self.notice = Some((e, self.time + 8.0));
                }
            }
            let snap = hook.snapshot();
            let bypass = self.in_front && (self.store.prefs.view == V_TRY || self.pick.capture);
            if snap.paused != self.sent_pause && !bypass {
                // Paused or resumed from the keyboard.
                self.store.prefs.paused = snap.paused;
                self.sent_pause = snap.paused;
                self.save_at = Some(self.time);
            }
            let want = self.store.prefs.paused || bypass;
            if want != self.sent_pause {
                hook.set_paused(want);
                self.sent_pause = want;
            }
            hook.service();
            hook.set_watch(self.store.prefs.onscreen || host.queries.window_visible(MAIN));
            let commands = hook.take_commands();
            self.snap = hook.snapshot();
            for c in commands {
                match c {
                    Command::Profile(name) => {
                        if let Some(i) = self.store.entries.iter().position(|e| e.profile.name.eq_ignore_ascii_case(&name)) {
                            self.select(i);
                        }
                    }
                    Command::NextProfile => self.select((self.sel + 1) % self.store.entries.len()),
                    Command::OnScreen => self.toggle_onscreen(host),
                    _ => {}
                }
            }
        }
        self.menus(host);
    }

    fn menus(&mut self, host: &mut Host) {
        let p = &self.store.prefs;
        let state = format!(
            "{:?}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.store.names(),
            self.sel,
            p.sidebar,
            p.inspector,
            p.bottom,
            p.onscreen,
            p.paused,
            p.view,
            self.snap.locked,
            self.undo.len(),
            self.redo.len()
        );
        if state == self.menu_state {
            return;
        }
        self.menu_state = state;
        let cmd = Mods::CMD;
        let mut profiles: Vec<MenuItem> = self.store.names().iter().enumerate().map(|(i, n)| MenuItem::new(n, M_PROFILE + i as u32).checked(i == self.sel)).collect();
        let pause = MenuItem::new(if p.paused { "Resume" } else { "Pause" }, M_PAUSE);
        let lock = MenuItem::new("Lock Keyboard for Cleaning", M_LOCK).checked(self.snap.locked);
        let onscreen = MenuItem::new("On-screen Keyboard", M_ONSCREEN).checked(p.onscreen);
        let mut view: Vec<MenuItem> = VIEWS.iter().enumerate().map(|(i, v)| MenuItem::new(v, M_VIEW + i as u32).key(&format!("{}", i + 1), cmd).checked(p.view == i)).collect();
        view.push(MenuItem::separator());
        view.push(MenuItem::new(if p.sidebar { "Hide Profile Strip" } else { "Show Profile Strip" }, M_SIDEBAR).key("s", cmd | Mods::CTRL));
        view.push(MenuItem::new(if p.inspector { "Hide Key Panel" } else { "Show Key Panel" }, M_INSPECTOR).key("0", cmd | Mods::ALT));
        view.push(MenuItem::new(if p.bottom { "Hide Notes" } else { "Show Notes" }, M_BOTTOM).key("y", cmd | Mods::SHIFT));
        view.push(MenuItem::separator());
        view.push(onscreen.clone().key("k", cmd));
        view.push(MenuItem::role("Enter Full Screen", Role::FullScreen));
        let mut profile_menu = vec![pause.clone().key("p", cmd | Mods::SHIFT), lock.clone(), MenuItem::new("Next Profile", M_NEXT).key("]", cmd), MenuItem::separator()];
        profile_menu.extend(profiles.iter().cloned());
        let bar = vec![
            Menu {
                title: "Wikkey".into(),
                items: vec![
                    MenuItem::role("About Wikkey", Role::About),
                    MenuItem::separator(),
                    MenuItem::role("Hide Wikkey", Role::Hide),
                    MenuItem::role("Hide Others", Role::HideOthers),
                    MenuItem::role("Show All", Role::ShowAll),
                    MenuItem::separator(),
                    MenuItem::role("Quit Wikkey", Role::Quit),
                ],
            },
            Menu {
                title: "File".into(),
                items: vec![
                    MenuItem::new("New Profile", M_NEW).key("n", cmd),
                    MenuItem::new("Duplicate Profile", M_DUPLICATE).key("d", cmd),
                    MenuItem::separator(),
                    MenuItem::new("Import Profile\u{2026}", M_IMPORT).key("o", cmd),
                    MenuItem::new("Export Profile\u{2026}", M_EXPORT).key("e", cmd | Mods::SHIFT),
                    MenuItem::new("Show Profiles Folder", M_FOLDER),
                    MenuItem::separator(),
                    MenuItem::new("Delete Profile", M_DELETE),
                    MenuItem::role("Close Window", Role::Close),
                ],
            },
            Menu {
                title: "Edit".into(),
                items: vec![
                    MenuItem::new("Undo", M_UNDO).key("z", cmd).disabled(self.undo.is_empty()),
                    MenuItem::new("Redo", M_REDO).key("z", cmd | Mods::SHIFT).disabled(self.redo.is_empty()),
                    MenuItem::separator(),
                    MenuItem::role("Cut", Role::Cut),
                    MenuItem::role("Copy", Role::Copy),
                    MenuItem::role("Paste", Role::Paste),
                    MenuItem::role("Select All", Role::SelectAll),
                ],
            },
            Menu { title: "View".into(), items: view },
            Menu { title: "Profile".into(), items: profile_menu },
            Menu { title: "Window".into(), items: vec![MenuItem::role("Minimize", Role::Minimize), MenuItem::role("Zoom", Role::Zoom)] },
        ];
        host.set_menu_bar(bar);
        profiles.push(MenuItem::separator());
        profiles.extend([pause, onscreen, lock, MenuItem::separator(), MenuItem::new("Open Wikkey", M_OPEN), MenuItem::role("Quit Wikkey", Role::Quit)]);
        host.set_status_menu(profiles);
    }
}

/// Fills a layer with a language: every letter, digit and symbol key types what it types
/// in the system layout with this id, the Shift half too; with `option`, what it types
/// with Option (AltGr) held. A layer with a made-up name ("Layer 2") is named after the
/// language. Each dead key of the layout gets a layer of its own just after this one,
/// "French ^" say, which it switches on for the next key: that layer holds the accented
/// letters. Returns how many keys were set and the accents made.
pub(crate) fn fill_layer(p: &mut Profile, layer: usize, layout_id: &str, lang: &str, option: bool) -> (usize, Vec<String>) {
    let keys: Vec<Key> = wikkey_core::key::KEYS
        .iter()
        .filter(|i| matches!(i.group, wikkey_core::Group::Letter | wikkey_core::Group::Digit | wikkey_core::Group::Symbol | wikkey_core::Group::Intl))
        .map(|i| i.key)
        .collect();
    let fill = wikkey_hook::layout_fill(layout_id, &keys, option);

    // The accent layers of an earlier fill go; this fill makes its own.
    let old = p.layers[layer].name.clone();
    let mut stale = Vec::new();
    for a in p.layers[layer].keys.values() {
        a.visit(&mut |a| {
            if let Action::LayerOneShot(n) = a {
                if n.starts_with(&format!("{old} ")) {
                    stale.push(n.clone());
                }
            }
        });
    }
    for name in stale {
        if let Some(i) = p.layer_index(&name).filter(|i| *i > layer) {
            delete_layer(p, i);
        }
    }
    let named = if option { format!("{lang} {}", if cfg!(target_os = "macos") { "with Option" } else { "with AltGr" }) } else { lang.to_string() };
    if p.layers[layer].name.starts_with("Layer ") && p.layer_index(&named).is_none() {
        rename_layer(p, layer, &named);
    }
    let name = p.layers[layer].name.clone();

    let mut accent_names = Vec::new();
    let mut marks = Vec::new();
    for (i, accent) in fill.accents.iter().enumerate() {
        let mark = if accent.mark.is_empty() { format!("accent {}", i + 1) } else { accent.mark.clone() };
        let base = format!("{name} {mark}");
        let unique = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base} {n}"))).find(|n| p.layer_index(n).is_none()).unwrap_or(base);
        let mut l = wikkey_core::Layer { name: unique.clone(), ..wikkey_core::Layer::default() };
        // Only what the accent changes: an accented letter, or the accent alone on Space.
        // Other keys fall through and type as they are.
        for (k, plain, shift) in accent.keys.iter().filter(|(k, plain, _)| *k == Key::SPACE || plain.chars().count() == 1) {
            let shift = shift.clone().filter(|s| s.chars().count() == 1);
            l.keys.insert(*k, Action::Text { plain: plain.clone(), shift });
        }
        p.layers.insert(layer + 1 + i, l);
        accent_names.push(unique);
        marks.push(mark);
    }
    let action = |t: &wikkey_hook::Typed| match t {
        wikkey_hook::Typed::Text(s) => Action::Text { plain: s.clone(), shift: None },
        wikkey_hook::Typed::Accent(i) => Action::LayerOneShot(accent_names[*i].clone()),
    };
    let n = fill.keys.len();
    for (k, plain, shift) in &fill.keys {
        let a = match (plain, shift) {
            (wikkey_hook::Typed::Text(a), None) => Action::Text { plain: a.clone(), shift: None },
            (wikkey_hook::Typed::Text(a), Some(wikkey_hook::Typed::Text(b))) => Action::Text { plain: a.clone(), shift: Some(b.clone()) },
            (plain, None) => action(plain),
            (plain, Some(shift)) => Action::ByShift { plain: Box::new(action(plain)), shift: Box::new(action(shift)) },
        };
        p.layers[layer].keys.insert(*k, a);
    }
    (n, marks)
}

/// Whether an action switches on the layer of that name, itself or in one of its halves.
pub(crate) fn refers_to_layer(a: &Action, name: &str) -> bool {
    match a {
        Action::LayerHold(n) | Action::LayerToggle(n) | Action::LayerOneShot(n) | Action::LayerSwitch(n) => n.eq_ignore_ascii_case(name),
        Action::TapHold { tap, hold, .. } => refers_to_layer(tap, name) || refers_to_layer(hold, name),
        Action::TapDance(list) => list.iter().any(|x| refers_to_layer(x, name)),
        Action::ByShift { plain, shift } => refers_to_layer(plain, name) || refers_to_layer(shift, name),
        _ => false,
    }
}

/// Removes a layer and every key that switched it on, so nothing points at a layer that is gone.
pub(crate) fn delete_layer(p: &mut Profile, index: usize) {
    if index == 0 || index >= p.layers.len() {
        return;
    }
    let name = p.layers.remove(index).name;
    for l in &mut p.layers {
        l.keys.retain(|_, a| !refers_to_layer(a, &name));
    }
}

/// Copies a layer, just after it, under a name not yet taken. Returns where the copy is.
pub(crate) fn duplicate_layer(p: &mut Profile, index: usize) -> usize {
    let mut copy = p.layers[index].clone();
    let base = format!("{} copy", copy.name);
    copy.name = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base} {n}"))).find(|n| p.layer_index(n).is_none()).unwrap_or(base);
    p.layers.insert(index + 1, copy);
    index + 1
}

/// Renames a layer everywhere it is mentioned.
pub(crate) fn rename_layer(p: &mut Profile, index: usize, new: &str) {
    let old = p.layers[index].name.clone();
    p.layers[index].name = new.to_string();
    fn walk(a: &mut Action, old: &str, new: &str) {
        match a {
            Action::LayerHold(n) | Action::LayerToggle(n) | Action::LayerOneShot(n) | Action::LayerSwitch(n) => {
                if n.eq_ignore_ascii_case(old) {
                    *n = new.to_string();
                }
            }
            Action::TapHold { tap, hold, .. } => {
                walk(tap, old, new);
                walk(hold, old, new);
            }
            Action::TapDance(list) => list.iter_mut().for_each(|x| walk(x, old, new)),
            Action::ByShift { plain, shift } => {
                walk(plain, old, new);
                walk(shift, old, new);
            }
            _ => {}
        }
    }
    for layer in &mut p.layers {
        layer.keys.values_mut().for_each(|a| walk(a, &old, new));
    }
    p.shortcuts.iter_mut().for_each(|s| walk(&mut s.to, &old, new));
    p.combos.iter_mut().for_each(|c| walk(&mut c.to, &old, new));
}

impl App for Wikkey {
    fn start(&mut self, host: &mut Host) {
        let main = WindowDesc { title: "Wikkey".into(), width: 1280.0, height: 800.0, min_width: 1040.0, min_height: 680.0, panel: false, autosave: "WikkeyMain".into() };
        let panel = WindowDesc { title: "Keyboard".into(), width: 760.0, height: 270.0, min_width: 420.0, min_height: 150.0, panel: true, autosave: "WikkeyKeyboard".into() };
        host.open_window(MAIN, main);
        host.open_window(ONSCREEN, panel);
        if self.hidden {
            host.hide_window(MAIN);
        }
        if self.store.prefs.onscreen {
            host.show_window(ONSCREEN);
        }
        if self.live {
            let waker = host.waker.0.clone();
            self.hook = Some(Hook::new(waker, &self.store.dir));
        }
        self.sync(host);
    }

    fn frame(&mut self, window: WindowId, ui: &mut Ui, host: &mut Host) {
        self.time = ui.time;
        if window == MAIN {
            self.pick.capture = false;
            self.main_window(ui, host);
            self.after_frame();
            if self.pushed.as_ref() != Some(self.profile()) || self.bypass() != self.sent_pause && !self.store.prefs.paused {
                self.sync(host);
            }
        } else {
            self.onscreen_window(ui, host);
        }
    }

    fn menu(&mut self, id: u32, host: &mut Host) {
        match id {
            M_NEW => self.add_profile(Profile::new("New profile")),
            M_DUPLICATE => {
                let mut p = self.profile().clone();
                p.name = format!("{} copy", p.name);
                self.add_profile(p);
            }
            M_IMPORT => host.open_file(F_IMPORT, "Choose a Wikkey profile file"),
            M_EXPORT => host.save_file(F_EXPORT, "Save this profile as a file", &format!("{}.json", self.profile().name)),
            M_DELETE => self.delete_profile(),
            M_FOLDER => {
                let folder = self.store.dir.join("profiles");
                let _ = std::fs::create_dir_all(&folder);
                host.open_url(&file_url(&folder));
            }
            M_UNDO => self.step_history(true),
            M_REDO => self.step_history(false),
            M_SIDEBAR => self.store.prefs.sidebar = !self.store.prefs.sidebar,
            M_INSPECTOR => self.store.prefs.inspector = !self.store.prefs.inspector,
            M_BOTTOM => self.store.prefs.bottom = !self.store.prefs.bottom,
            M_ONSCREEN => self.toggle_onscreen(host),
            M_PAUSE => self.store.prefs.paused = !self.store.prefs.paused,
            M_LOCK => {
                if let Some(hook) = &self.hook {
                    hook.set_locked(!self.snap.locked);
                }
            }
            M_NEXT => self.select((self.sel + 1) % self.store.entries.len()),
            M_OPEN => host.show_window(MAIN),
            _ if (M_VIEW..M_VIEW + 5).contains(&id) => {
                self.store.prefs.view = (id - M_VIEW) as usize;
                self.row = None;
            }
            _ if id >= M_PROFILE => self.select((id - M_PROFILE) as usize),
            _ => {}
        }
        self.save_at = Some(self.time);
        self.sync(host);
        host.redraw_all();
    }

    fn tick(&mut self, host: &mut Host) {
        self.time += 0.25;
        let before = (self.perm, self.snap.clone(), self.legends.layout.clone());
        self.read_layout();
        self.sync(host);
        if self.save_at.is_some_and(|t| self.time >= t) {
            self.save_at = None;
            if let Err(e) = self.store.save() {
                self.say(&e);
            }
        }
        let notice_over = self.notice.as_ref().is_some_and(|n| self.time > n.1);
        if notice_over {
            self.notice = None;
        }
        if notice_over || before != (self.perm, self.snap.clone(), self.legends.layout.clone()) {
            host.redraw_all();
        }
    }

    fn woke(&mut self, host: &mut Host) {
        let before = self.snap.clone();
        let sel = self.sel;
        self.sync(host);
        if before != self.snap || sel != self.sel {
            host.redraw_all();
        }
    }

    fn front_app(&mut self, id: &str, host: &mut Host) {
        let exe = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default();
        self.in_front = id.is_empty() || id == OWN_ID || id.eq_ignore_ascii_case(&exe);
        if !self.in_front {
            self.front = id.to_string();
            if let Some(hook) = &self.hook {
                hook.set_app(id);
            }
        }
        self.sync(host);
        host.redraw_all();
    }

    fn file_chosen(&mut self, tag: u32, path: Option<PathBuf>, host: &mut Host) {
        let Some(path) = path else { return };
        match tag {
            F_IMPORT => match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Profile::parse(&t)) {
                Ok(p) => {
                    self.add_profile(p);
                    self.store.prefs.view = V_KEYS;
                }
                Err(e) => self.say(&format!("That file could not be read as a profile: {e}")),
            },
            F_EXPORT => {
                let path = if path.extension().is_none() { path.with_extension("json") } else { path };
                match std::fs::write(&path, self.profile().to_text()) {
                    Ok(()) => self.say("Profile saved to the file."),
                    Err(e) => self.say(&format!("The file could not be written: {e}")),
                }
            }
            _ => {}
        }
        self.sync(host);
        host.redraw_all();
    }

    fn window_closed(&mut self, window: WindowId, host: &mut Host) {
        if window == ONSCREEN && self.store.prefs.onscreen {
            self.store.prefs.onscreen = false;
            self.save_at = Some(self.time);
            self.sync(host);
        }
    }

    fn quitting(&mut self) {
        let _ = self.store.save();
        if let Some(hook) = self.hook.take() {
            hook.stop();
        }
    }
}

/// A `file://` address for a folder, with the characters a URL cannot hold escaped.
pub(crate) fn file_url(path: &std::path::Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
