//! The controls that edit what a key does: the key picker, the shortcut editor and the
//! editor for every kind of action.

use crate::board::LookContext;
use wikkey_core::{Action, Chord, Flavor, Group, Key, Mods, Step};
use wikkey_ui::ui::{Align, Id, Ui, Weight, BODY, SMALL};
use wikkey_ui::{pt, rect, Icon, Rect};

/// State shared by all pickers: only one can be open at a time.
#[derive(Default)]
pub struct Pick {
    pub search: String,
    /// The field that is waiting for a key to be pressed.
    pub recording: Option<Id>,
    opened: Option<Id>,
    /// Set during a frame in which a recorder wants the raw keys.
    pub capture: bool,
}

pub struct Ed<'a> {
    pub look: &'a LookContext<'a>,
    pub layers: &'a [String],
    pub profiles: &'a [String],
}

/// A column that hands out rows from top to bottom. With a `Flow` it fills a panel in
/// columns, left to right: a row that would pass the bottom starts the next column, and
/// the last column grows downwards (the panel then scrolls).
pub struct Col {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub flow: Option<Flow>,
    /// Where the action editor puts its menu of kinds, when not in the column itself
    /// (in the title row of a panel).
    pub kind_at: Option<Rect>,
}

#[derive(Copy, Clone)]
pub struct Flow {
    pub top: f32,
    pub bottom: f32,
    pub gap: f32,
    pub column: usize,
    pub columns: usize,
    /// The lowest point any column reached.
    pub deepest: f32,
}

impl Col {
    pub fn new(x: f32, y: f32, w: f32) -> Col {
        Col { x, y, w, flow: None, kind_at: None }
    }
    /// Makes room for something `h` tall: in a flowing column, starts the next column if it
    /// would not fit in this one.
    pub fn fit(&mut self, h: f32) {
        if let Some(f) = &mut self.flow {
            if self.y + h > f.bottom && self.y > f.top + 0.5 && f.column + 1 < f.columns {
                f.deepest = f.deepest.max(self.y);
                self.x += self.w + f.gap;
                self.y = f.top;
                f.column += 1;
            }
        }
    }
    /// In a flowing column, starts the next column unless this one is still empty.
    pub fn break_column(&mut self) {
        if let Some(f) = self.flow {
            if self.y > f.top + 0.5 && f.column + 1 < f.columns {
                self.fit(f.bottom - f.top + 1.0);
            }
        }
    }
    pub fn row(&mut self, h: f32) -> Rect {
        self.fit(h);
        let r = rect(self.x, self.y, self.w, h);
        self.y += h + 8.0;
        r
    }
    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }
    /// A small grey title over a group of controls, with a little air above it.
    pub fn heading(&mut self, ui: &mut Ui, text: &str) {
        // Kept with at least one row under it.
        self.fit(28.0 + 30.0);
        let compact = self.flow.is_some_and(|f| self.y <= f.top + 0.5);
        self.y += if compact { 0.0 } else { 6.0 };
        let c = ui.theme.text2;
        let r = rect(self.x, self.y, self.w, 18.0);
        ui.label(r, text, SMALL, Weight::Regular, c, Align::Left);
        self.y += 22.0;
    }
    pub fn note(&mut self, ui: &mut Ui, text: &str) {
        let c = ui.theme.text3;
        self.fit(text_height(ui, text, SMALL, self.w));
        let h = ui.paragraph(rect(self.x, self.y, self.w, 100.0), text, SMALL, c);
        self.y += h + 8.0;
    }
    fn indented(&self, by: f32) -> Col {
        Col { x: self.x + by, y: self.y, w: self.w - by, flow: self.flow, kind_at: None }
    }
    /// Takes back an indented column after its rows were handed out, with the rule that
    /// marks the indent drawn down its side (in the column it ended in).
    fn rejoin(&mut self, ui: &mut Ui, inner: Col, by: f32, top: f32) {
        let moved = inner.flow.map(|f| f.column) != self.flow.map(|f| f.column);
        let top = if moved { inner.flow.map(|f| f.top).unwrap_or(top) } else { top };
        let c = ui.theme.line;
        ui.vrule(inner.x - by + 2.0, top, inner.y - top - 8.0, c);
        self.x = inner.x - by;
        self.y = inner.y + 2.0;
        self.flow = inner.flow;
    }
}

/// The height `Ui::paragraph` will take for the text.
fn text_height(ui: &Ui, text: &str, size: f32, w: f32) -> f32 {
    let line_h = (size * 1.45).round();
    let mut lines = 0;
    for para in text.split('\n') {
        lines += 1;
        let mut line = String::new();
        for word in para.split(' ') {
            let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && ui.text_width(&trial, size, Weight::Regular) > w {
                lines += 1;
                line = word.to_string();
            } else {
                line = trial;
            }
        }
    }
    lines as f32 * line_h
}

pub use crate::board::{small_cap, small_cap_width};

fn is_modifier_cap(key: Key) -> bool {
    !matches!(key.info().map(|i| i.group), Some(Group::Letter | Group::Digit | Group::Symbol | Group::Intl))
}

/// A button that shows a key and opens a list to choose another, or records one from the
/// keyboard. With `mods`, recording also takes the modifiers held with the key.
pub fn key_field(ui: &mut Ui, pick: &mut Pick, ed: &Ed, id: Id, r: Rect, key: &mut Key, mut mods: Option<&mut Mods>) -> bool {
    let t = ui.theme.clone();
    let flavor = ed.look.flavor;
    let res = ui.interact(id, r);
    let open = ui.popup_is_open(id);
    ui.fill(r, 6.0, if res.hovered || open { t.hover } else { t.surface });
    ui.border(r, 6.0, ui.px(), t.line);
    let legend = ed.look.key(*key);
    let cap_h = r.h - 8.0;
    let cap_w = small_cap_width(ui, &legend, cap_h).min(r.w * 0.45);
    small_cap(ui, rect(r.x + 5.0, r.y + 4.0, cap_w, cap_h), &legend, is_modifier_cap(*key));
    ui.label(rect(r.x + cap_w + 13.0, r.y, r.w - cap_w - 36.0, r.h), &key.title(flavor), BODY, Weight::Regular, t.text, Align::Left);
    ui.icon(Icon::ChevronDown, pt(r.right() - 14.0, r.y + r.h / 2.0), 10.0, t.text2);
    if res.clicked {
        ui.open_popup(id, rect(r.x, r.bottom() + 4.0, r.w.max(264.0), 372.0));
        pick.search.clear();
        pick.opened = None;
        pick.recording = None;
    }
    let mut changed = false;
    if !ui.popup_is_open(id) {
        if pick.recording == Some(id) {
            pick.recording = None;
        }
        return false;
    }
    let Some(p) = ui.begin_popup(id) else { return false };
    let search_id = id.with(1);
    if pick.opened != Some(id) {
        pick.opened = Some(id);
        ui.set_focus(search_id);
    }
    let recording = pick.recording == Some(id);
    let top = rect(p.x + 8.0, p.y + 8.0, p.w - 16.0, 28.0);
    if recording {
        ui.capture_keys = true;
        pick.capture = true;
        ui.fill(top, 6.0, t.panel);
        ui.dot(pt(top.x + 14.0, top.y + 14.0), 4.0, t.red);
        ui.label(rect(top.x + 26.0, top.y, top.w - 100.0, top.h), "Press the key now", BODY, Weight::Regular, t.text, Align::Left);
        if ui.button(id.with(3), rect(top.right() - 66.0, top.y + 2.0, 64.0, 24.0), "Cancel", false) {
            pick.recording = None;
        }
        let presses = ui.input.keys.clone();
        for press in presses {
            let Some(k) = press.key else { continue };
            if !press.down {
                continue;
            }
            if mods.is_some() && k.is_modifier() {
                continue;
            }
            *key = k;
            if let Some(m) = mods.as_deref_mut() {
                let mut either = 0;
                for (kind, sides) in [(Mods::CTRL, 0x11), (Mods::SHIFT, 0x22), (Mods::ALT, 0x44), (Mods::CMD, 0x88)] {
                    if press.mods & sides != 0 {
                        either |= kind;
                    }
                }
                m.0 = either;
            }
            changed = true;
            pick.recording = None;
            ui.close_popup();
            break;
        }
    } else {
        let field = rect(top.x, top.y, top.w - 112.0, top.h);
        ui.text_field(search_id, field, &mut pick.search, "Search keys");
        if ui.button(id.with(2), rect(top.right() - 106.0, top.y, 106.0, top.h), "Press a key", false) {
            pick.recording = Some(id);
            ui.set_focus(Id::NONE);
        }
    }
    let list = rect(p.x, p.y + 44.0, p.w, p.h - 48.0);
    let needle = pick.search.trim().to_lowercase();
    let mut rows: Vec<(Option<Group>, Option<Key>)> = Vec::new();
    for group in Group::ALL {
        let keys: Vec<Key> = wikkey_core::key::KEYS
            .iter()
            .filter(|i| i.group == group)
            .filter(|i| needle.is_empty() || i.name.replace('_', " ").contains(&needle) || i.key.title(flavor).to_lowercase().contains(&needle))
            .map(|i| i.key)
            .collect();
        if keys.is_empty() {
            continue;
        }
        rows.push((Some(group), None));
        rows.extend(keys.into_iter().map(|k| (None, Some(k))));
    }
    let row_h = 26.0;
    let off = ui.scroll_begin(id.with(4), list, rows.len() as f32 * row_h + 6.0);
    for (i, (group, k)) in rows.iter().enumerate() {
        let y = list.y + i as f32 * row_h - off;
        if y + row_h < list.y || y > list.bottom() {
            continue;
        }
        let item = rect(list.x + 4.0, y, list.w - 16.0, row_h);
        if let Some(g) = group {
            ui.label(rect(item.x + 8.0, y + 4.0, item.w, row_h - 4.0), g.title(), SMALL, Weight::Regular, t.text3, Align::Left);
        } else if let Some(k) = k {
            let ir = ui.interact(id.with(1000 + k.0 as u64), item);
            if ir.hovered || *k == *key {
                ui.fill(item, 5.0, if ir.hovered { t.hover } else { t.select });
            }
            let legend = ed.look.key(*k);
            let w = small_cap_width(ui, &legend, 20.0).min(64.0);
            small_cap(ui, rect(item.x + 6.0, y + 3.0, w, 20.0), &legend, is_modifier_cap(*k));
            ui.label(rect(item.x + 78.0, y, item.w - 84.0, row_h), &k.title(flavor), BODY, Weight::Regular, t.text, Align::Left);
            if ir.clicked {
                *key = *k;
                changed = true;
                ui.close_popup();
            }
        }
    }
    ui.scroll_end();
    ui.end_popup();
    changed
}

const KINDS: [(u16, u16); 4] = [(Mods::CTRL, 0x11), (Mods::ALT, 0x44), (Mods::SHIFT, 0x22), (Mods::CMD, 0x88)];

/// Four modifier switches and a key.
pub fn chord_editor(ui: &mut Ui, pick: &mut Pick, ed: &Ed, id: Id, r: Rect, chord: &mut Chord) -> bool {
    let t = ui.theme.clone();
    let mac = ed.look.flavor == Flavor::Mac;
    let names: [&str; 4] = if mac { ["\u{2303}", "\u{2325}", "\u{21E7}", "\u{2318}"] } else { ["Ctrl", "Alt", "Shift", "Win"] };
    let tips = if mac { ["Control", "Option", "Shift", "Command"] } else { ["Control", "Alt", "Shift", "Windows"] };
    let chip_w = if mac { 28.0 } else { 38.0 };
    let mut changed = false;
    for (i, (either, sides)) in KINDS.iter().enumerate() {
        let c = rect(r.x + i as f32 * (chip_w + 3.0), r.y, chip_w, r.h);
        let on = chord.mods.0 & (either | sides) != 0;
        let res = ui.interact(id.with(20 + i as u64), c);
        ui.fill(c, 6.0, if on { t.ink } else if res.hovered { t.hover } else { t.surface });
        if !on {
            ui.border(c, 6.0, ui.px(), t.line);
        }
        let color = if on { t.ink_text } else { t.text2 };
        if mac {
            ui.legend(c, names[i], 9.5, color, Align::Center);
        } else {
            ui.label(c, names[i], SMALL, Weight::Regular, color, Align::Center);
        }
        ui.tooltip(id.with(30 + i as u64), c, tips[i]);
        if res.clicked {
            if on {
                chord.mods.0 &= !(either | sides);
            } else {
                chord.mods.0 |= either;
            }
            changed = true;
        }
    }
    let used = 4.0 * (chip_w + 3.0) + 3.0;
    let mut key = chord.key;
    let mut mods = chord.mods;
    if key_field(ui, pick, ed, id.with(40), rect(r.x + used, r.y, r.w - used, r.h), &mut key, Some(&mut mods)) {
        chord.key = key;
        chord.mods = mods;
        changed = true;
    }
    changed
}

const ALL_KINDS: [(&str, &str); 19] = [
    ("Unchanged", "The key does what the layer below says."),
    ("Does nothing", "The key is switched off. Pressing it has no effect at all."),
    ("Another key", "The key acts as a different key."),
    ("Key with modifiers", "One press sends a whole shortcut."),
    ("Tap and hold", "One thing when tapped, another when held down."),
    ("By number of taps", "A different result for one, two or more quick taps."),
    ("Layer", "Switches to another set of keys."),
    ("Sticky modifier", "The modifier waits for the next key, so shortcuts can be typed one key at a time."),
    ("Type text", "Types text in any script, whatever layout the system is set to."),
    ("Macro", "Plays a list of key presses, text and pauses."),
    ("Hold until pressed again", "Press once to hold the key down, again to let go."),
    ("Rapid fire", "Presses the key again and again while held."),
    ("Capitals for one word", "Types capitals until the word ends."),
    ("Lock the keyboard", "Every key is ignored until this one is pressed again. For cleaning."),
    ("Switch profile", "Changes to another profile."),
    ("Next profile", "Changes to the next profile in the list."),
    ("Pause Wikkey", "All keys go back to normal. Both Shift keys and Escape together resume."),
    ("On-screen keyboard", "Shows or hides the on-screen keyboard."),
    ("With and without Shift", "One thing as it is, another with Shift held. An accent key of a language is one."),
];

fn kind_of(a: &Action) -> usize {
    match a {
        Action::Transparent => 0,
        Action::None => 1,
        Action::Key(_) => 2,
        Action::Chord(_) => 3,
        Action::TapHold { .. } => 4,
        Action::TapDance(_) => 5,
        Action::LayerHold(_) | Action::LayerToggle(_) | Action::LayerOneShot(_) | Action::LayerSwitch(_) => 6,
        Action::Sticky(_) => 7,
        Action::Text { .. } => 8,
        Action::Macro(_) => 9,
        Action::Toggle(_) => 10,
        Action::Turbo { .. } => 11,
        Action::CapsWord => 12,
        Action::LockKeyboard => 13,
        Action::Profile(_) => 14,
        Action::NextProfile => 15,
        Action::Pause => 16,
        Action::OnScreen => 17,
        Action::ByShift { .. } => 18,
    }
}

/// The key an action is mostly about, to carry over when its kind is changed.
fn main_key(a: &Action) -> Option<Key> {
    match a {
        Action::Key(k) | Action::Toggle(k) => Some(*k),
        Action::Turbo { key, .. } => Some(*key),
        Action::Chord(c) => Some(c.key),
        Action::TapHold { tap, .. } => main_key(tap),
        Action::TapDance(list) => list.first().and_then(main_key),
        _ => None,
    }
}

fn make(kind: usize, from: &Action, home: Key, ed: &Ed) -> Action {
    let key = main_key(from).unwrap_or(if home.is_modifier() || home.is_mouse() { Key::ESCAPE } else { home });
    let layer = ed.layers.get(1).cloned().unwrap_or_default();
    match kind {
        0 => Action::Transparent,
        1 => Action::None,
        2 => Action::Key(key),
        3 => Action::Chord(Chord { mods: Mods(Mods::CMD), key }),
        4 => Action::TapHold { tap: Box::new(Action::Key(key)), hold: Box::new(Action::Key(Key::LEFT_CONTROL)), ms: None },
        5 => Action::TapDance(vec![Action::Key(key), Action::Key(Key::ESCAPE)]),
        6 => Action::LayerHold(layer),
        7 => Action::Sticky(Key::LEFT_SHIFT),
        8 => Action::Text { plain: String::new(), shift: None },
        9 => Action::Macro(vec![Step::Tap(Chord { mods: Mods(0), key })]),
        10 => Action::Toggle(key),
        11 => Action::Turbo { key, ms: 60 },
        12 => Action::CapsWord,
        13 => Action::LockKeyboard,
        14 => Action::Profile(ed.profiles.first().cloned().unwrap_or_default()),
        15 => Action::NextProfile,
        16 => Action::Pause,
        17 => Action::OnScreen,
        _ => Action::ByShift { plain: Box::new(if matches!(from, Action::Transparent) { Action::Key(key) } else { from.clone() }), shift: Box::new(Action::Key(key)) },
    }
}

/// Edits an action in the column. `home` is the key being edited (for defaults); nested
/// editors (the halves of a tap-and-hold key) offer the simple kinds only.
pub fn action_editor(ui: &mut Ui, pick: &mut Pick, ed: &Ed, id: Id, col: &mut Col, action: &mut Action, home: Key, nested: bool) -> bool {
    let t = ui.theme.clone();
    let mut changed = false;
    let offered: Vec<usize> = (0..ALL_KINDS.len()).filter(|k| !nested || !matches!(k, 0 | 4 | 5 | 18)).collect();
    let labels: Vec<String> = offered.iter().map(|k| ALL_KINDS[*k].0.to_string()).collect();
    let kind = kind_of(action);
    let mut choice = offered.iter().position(|k| *k == kind).unwrap_or(0);
    let in_title = !nested && col.kind_at.is_some();
    let menu = if nested { None } else { col.kind_at.take() }.unwrap_or_else(|| col.row(28.0));
    if ui.dropdown(id.with(1), menu, &labels, &mut choice) {
        *action = make(offered[choice], action, home, ed);
        changed = true;
    }
    let kind = kind_of(action);
    if in_title {
        ui.tooltip(id.with(90), menu, ALL_KINDS[kind].1);
    } else if !nested {
        col.note(ui, ALL_KINDS[kind].1);
    }
    match action {
        Action::Key(k) | Action::Toggle(k) => {
            changed |= key_field(ui, pick, ed, id.with(2), col.row(30.0), k, None);
        }
        Action::Chord(c) => {
            changed |= chord_editor(ui, pick, ed, id.with(3), col.row(30.0), c);
        }
        Action::TapHold { tap, hold, ms } => {
            for (i, (title, half)) in [("When tapped", tap), ("When held", hold)].into_iter().enumerate() {
                // In a panel of columns each half has a column of its own.
                col.break_column();
                col.heading(ui, title);
                let mut inner = col.indented(10.0);
                let top = inner.y;
                changed |= action_editor(ui, pick, ed, id.with(100 + i as u64), &mut inner, half, home, true);
                col.rejoin(ui, inner, 10.0, top);
            }
            let r = col.row(28.0);
            let mut own = ms.is_some();
            if ui.checkbox(id.with(4), rect(r.x, r.y, 150.0, r.h), "Its own hold time", &mut own) {
                *ms = if own { Some(200) } else { None };
                changed = true;
            }
            if let Some(v) = ms {
                changed |= ui.number_field(id.with(5), rect(r.x + 156.0, r.y, r.w - 156.0, r.h), v, 50, 2000, 10, "ms");
            }
        }
        Action::ByShift { plain, shift } => {
            for (i, (title, half)) in [("As it is", plain), ("With Shift", shift)].into_iter().enumerate() {
                col.break_column();
                col.heading(ui, title);
                let mut inner = col.indented(10.0);
                let top = inner.y;
                changed |= action_editor(ui, pick, ed, id.with(120 + i as u64), &mut inner, half, home, true);
                col.rejoin(ui, inner, 10.0, top);
            }
        }
        Action::TapDance(list) => {
            let mut remove = None;
            let count = list.len();
            for (i, item) in list.iter_mut().enumerate() {
                col.break_column();
                col.fit(22.0 + 74.0);
                let head = rect(col.x, col.y, col.w, 18.0);
                let title = if i == 0 { "One tap".to_string() } else { format!("{} taps", i + 1) };
                ui.label(head, &title, SMALL, Weight::Regular, t.text2, Align::Left);
                if count > 1 {
                    let x = rect(head.right() - 20.0, head.y - 2.0, 20.0, 20.0);
                    if ui.tool_button(id.with(600 + i as u64), x, Icon::Close, "", false) {
                        remove = Some(i);
                    }
                }
                col.y += 22.0;
                let mut inner = col.indented(10.0);
                let top = inner.y;
                changed |= action_editor(ui, pick, ed, id.with(200 + i as u64 * 7), &mut inner, item, home, true);
                col.rejoin(ui, inner, 10.0, top);
            }
            if let Some(i) = remove {
                list.remove(i);
                changed = true;
            }
            let r = col.row(26.0);
            if list.len() < 5 && ui.button(id.with(6), rect(r.x, r.y, 110.0, 26.0), "Add a tap", false) {
                list.push(Action::Key(Key::ESCAPE));
                changed = true;
            }
        }
        Action::LayerHold(_) | Action::LayerToggle(_) | Action::LayerOneShot(_) | Action::LayerSwitch(_) => {
            let (mut mode, name) = match action {
                Action::LayerHold(n) => (0, n.clone()),
                Action::LayerToggle(n) => (1, n.clone()),
                Action::LayerOneShot(n) => (2, n.clone()),
                Action::LayerSwitch(n) => (3, n.clone()),
                _ => (0, String::new()),
            };
            let was = mode;
            ui.segmented(id.with(7), col.row(28.0), &["Held", "On or off", "One key", "Switch"], &mut mode);
            let first = if mode == 3 { 0 } else { 1 };
            let names: Vec<String> = ed.layers.iter().skip(first).cloned().collect();
            let mut name = name;
            if names.is_empty() {
                col.note(ui, "This profile has only its base layer. Add one under Layers.");
            } else {
                let mut index = names.iter().position(|n| n.eq_ignore_ascii_case(&name)).unwrap_or(usize::MAX);
                if index == usize::MAX {
                    index = 0;
                    name = names[0].clone();
                    changed = true;
                }
                if ui.dropdown(id.with(8), col.row(28.0), &names, &mut index) {
                    name = names[index].clone();
                    changed = true;
                }
            }
            if mode != was || changed {
                *action = match mode {
                    0 => Action::LayerHold(name),
                    1 => Action::LayerToggle(name),
                    2 => Action::LayerOneShot(name),
                    _ => Action::LayerSwitch(name),
                };
                changed = true;
            }
            let hint = ["On while the key is held.", "Stays on until the key is pressed again.", "On for the next key only.", "Leaves every other layer and stays on this one."];
            col.note(ui, hint[mode]);
        }
        Action::Sticky(k) => {
            let keys: Vec<Key> = (0xE0..=0xE7).map(Key).collect();
            let names: Vec<String> = keys.iter().map(|k| k.title(ed.look.flavor)).collect();
            let mut index = keys.iter().position(|x| x == k).unwrap_or(1);
            if ui.dropdown(id.with(9), col.row(28.0), &names, &mut index) {
                *k = keys[index];
                changed = true;
            }
        }
        Action::Text { plain, shift } => {
            changed |= ui.text_field(id.with(10), col.row(30.0), plain, "Text to type").changed;
            let mut with_shift = shift.clone().unwrap_or_default();
            if ui.text_field(id.with(11), col.row(30.0), &mut with_shift, "With Shift held (optional)").changed {
                *shift = if with_shift.is_empty() { None } else { Some(with_shift) };
                changed = true;
            }
        }
        Action::Macro(steps) => {
            changed |= macro_editor(ui, pick, ed, id.with(12), col, steps);
        }
        Action::Turbo { key, ms } => {
            changed |= key_field(ui, pick, ed, id.with(13), col.row(30.0), key, None);
            let r = col.row(28.0);
            ui.label(rect(r.x, r.y, 90.0, r.h), "Every", BODY, Weight::Regular, t.text, Align::Left);
            changed |= ui.number_field(id.with(14), rect(r.x + 90.0, r.y, r.w - 90.0, r.h), ms, 10, 2000, 10, "ms");
        }
        Action::Profile(name) => {
            if ed.profiles.is_empty() {
                col.note(ui, "There is no other profile yet.");
            } else {
                let mut index = ed.profiles.iter().position(|n| n == name).unwrap_or(0);
                let before = index;
                if ui.dropdown(id.with(15), col.row(28.0), ed.profiles, &mut index) || ed.profiles[before] != *name {
                    *name = ed.profiles[index].clone();
                    changed = true;
                }
            }
        }
        _ => {}
    }
    changed
}

fn macro_editor(ui: &mut Ui, pick: &mut Pick, ed: &Ed, id: Id, col: &mut Col, steps: &mut Vec<Step>) -> bool {
    let t = ui.theme.clone();
    let mut changed = false;
    let kinds: Vec<String> = ["Press", "Hold down", "Let go", "Type", "Wait"].iter().map(|s| s.to_string()).collect();
    let mut remove = None;
    let mut raise = None;
    for (i, step) in steps.iter_mut().enumerate() {
        let sid = id.with(50 + i as u64 * 11);
        // A step's two rows stay together.
        col.fit(28.0 + 8.0 + 30.0);
        let r = col.row(28.0);
        ui.label(rect(r.x, r.y, 18.0, r.h), &format!("{}", i + 1), SMALL, Weight::Regular, t.text3, Align::Left);
        let mut kind = match step {
            Step::Tap(_) => 0,
            Step::Down(_) => 1,
            Step::Up(_) => 2,
            Step::Text(_) => 3,
            Step::Wait(_) => 4,
        };
        if ui.dropdown(sid.with(1), rect(r.x + 18.0, r.y, 116.0, r.h), &kinds, &mut kind) {
            let key = match step {
                Step::Tap(c) => c.key,
                Step::Down(k) | Step::Up(k) => *k,
                _ => Key::A,
            };
            *step = match kind {
                0 => Step::Tap(Chord { mods: Mods(0), key }),
                1 => Step::Down(if key.is_modifier() { key } else { Key::LEFT_SHIFT }),
                2 => Step::Up(if key.is_modifier() { key } else { Key::LEFT_SHIFT }),
                3 => Step::Text(String::new()),
                _ => Step::Wait(100),
            };
            changed = true;
        }
        if i > 0 && ui.tool_button(sid.with(2), rect(r.right() - 48.0, r.y + 2.0, 22.0, 24.0), Icon::ChevronUp, "", false) {
            raise = Some(i);
        }
        if ui.tool_button(sid.with(3), rect(r.right() - 22.0, r.y + 2.0, 22.0, 24.0), Icon::Close, "", false) {
            remove = Some(i);
        }
        let r = col.row(30.0);
        let body = rect(r.x + 18.0, r.y, r.w - 18.0, r.h);
        match step {
            Step::Tap(c) => changed |= chord_editor(ui, pick, ed, sid.with(4), body, c),
            Step::Down(k) | Step::Up(k) => changed |= key_field(ui, pick, ed, sid.with(5), body, k, None),
            Step::Text(s) => changed |= ui.text_field(sid.with(6), body, s, "Text to type").changed,
            Step::Wait(ms) => changed |= ui.number_field(sid.with(7), body, ms, 1, 10000, 10, "ms"),
        }
    }
    if let Some(i) = remove {
        steps.remove(i);
        changed = true;
    }
    if let Some(i) = raise {
        steps.swap(i, i - 1);
        changed = true;
    }
    let r = col.row(26.0);
    if steps.len() < 64 && ui.button(id.with(8), rect(r.x, r.y, 110.0, 26.0), "Add a step", false) {
        steps.push(Step::Tap(Chord { mods: Mods(0), key: Key::A }));
        changed = true;
    }
    changed
}

/// A list of key names typed with commas between them, such as "escape, tab".
pub fn parse_keys(text: &str) -> Option<Vec<Key>> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(Key::from_name).collect()
}

pub fn keys_text(keys: &[Key]) -> String {
    keys.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ")
}
