//! The main window: toolbar, sidebar, the keyboard, the lists and the inspector.

use crate::app::{rename_layer, Wikkey, MAIN, VIEWS, V_COMBOS, V_KEYS, V_OPTIONS, V_SHORTCUTS};
use crate::board::{case_rect, case_size, draw_form, draw_miniature, effective, lone_cap, place, Frame, Look, LookContext, Placement, CASE_PAD};
use wikkey_core::layout::{Cap, Form};
use crate::editor::{action_editor, chord_editor, key_field, keys_text, parse_keys, small_cap, small_cap_width, Col, Ed};
use std::sync::OnceLock;
use wikkey_core::presets::PRESETS;
use wikkey_core::profile::{HoldMode, Repeat, Scope};
use wikkey_core::{Action, Chord, Combo, Flavor, Key, Layer, Mods, Profile, Shortcut};
use wikkey_hook::Hook;
use wikkey_ui::shell::Host;
use wikkey_ui::ui::{Align, Id, Ui, Weight, BODY, SMALL, TITLE};
use wikkey_ui::{pt, rect, Icon, Rect};

const SIDEBAR_W: f32 = 252.0;
const INSPECTOR_W: f32 = 292.0;
const NOTES_H: f32 = 150.0;
const EDGE: f32 = 16.0;

struct PresetInfo {
    name: String,
    description: String,
    home: &'static str,
    /// The keyboard it is drawn on and what its base layer changes, for its miniature.
    form: Form,
    changes: Vec<(Key, Action)>,
}

fn presets() -> &'static [PresetInfo] {
    static INFO: OnceLock<Vec<PresetInfo>> = OnceLock::new();
    INFO.get_or_init(|| {
        PRESETS
            .iter()
            .map(|p| {
                let profile = p.profile();
                let form = crate::board::form_for(&profile, None);
                let changes = profile.layers[0].keys.iter().map(|(k, a)| (*k, a.clone())).collect();
                PresetInfo { name: profile.name, description: profile.description, home: p.home, form, changes }
            })
            .collect()
    })
}

fn summary(p: &Profile) -> String {
    let keys: usize = p.layers.iter().map(|l| l.keys.len()).sum();
    let mut parts = Vec::new();
    let mut count = |n: usize, one: &str, many: &str| {
        if n > 0 {
            parts.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    };
    count(keys, "key", "keys");
    count(p.shortcuts.len(), "shortcut", "shortcuts");
    count(p.combos.len(), "combination", "combinations");
    if parts.is_empty() {
        "Nothing changed yet".into()
    } else {
        parts.join(", ")
    }
}

/// The caps of a shortcut, drawn in a row. Returns the x after the last cap.
fn chord_caps(ui: &mut Ui, ctx: &LookContext, mut x: f32, y: f32, h: f32, chord: Chord) -> f32 {
    let mac = ctx.flavor == Flavor::Mac;
    let names: [(u16, &str, &str); 4] = [(0x111, "\u{2303}", "Ctrl"), (0x444, "\u{2325}", "Alt"), (0x222, "\u{21E7}", "Shift"), (0x888, "\u{2318}", "Win")];
    for (mask, symbol, word) in names {
        if chord.mods.0 & mask != 0 {
            let legend = if mac { symbol } else { word };
            let w = small_cap_width(ui, legend, h);
            small_cap(ui, rect(x, y, w, h), legend, true);
            x += w + 3.0;
        }
    }
    let legend = ctx.key(chord.key);
    let w = small_cap_width(ui, &legend, h);
    small_cap(ui, rect(x, y, w, h), &legend, chord.key.is_modifier());
    x + w
}

/// An action in a list row: caps for keys and shortcuts, words for everything else.
fn action_summary(ui: &mut Ui, ctx: &LookContext, r: Rect, action: &Action) {
    let t = ui.theme.clone();
    let cap_h = 22.0;
    let y = r.y + (r.h - cap_h) / 2.0;
    match action {
        Action::Key(k) => {
            chord_caps(ui, ctx, r.x, y, cap_h, Chord { mods: Mods(0), key: *k });
        }
        Action::Chord(c) => {
            chord_caps(ui, ctx, r.x, y, cap_h, *c);
        }
        other => {
            if let Some(mark) = crate::board::mark_for(other, &t) {
                ui.dot(pt(r.x + 4.0, r.y + r.h / 2.0), 3.0, mark);
            }
            ui.label(rect(r.x + 14.0, r.y, r.w - 14.0, r.h), &other.describe(ctx.flavor), BODY, Weight::Regular, t.text, Align::Left);
        }
    }
}

/// What a changed key does, said short enough for one line of the summary: caps for a
/// key or a shortcut, a few words for the rest.
enum Brief {
    Caps(Chord),
    Words(String),
}

fn brief(ctx: &LookContext, key: Key, action: &Action) -> Brief {
    let words = |a: &Action| -> String {
        match a {
            Action::Key(k) => k.title(ctx.flavor),
            Action::Chord(c) => c.display(ctx.flavor),
            other => other.describe(ctx.flavor),
        }
    };
    match action {
        Action::Key(k) => Brief::Caps(Chord { mods: Mods(0), key: *k }),
        Action::Chord(c) => Brief::Caps(*c),
        Action::TapHold { tap, hold, .. } => {
            if **tap == Action::Key(key) {
                Brief::Words(format!("{} when held", words(hold)))
            } else {
                Brief::Words(format!("{} tapped, {} held", words(tap), words(hold)))
            }
        }
        other => Brief::Words(other.describe(ctx.flavor)),
    }
}

impl Brief {
    fn width(&self, ui: &Ui, ctx: &LookContext) -> f32 {
        match self {
            Brief::Words(w) => ui.text_width(w, BODY, Weight::Regular),
            Brief::Caps(c) => chord_width(ui, ctx, 22.0, *c),
        }
    }
    fn draw(&self, ui: &mut Ui, ctx: &LookContext, r: Rect) {
        match self {
            Brief::Words(w) => {
                let c = ui.theme.text;
                ui.label(r, w, BODY, Weight::Regular, c, Align::Left);
            }
            Brief::Caps(c) => {
                chord_caps(ui, ctx, r.x, r.y + (r.h - 22.0) / 2.0 - 1.0, 22.0, *c);
            }
        }
    }
}

/// How many lines `paragraph` will need for the text.
fn wrapped_lines(ui: &Ui, text: &str, size: f32, w: f32) -> usize {
    let mut lines = 1;
    let mut line = String::new();
    for word in text.split(' ') {
        let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && ui.text_width(&trial, size, Weight::Regular) > w {
            lines += 1;
            line = word.to_string();
        } else {
            line = trial;
        }
    }
    lines
}

/// The width of a shortcut drawn as caps.
fn chord_width(ui: &Ui, ctx: &LookContext, h: f32, chord: Chord) -> f32 {
    let mac = ctx.flavor == Flavor::Mac;
    let mut w = 0.0;
    for (mask, symbol, word) in [(0x111u16, "\u{2303}", "Ctrl"), (0x444, "\u{2325}", "Alt"), (0x222, "\u{21E7}", "Shift"), (0x888, "\u{2318}", "Win")] {
        if chord.mods.0 & mask != 0 {
            w += small_cap_width(ui, if mac { symbol } else { word }, h) + 3.0;
        }
    }
    w + small_cap_width(ui, &ctx.key(chord.key), h)
}

/// One row of the options list: title and detail on the left; returns the place for the
/// control on the right.
fn option_row(ui: &mut Ui, x: f32, y: &mut f32, w: f32, title: &str, detail: &str) -> Rect {
    let t = ui.theme.clone();
    let control_w = 250.0;
    ui.label(rect(x, *y + 4.0, w - control_w - 16.0, 18.0), title, BODY, Weight::Regular, t.text, Align::Left);
    let mut h = 24.0;
    if !detail.is_empty() {
        h += ui.paragraph(rect(x, *y + 23.0, w - control_w - 24.0, 60.0), detail, SMALL, t.text3);
    }
    let r = rect(x + w - control_w, *y + 2.0, control_w, 28.0);
    *y += h.max(30.0) + 14.0;
    r
}

/// One small drawing per keycap set: a letter cap and a modifier cap in their case.
/// Returns the set chosen with a click.
fn keycap_swatches(ui: &mut Ui, id: Id, r: Rect, current: usize) -> Option<usize> {
    let t = ui.theme.clone();
    let n = crate::board::SETS.len();
    let gap = 8.0;
    let w = ((r.w - gap * (n - 1) as f32) / n as f32).min(46.0);
    let h = 30.0;
    let mut chosen = None;
    let before = crate::board::set_index(crate::board::set().id);
    for i in 0..n {
        let sw = rect(r.right() - (n - i) as f32 * (w + gap) + gap, r.y + (r.h - h) / 2.0, w, h);
        let res = ui.interact(id.with(i as u64), sw.inset(-3.0));
        crate::board::use_set(crate::board::SETS[i].id);
        let set = crate::board::set();
        if i == current {
            ui.border(sw.inset(-3.5), 8.0, 1.5, t.text);
        } else if res.hovered {
            ui.border(sw.inset(-3.5), 8.0, 1.0, t.text3);
        }
        ui.fill(sw, 5.0, set.case.mix(wikkey_ui::rgb(0x000000), 0.35));
        ui.fill(rect(sw.x, sw.y, sw.w, sw.h - 1.5), 5.0, set.case);
        let cap = (sw.h - 8.0).min((sw.w - 11.0) / 2.0);
        let y = sw.y + 4.0;
        crate::board::draw_cap(ui, rect(sw.x + 4.0, y, cap, cap), None, cap, &Look::default());
        crate::board::draw_cap(ui, rect(sw.right() - 4.0 - cap, y, cap, cap), None, cap, &Look { modifier: true, ..Look::default() });
        ui.tooltip(id.with(100 + i as u64), sw, set.name);
        if res.clicked {
            chosen = Some(i);
        }
    }
    crate::board::use_set(crate::board::SETS[before].id);
    chosen
}

fn group_title(ui: &mut Ui, x: f32, y: &mut f32, w: f32, title: &str) {
    let t = ui.theme.clone();
    *y += 8.0;
    ui.label(rect(x, *y, w, 22.0), title, TITLE, Weight::Medium, t.text, Align::Left);
    *y += 28.0;
    ui.hrule(x, *y - 2.0, w, t.line);
    *y += 12.0;
}

impl Wikkey {
    pub(crate) fn main_window(&mut self, ui: &mut Ui, host: &mut Host) {
        crate::board::use_set(&self.store.prefs.caps);
        let t = ui.theme.clone();
        let mut area = ui.full();
        let bar = area.cut_top(46.0);
        self.toolbar(ui, host, bar);
        ui.hrule(0.0, bar.bottom(), area.w, t.line);
        area.y += 1.0;
        area.h -= 1.0;
        if self.live && !self.perm {
            let b = area.cut_top(66.0);
            self.banner(ui, host, b);
        }
        let prefs = self.store.prefs.clone();
        let sw = ui.animate(Id::new("sidebar-width"), if prefs.sidebar { SIDEBAR_W } else { 0.0 }, 1900.0);
        if sw > 0.5 {
            let s = area.cut_left(sw);
            ui.push_clip(s);
            ui.fill(s, 0.0, t.panel);
            self.sidebar(ui, host, rect(s.right() - SIDEBAR_W, s.y, SIDEBAR_W, s.h));
            ui.pop_clip();
            ui.vrule(s.right() - ui.px(), s.y, s.h, t.line);
        }
        let bh = ui.animate(Id::new("notes-height"), if prefs.bottom { NOTES_H } else { 0.0 }, 1300.0);
        if bh > 0.5 {
            let b = area.cut_bottom(bh);
            ui.push_clip(b);
            ui.fill(b, 0.0, t.panel);
            self.notes(ui, rect(b.x, b.y, b.w, NOTES_H));
            ui.pop_clip();
            ui.hrule(b.x, b.y, b.w, t.line);
        }
        let wants = prefs.inspector && matches!(prefs.view, V_KEYS | V_SHORTCUTS | V_COMBOS);
        let iw = ui.animate(Id::new("inspector-width"), if wants { INSPECTOR_W } else { 0.0 }, 2200.0);
        if iw > 0.5 {
            let i = area.cut_right(iw);
            ui.push_clip(i);
            ui.fill(i, 0.0, t.panel);
            self.inspector(ui, rect(i.x, i.y, INSPECTOR_W, i.h));
            ui.pop_clip();
            ui.vrule(i.x, i.y, i.h, t.line);
        }
        match prefs.view {
            V_KEYS => self.keys_view(ui, area),
            V_SHORTCUTS => self.shortcuts_view(ui, area),
            V_COMBOS => self.combos_view(ui, area),
            V_OPTIONS => self.options_view(ui, host, area),
            _ => self.try_view(ui, area),
        }
        if let Some((text, _)) = self.notice.clone() {
            let w = (ui.text_width(&text, BODY, Weight::Regular) + 32.0).min(area.w - 32.0);
            let r = rect(area.x + (area.w - w) / 2.0, area.bottom() - 52.0, w, 34.0);
            ui.fill(r, 8.0, t.ink);
            ui.label(r.inset_xy(16.0, 0.0), &text, BODY, Weight::Regular, t.ink_text, Align::Center);
        }
        if self.store.prefs != prefs {
            host.redraw(MAIN);
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, host: &mut Host, bar: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("toolbar");
        let b = |i: f32| rect(bar.right() - EDGE - 30.0 - i * 34.0, bar.y + 9.0, 30.0, 28.0);
        let side = rect(bar.x + 12.0, bar.y + 9.0, 30.0, 28.0);
        if ui.tool_button(id.with(1), side, Icon::Sidebar, "", false) {
            self.store.prefs.sidebar = !self.store.prefs.sidebar;
        }
        ui.tooltip(id.with(11), side, "Show or hide the profiles");
        if ui.tool_button(id.with(2), b(0.0), Icon::Inspector, "", false) {
            self.store.prefs.inspector = !self.store.prefs.inspector;
        }
        ui.tooltip(id.with(12), b(0.0), "Show or hide the inspector");
        if ui.tool_button(id.with(3), b(1.0), Icon::BottomPanel, "", false) {
            self.store.prefs.bottom = !self.store.prefs.bottom;
        }
        ui.tooltip(id.with(13), b(1.0), "Show or hide the notes");
        if ui.tool_button(id.with(4), b(2.0), Icon::Keyboard, "", self.store.prefs.onscreen) {
            self.toggle_onscreen(host);
        }
        ui.tooltip(id.with(14), b(2.0), "On-screen keyboard");
        let paused = self.store.prefs.paused;
        if ui.tool_button(id.with(5), b(3.0), if paused { Icon::Play } else { Icon::Pause }, "", false) {
            self.store.prefs.paused = !paused;
            self.sync(host);
        }
        ui.tooltip(id.with(15), b(3.0), if paused { "Resume: use the profile again" } else { "Pause: every key back to normal" });

        let (color, words) = if !self.perm {
            (t.red, "Needs permission")
        } else if self.snap.locked {
            (t.madder, "Keyboard locked")
        } else if paused {
            (t.ochre, "Paused")
        } else if self.snap.running || !self.live {
            (t.green, "On")
        } else {
            (t.text3, "Starting")
        };
        let ww = ui.text_width(words, BODY, Weight::Regular);
        let status = rect(b(3.0).x - ww - 30.0, bar.y, ww + 22.0, bar.h);
        ui.dot(pt(status.x + 4.0, status.y + status.h / 2.0), 4.0, color);
        ui.label(rect(status.x + 14.0, status.y, ww + 4.0, status.h), words, BODY, Weight::Regular, t.text2, Align::Left);

        let left = side.right() + 12.0;
        let room = status.x - 12.0 - left;
        let w = room.min(500.0);
        let centered = (bar.x + (bar.w - w) / 2.0).max(left).min(status.x - 12.0 - w);
        let mut view = self.store.prefs.view;
        if ui.segmented(id.with(6), rect(centered, bar.y + 9.0, w, 28.0), &VIEWS, &mut view) {
            self.store.prefs.view = view;
            self.row = None;
            self.search.clear();
        }
    }

    fn banner(&mut self, ui: &mut Ui, host: &mut Host, b: Rect) {
        let t = ui.theme.clone();
        let card = b.inset_xy(EDGE, 8.0);
        ui.fill(card, 8.0, t.surface);
        ui.border(card, 8.0, ui.px(), t.line);
        ui.dot(pt(card.x + 18.0, card.y + 17.0), 4.0, t.red);
        let text_w = card.w - 300.0;
        ui.label(rect(card.x + 32.0, card.y + 7.0, text_w, 20.0), "macOS has not yet allowed Wikkey to read the keyboard", BODY, Weight::Medium, t.text, Align::Left);
        ui.label(
            rect(card.x + 32.0, card.y + 26.0, text_w, 18.0),
            "You can edit and try profiles now. Keys change everywhere once Wikkey is allowed under Privacy & Security, Accessibility.",
            SMALL,
            Weight::Regular,
            t.text2,
            Align::Left,
        );
        let id = Id::new("banner");
        if ui.button(id.with(1), rect(card.right() - 252.0, card.y + 11.0, 112.0, 28.0), "Ask macOS", false) {
            Hook::ask_permission();
        }
        if ui.button(id.with(2), rect(card.right() - 132.0, card.y + 11.0, 120.0, 28.0), "Open Settings", true) {
            host.open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, host: &mut Host, s: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("sidebar");
        let footer = rect(s.x, s.bottom() - 50.0, s.w, 50.0);
        let list = rect(s.x, s.y, s.w, s.h - 50.0);
        let here = if cfg!(target_os = "macos") { "mac" } else { "windows" };
        let (own, other): (Vec<usize>, Vec<usize>) = (0..presets().len()).filter(|i| presets()[*i].home != "any").partition(|i| presets()[*i].home == here);
        let any: Vec<usize> = (0..presets().len()).filter(|i| presets()[*i].home == "any").collect();
        let groups: [(&str, Vec<usize>); 3] = [
            (if here == "mac" { "Ready-made, for this Mac" } else { "Ready-made, for this PC" }, own),
            ("Ready-made, for any keyboard", any),
            (if here == "mac" { "Ready-made, for a Windows PC" } else { "Ready-made, for a Mac" }, other),
        ];
        let n = self.store.entries.len();
        let content = 40.0 + n as f32 * 52.0 + groups.iter().map(|g| 40.0 + g.1.len() as f32 * 44.0).sum::<f32>() + 12.0;
        let off = ui.scroll_begin(id.with(1), list, content);
        let mut y = list.y + 12.0 - off;
        ui.label(rect(s.x + EDGE, y, s.w - 32.0, 20.0), "Profiles", SMALL, Weight::Regular, t.text2, Align::Left);
        y += 26.0;
        let mut choose = None;
        for i in 0..n {
            let row = rect(s.x + 8.0, y, s.w - 16.0, 48.0);
            let res = ui.interact(id.with(100 + i as u64), row);
            let selected = i == self.sel;
            if selected || res.hovered {
                ui.fill(row, 7.0, if selected { t.select } else { t.hover });
            }
            let p = &self.store.entries[i].profile;
            let live = selected && self.perm && !self.store.prefs.paused;
            let form = crate::board::form_for(p, self.hardware);
            let marks: Vec<(Key, wikkey_ui::Color)> = p.layers[0].keys.iter().filter_map(|(k, a)| crate::board::mark_for(a, &t).map(|m| (*k, m))).collect();
            draw_miniature(ui, rect(row.x + 8.0, row.y + 10.0, 54.0, 28.0), &form, &marks);
            let weight = if selected { Weight::Medium } else { Weight::Regular };
            let tx = row.x + 72.0;
            let name_w = ui.text_width(&p.name, BODY, weight).min(row.right() - tx - 22.0);
            ui.label(rect(tx, row.y + 6.0, row.right() - tx - 22.0, 18.0), &p.name, BODY, weight, t.text, Align::Left);
            if live {
                ui.dot(pt(tx + name_w + 8.0, row.y + 15.5), 3.0, t.green);
            }
            ui.label(rect(tx, row.y + 25.0, row.right() - tx - 8.0, 16.0), &summary(p), SMALL, Weight::Regular, t.text3, Align::Left);
            if res.clicked {
                choose = Some(i);
            }
            y += 52.0;
        }
        let mut add = None;
        for (title, items) in groups.iter() {
            y += 14.0;
            ui.label(rect(s.x + EDGE, y, s.w - 32.0, 20.0), title, SMALL, Weight::Regular, t.text2, Align::Left);
            y += 26.0;
            for i in items {
                let info = &presets()[*i];
                let row = rect(s.x + 8.0, y, s.w - 16.0, 40.0);
                let res = ui.interact(id.with(500 + *i as u64), row);
                if res.hovered {
                    ui.fill(row, 7.0, t.hover);
                }
                let marks: Vec<(Key, wikkey_ui::Color)> = info.changes.iter().filter_map(|(k, a)| crate::board::mark_for(a, &t).map(|m| (*k, m))).collect();
                draw_miniature(ui, rect(row.x + 13.0, row.y + 9.0, 46.0, 22.0), &info.form, &marks);
                let tx = row.x + 72.0;
                // Adding is one click on the row; under the pointer a + says so.
                let room = row.right() - tx - if res.hovered { 26.0 } else { 8.0 };
                ui.label(rect(tx, row.y + 3.0, room, 18.0), &info.name, BODY, Weight::Regular, t.text, Align::Left);
                ui.label(rect(tx, row.y + 20.0, room, 16.0), &info.description, SMALL, Weight::Regular, t.text3, Align::Left);
                if res.hovered {
                    ui.icon(Icon::Plus, pt(row.right() - 13.0, row.y + 20.0), 11.0, t.text);
                }
                ui.tooltip(id.with(900 + *i as u64), row, "Add this profile");
                if res.clicked {
                    add = Some(*i);
                }
                y += 44.0;
            }
        }
        ui.scroll_end();
        ui.hrule(s.x, footer.y, s.w, t.line);
        let half = (s.w - 32.0 - 8.0) / 2.0;
        if ui.button(id.with(2), rect(s.x + EDGE, footer.y + 11.0, half, 28.0), "New", false) {
            self.add_profile(Profile::new("New profile"));
            self.store.prefs.view = V_KEYS;
        }
        if ui.button(id.with(3), rect(s.x + EDGE + half + 8.0, footer.y + 11.0, half, 28.0), "Import\u{2026}", false) {
            host.open_file(1, "Choose a Wikkey profile file");
        }
        if let Some(i) = choose {
            self.select(i);
            self.sync(host);
        }
        if let Some(i) = add {
            self.add_preset(i);
            self.store.prefs.view = if self.profile().layers.iter().all(|l| l.keys.is_empty()) { V_SHORTCUTS } else { V_KEYS };
            self.sync(host);
        }
    }

    fn notes(&mut self, ui: &mut Ui, b: Rect) {
        let t = ui.theme.clone();
        let mut lines: Vec<(wikkey_ui::Color, String)> = Vec::new();
        for problem in self.profile().problems() {
            lines.push((t.red, problem));
        }
        if self.live && !self.perm {
            lines.push((t.red, "Keys are not changed yet: Wikkey has no permission to read the keyboard.".into()));
        }
        if self.snap.secure_input {
            lines.push((t.ochre, "A password field has the keyboard. macOS keeps key presses from every app while it does, so keys are not changed there.".into()));
        }
        if !self.snap.error.is_empty() {
            lines.push((t.red, self.snap.error.clone()));
        }
        if self.snap.caps_routed {
            lines.push((t.text3, "Caps Lock is captured below the event system while this profile is on, so it can be held and tapped like any key.".into()));
        }
        let p = self.profile();
        let on: Vec<String> = p.layers.iter().enumerate().filter(|(i, _)| self.snap.layers.get(*i).copied().unwrap_or(*i == 0)).map(|(_, l)| l.name.clone()).collect();
        lines.push((t.blue, format!("Layers on: {}", on.join(", "))));
        if !self.front.is_empty() {
            lines.push((t.text3, format!("App in front before Wikkey: {}", self.front)));
        }
        if !self.legends.layout.is_empty() {
            lines.push((t.text3, format!("Legends follow the system layout: {}", self.legends.layout)));
        }
        if self.live {
            lines.push((t.text3, format!("{} key events handled since Wikkey opened. Nothing typed is stored.", self.snap.handled)));
        }
        ui.label(rect(b.x + EDGE, b.y + 10.0, 200.0, 20.0), "Notes", SMALL, Weight::Regular, t.text2, Align::Left);
        let list = rect(b.x, b.y + 34.0, b.w, b.h - 38.0);
        let off = ui.scroll_begin(Id::new("notes"), list, lines.len() as f32 * 24.0 + 6.0);
        for (i, (color, text)) in lines.iter().enumerate() {
            let y = list.y + i as f32 * 24.0 - off;
            ui.dot(pt(b.x + EDGE + 4.0, y + 11.0), 3.0, *color);
            ui.label(rect(b.x + EDGE + 16.0, y, b.w - 48.0, 22.0), text, BODY, Weight::Regular, t.text, Align::Left);
        }
        ui.scroll_end();
    }

    // ---- keys ----------------------------------------------------------------------------

    fn keys_view(&mut self, ui: &mut Ui, mut area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("keys");
        let profile = self.profile().clone();
        let form = self.form();
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: profile.settings.symbol_legends, theme: &t };
        let whole = area;

        // Layer names.
        let tabs = area.cut_top(52.0);
        let mut x = tabs.x + EDGE;
        for (i, layer) in profile.layers.iter().enumerate() {
            let w = ui.text_width(&layer.name, BODY, Weight::Medium) + 28.0;
            let r = rect(x, tabs.y + 14.0, w, 28.0);
            let res = ui.interact(id.with(100 + i as u64), r);
            let selected = i == self.layer;
            if selected {
                ui.fill(r, 6.0, t.surface);
                ui.border(r, 6.0, ui.px(), t.line);
            } else if res.hovered {
                ui.fill(r, 6.0, t.hover);
            }
            let weight = if selected { Weight::Medium } else { Weight::Regular };
            ui.label(r, &layer.name, BODY, weight, if selected { t.text } else { t.text2 }, Align::Center);
            if i > 0 && self.snap.layers.get(i).copied().unwrap_or(false) {
                ui.dot(pt(r.right() - 8.0, r.y + 8.0), 2.5, t.blue);
            }
            if res.pressed {
                self.layer = i;
                self.key = None;
            }
            x += w + 4.0;
        }
        let plus = rect(x + 2.0, tabs.y + 14.0, 28.0, 28.0);
        if ui.tool_button(id.with(2), plus, Icon::Plus, "", false) && profile.layers.len() < 16 {
            let name = (profile.layers.len()..).map(|n| format!("Layer {n}")).find(|n| profile.layer_index(n).is_none()).unwrap_or_default();
            self.store.entries[self.sel].profile.layers.push(Layer { name, ..Layer::default() });
            self.layer = profile.layers.len();
            self.key = None;
        }
        ui.tooltip(id.with(3), plus, "Add a layer: another set of keys");
        let hint = if self.layer == 0 { "Choose a key to change what it does." } else { "Keys left as they are fall through to the layer below." };
        let hw = ui.text_width(hint, SMALL, Weight::Regular);
        if plus.right() + hw + 40.0 < tabs.right() {
            ui.label(rect(tabs.right() - hw - EDGE, tabs.y + 14.0, hw + 2.0, 28.0), hint, SMALL, Weight::Regular, t.text3, Align::Left);
        }

        // Keys that are on no keyboard drawing: fn, media keys, mouse buttons.
        let mut extras: Vec<Key> = Vec::new();
        if !form.caps.iter().any(|c| c.key == Key::FN) && cfg!(target_os = "macos") {
            extras.push(Key::FN);
        }
        extras.extend((0x101..=0x110).map(Key).filter(|k| !form.caps.iter().any(|c| c.key == *k)));
        extras.extend((0x122..=0x124).map(Key));

        let layer = self.layer.min(profile.layers.len() - 1);
        let selected = self.key;
        let held = self.snap.physical.clone();
        let look_of = |key: Key| -> Look {
            let bound = profile.layers[layer].keys.get(&key);
            let mut look = match bound {
                Some(a) => ctx.look(key, a),
                None if layer == 0 => ctx.look(key, &Action::Transparent),
                None => {
                    let below = effective(&profile, &(0..profile.layers.len()).map(|i| i < layer).collect::<Vec<_>>(), key);
                    let mut l = if profile.layers[layer].block { ctx.look(key, &Action::None) } else { ctx.look(key, &below) };
                    l.faint = true;
                    l
                }
            };
            look.selected = selected == Some(key);
            look.pressed = held.contains(&key);
            look
        };

        // What this layer changes, in the order of the drawing, then the keys outside it.
        let bound = &profile.layers[layer].keys;
        let mut changed: Vec<(Key, Action)> = form.caps.iter().filter_map(|c| bound.get(&c.key).map(|a| (c.key, a.clone()))).collect();
        let mut rest: Vec<(Key, Action)> = bound.iter().filter(|(k, _)| !form.caps.iter().any(|c| c.key == **k)).map(|(k, a)| (*k, a.clone())).collect();
        rest.sort_by_key(|(k, _)| k.0);
        changed.extend(rest);

        // The keyboard takes the width, leaving room below for the summary.
        let side = 22.0;
        let content = area.inset_xy(side, 0.0);
        let item_h = 38.0;
        let cap_h = 26.0;
        let widest = changed.iter().map(|(k, _)| small_cap_width(ui, &ctx.key(*k), cap_h).min(70.0)).fold(cap_h, f32::max);
        let briefs: Vec<Brief> = changed.iter().map(|(k, a)| brief(&ctx, *k, a)).collect();
        // As many columns as the longest line allows, so that lines are not cut.
        let longest = briefs.iter().map(|b| b.width(ui, &ctx)).fold(0.0, f32::max);
        let need = 8.0 + widest + 28.0 + 12.0 + longest + 20.0;
        let cols = (1..=3).rev().find(|c| content.w / *c as f32 >= need && *c <= changed.len().max(1)).unwrap_or(1);
        let summary_h = 30.0 + changed.len().div_ceil(cols).max(1) as f32 * item_h;
        let room_guess = (area.h - 20.0 - 240.0 - 36.0).max(120.0);
        let guess = place(rect(content.x, area.y + 8.0, content.w, room_guess), &form, 76.0);

        // The keys that are on no drawing sit in a small strip case of their own.
        let su = (guess.unit * 0.62).clamp(22.0, 30.0).round();
        let key_w = 1.3;
        let fits = ((content.w / su - CASE_PAD * 2.0) / key_w).floor().max(1.0) as usize;
        let rows = if extras.len() <= fits { 1 } else { extras.len().div_ceil(fits).max(2) };
        let per_row = extras.len().div_ceil(rows).max(1);
        let strip = Form {
            id: "strip",
            name: "strip",
            flavor: form.flavor,
            width: per_row as f32 * key_w,
            height: rows as f32,
            caps: extras.iter().enumerate().map(|(i, k)| Cap { key: *k, x: (i % per_row) as f32 * key_w, y: (i / per_row) as f32, w: key_w, h: 1.0, extra: None }).collect(),
        };
        let strip_h = case_size(&strip).1 * su;
        let extras_h = if extras.is_empty() { 0.0 } else { 30.0 + strip_h + su * 0.4 };
        let below_h = summary_h + 18.0 + extras_h;
        let room = (area.h - 20.0 - below_h.min(240.0) - 36.0).max(120.0);
        let mut p = place(rect(content.x, area.y + 8.0, content.w, room), &form, 76.0);
        let case = case_rect(p, &form);
        // The board and what is under it are one group, set a little above the middle.
        let group_h = case.h + p.unit * 0.5 + 28.0 + below_h;
        let free = area.h - 16.0 - group_h;
        let dy = (area.y + 8.0 + free.max(0.0) * 0.38 - case.y).round();
        p.y += dy;
        let case = case_rect(p, &form);
        self.board_at = Some(p);
        self.board_unit = p.unit;
        if let Some((key, res)) = draw_form(ui, id.with(4), p, &form, Frame::Case, case, &look_of) {
            if res.pressed {
                self.key = Some(key);
                self.store.prefs.inspector = true;
            }
        }

        let list = rect(content.x - 8.0, case.bottom() + p.unit * 0.5 + 14.0, content.w + 16.0, 0.0);
        let list = rect(list.x, list.y, list.w, (area.bottom() - list.y - 4.0).max(40.0));
        let off = ui.scroll_begin(id.with(5), list, below_h + 16.0);
        let mut y = list.y + 4.0 - off;
        let x0 = content.x;
        ui.label(rect(x0, y, 300.0, 20.0), "On this layer", SMALL, Weight::Regular, t.text2, Align::Left);
        y += 28.0;
        if changed.is_empty() {
            let quiet = if layer == 0 { "Nothing is changed yet. Choose a key above to give it another job." } else { "Nothing is set on this layer yet. Keys left as they are fall through to the layer below." };
            ui.label(rect(x0, y, content.w, item_h - 6.0), quiet, BODY, Weight::Regular, t.text3, Align::Left);
        }
        let col_w = content.w / cols as f32;
        // Read down each column, then across.
        let per_col = changed.len().div_ceil(cols).max(1);
        for (i, ((key, action), b)) in changed.iter().zip(&briefs).enumerate() {
            let cell = rect(x0 - 8.0 + (i / per_col) as f32 * col_w, y + (i % per_col) as f32 * item_h, col_w - 8.0, item_h - 4.0);
            let res = ui.interact(id.with(6000 + key.0 as u64), cell);
            if selected == Some(*key) || res.hovered {
                ui.fill(cell, 7.0, if selected == Some(*key) { t.select } else { t.hover });
            }
            let legend = ctx.key(*key);
            let cap_w = small_cap_width(ui, &legend, cap_h).min(70.0);
            small_cap(ui, rect(cell.x + 8.0, cell.y + (cell.h - cap_h) / 2.0 - 1.0, cap_w, cap_h), &legend, look_of(*key).modifier);
            let ax = cell.x + 8.0 + widest + 14.0;
            ui.icon(Icon::Arrow, pt(ax, cell.y + cell.h / 2.0), 10.0, t.text3);
            let tx = ax + 14.0;
            if let Some(mark) = crate::board::mark_for(action, &t) {
                ui.dot(pt(tx + 3.0, cell.y + cell.h / 2.0), 3.0, mark);
            }
            b.draw(ui, &ctx, rect(tx + 12.0, cell.y, cell.right() - tx - 18.0, cell.h));
            if res.pressed {
                self.key = Some(*key);
                self.store.prefs.inspector = true;
            }
        }
        y += summary_h - 28.0 + 18.0;
        if !extras.is_empty() {
            ui.label(rect(x0, y, 300.0, 20.0), "Keys not in the drawing", SMALL, Weight::Regular, t.text2, Align::Left);
            y += 30.0;
            let (sw, _) = case_size(&strip);
            let sp = Placement { unit: su, x: (case.x + (case.w - sw * su) / 2.0).max(x0).round() + CASE_PAD * su, y: (y + CASE_PAD * su).round() };
            let sc = case_rect(sp, &strip);
            if let Some((key, res)) = draw_form(ui, id.with(7), sp, &strip, Frame::Strip, sc, &look_of) {
                if res.pressed {
                    self.key = Some(key);
                    self.store.prefs.inspector = true;
                }
            }
        }
        ui.scroll_end();
        // Asked last, so that a press on a cap or a tab is theirs: only a press on the
        // empty background takes the selection away.
        if ui.interact(id.with(1), whole).pressed {
            self.key = None;
        }
    }

    // ---- inspector -----------------------------------------------------------------------

    fn inspector(&mut self, ui: &mut Ui, r: Rect) {
        let view = self.store.prefs.view;
        let off = ui.scroll_begin(Id::new("inspector-scroll"), r, self.inspector_h);
        let mut col = Col { x: r.x + EDGE, y: r.y + EDGE - off, w: r.w - EDGE * 2.0 };
        let top = col.y;
        match view {
            V_KEYS => match self.key {
                Some(key) => self.key_inspector(ui, &mut col, key),
                None => self.layer_inspector(ui, &mut col),
            },
            V_SHORTCUTS => self.shortcut_inspector(ui, &mut col),
            _ => self.combo_inspector(ui, &mut col),
        }
        self.inspector_h = col.y - top + EDGE * 2.0;
        ui.scroll_end();
    }

    fn key_inspector(&mut self, ui: &mut Ui, col: &mut Col, key: Key) {
        let t = ui.theme.clone();
        let id = Id::new("key-inspector");
        let mut profile = self.profile().clone();
        let layer = self.layer.min(profile.layers.len() - 1);
        let flavor = self.flavor();
        let ctx = LookContext { legends: &self.legends, flavor, symbols: profile.settings.symbol_legends, theme: &t };
        let bound = profile.layers[layer].keys.get(&key).cloned();
        let mut action = bound.clone().unwrap_or(Action::Transparent);

        // A portrait of the key, about twice its size on the board, with its name beside it.
        let size = (self.board_unit * 2.0).clamp(76.0, 104.0).round();
        let head = col.row(size);
        let mut look = ctx.look(key, &action);
        if bound.is_none() && layer > 0 {
            let below = effective(&profile, &(0..profile.layers.len()).map(|i| i < layer).collect::<Vec<_>>(), key);
            look = if profile.layers[layer].block { ctx.look(key, &Action::None) } else { ctx.look(key, &below) };
        }
        lone_cap(ui, rect(head.x, head.y, size, size), size, &look);
        let tx = head.x + size + 18.0;
        let tw = head.right() - tx;
        let mid = head.y + size / 2.0;
        let now = match &bound {
            Some(a) => match brief(&ctx, key, a) {
                Brief::Words(w) => w,
                Brief::Caps(_) => a.describe(flavor),
            },
            None if layer == 0 => "Does what it always did".to_string(),
            None if profile.layers[layer].block => "Does nothing on this layer".to_string(),
            None => "Falls through to the layer below".to_string(),
        };
        // The name, what the key does now (wrapped, never cut) and the layer, as one block
        // centred on the portrait.
        let lines = wrapped_lines(ui, &now, BODY, tw).min(3);
        let block = 22.0 + lines as f32 * 19.0 + 20.0;
        let top = (mid - block / 2.0).max(head.y);
        ui.label(rect(tx, top, tw, 22.0), &key.title(flavor), TITLE, Weight::Medium, t.text, Align::Left);
        ui.paragraph(rect(tx, top + 22.0, tw, 60.0), &now, BODY, t.text2);
        let on = format!("On the layer {}", profile.layers[layer].name);
        ui.label(rect(tx, top + 24.0 + lines as f32 * 19.0, tw, 16.0), &on, SMALL, Weight::Regular, t.text3, Align::Left);
        col.gap(10.0);
        ui.hrule(col.x, col.y, col.w, t.line);
        col.gap(14.0);
        col.heading(ui, "What it does");
        self.what_it_does = Some(rect(col.x, col.y, col.w, 28.0));

        let layers: Vec<String> = profile.layers.iter().map(|l| l.name.clone()).collect();
        let profiles: Vec<String> = self.store.names().into_iter().filter(|n| *n != profile.name).collect();
        let ed = Ed { look: &ctx, layers: &layers, profiles: &profiles };
        let changed = action_editor(ui, &mut self.pick, &ed, id.with(key.0 as u64 * 31 + layer as u64), col, &mut action, key, false);
        if changed {
            if action == Action::Transparent {
                profile.layers[layer].keys.remove(&key);
            } else {
                profile.layers[layer].keys.insert(key, action.clone());
            }
        }
        col.gap(6.0);
        let r = col.row(28.0);
        if bound.is_some() {
            if ui.button(id.with(2), rect(r.x, r.y, 150.0, r.h), "Put back to normal", false) {
                profile.layers[layer].keys.remove(&key);
            }
        } else if ui.button(id.with(3), rect(r.x, r.y, 150.0, r.h), "Switch this key off", false) {
            profile.layers[layer].keys.insert(key, Action::None);
        }
        if key == Key::FN {
            col.note(ui, "The fn key can be given another job, but the top row keeps reacting to it: that happens inside the keyboard.");
        }
        if key == Key::CAPS_LOCK && cfg!(target_os = "macos") && bound.is_some() {
            col.note(ui, "While this profile is on, Caps Lock is captured below the event system so that it can be held. It is put back when Wikkey pauses or quits.");
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
    }

    fn layer_inspector(&mut self, ui: &mut Ui, col: &mut Col) {
        let t = ui.theme.clone();
        let id = Id::new("layer-inspector");
        let mut profile = self.profile().clone();
        let layer = self.layer.min(profile.layers.len() - 1);
        let head = col.row(26.0);
        ui.label(head, if layer == 0 { "Base layer" } else { "Layer" }, TITLE, Weight::Medium, t.text, Align::Left);
        if layer == 0 {
            col.note(ui, "The base layer is always on. Choose a key in the drawing to change what it does, or add a layer for a second set of keys.");
            col.note(ui, "A layer is switched on by a key: give any key the job \u{201C}Layer\u{201D}.");
        } else {
            col.heading(ui, "Name");
            let mut name = profile.layers[layer].name.clone();
            let res = ui.text_field(id.with(1), col.row(30.0), &mut name, "Name");
            let taken = profile.layers.iter().enumerate().any(|(i, l)| i != layer && l.name.eq_ignore_ascii_case(name.trim()));
            if res.changed && !name.trim().is_empty() && !taken {
                rename_layer(&mut profile, layer, name.trim());
            }
            let r = col.row(28.0);
            ui.checkbox(id.with(2), r, "Keys not set here do nothing", &mut profile.layers[layer].block);
            col.note(ui, "Otherwise they fall through to the layer below.");
            col.heading(ui, "On by itself in these apps");
            let mut apps = profile.layers[layer].apps.join(", ");
            if ui.text_field(id.with(3), col.row(30.0), &mut apps, "com.example.app, other*").changed {
                profile.layers[layer].apps = apps.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
            }
            if !self.front.is_empty() {
                col.note(ui, &format!("The app in front before Wikkey was {}.", self.front));
            }
            col.gap(6.0);
            let r = col.row(28.0);
            if ui.button(id.with(4), rect(r.x, r.y, 130.0, r.h), "Delete this layer", false) {
                profile.layers.remove(layer);
                self.layer = layer - 1;
            }
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
    }

    // ---- shortcuts -----------------------------------------------------------------------

    fn shortcuts_view(&mut self, ui: &mut Ui, mut area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("shortcuts");
        let profile = self.profile().clone();
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true, theme: &t };
        let head = area.cut_top(52.0);
        ui.text_field(id.with(1), rect(head.x + EDGE, head.y + 12.0, 240.0, 28.0), &mut self.search, "Search shortcuts");
        if ui.button(id.with(2), rect(head.right() - EDGE - 140.0, head.y + 12.0, 140.0, 28.0), "Add a shortcut", true) {
            let key = Key::from_name("c").unwrap_or(Key::A);
            let s = Shortcut { from: Chord { mods: Mods(Mods::CTRL), key }, to: Action::Chord(Chord { mods: Mods(Mods::CMD), key }), scope: Scope::All, exact: false, note: String::new() };
            self.profile_mut().shortcuts.push(s);
            self.row = Some(profile.shortcuts.len());
            self.search.clear();
            self.store.prefs.inspector = true;
            return;
        }
        if profile.shortcuts.is_empty() {
            let c = area.inset_xy(EDGE, 0.0);
            ui.label(rect(c.x, c.y + 30.0, c.w, 24.0), "No shortcuts yet", TITLE, Weight::Medium, t.text, Align::Left);
            ui.paragraph(
                rect(c.x, c.y + 60.0, c.w.min(560.0), 100.0),
                "A shortcut rule turns one key press with modifiers into another: Control+C into Command+C, Alt+Tab into the app switcher. Rules can apply everywhere, only in some apps, or everywhere except some apps.",
                BODY,
                t.text2,
            );
            return;
        }
        let needle = self.search.trim().to_lowercase();
        let shown: Vec<usize> = (0..profile.shortcuts.len())
            .filter(|i| {
                let s = &profile.shortcuts[*i];
                needle.is_empty() || s.note.to_lowercase().contains(&needle) || s.from.display(ctx.flavor).to_lowercase().contains(&needle) || s.to.describe(ctx.flavor).to_lowercase().contains(&needle)
            })
            .collect();
        let row_h = 44.0;
        let off = ui.scroll_begin(id.with(3), area, shown.len() as f32 * row_h + 12.0);
        for (n, i) in shown.iter().enumerate() {
            let y = area.y + n as f32 * row_h - off;
            if y + row_h < area.y || y > area.bottom() {
                continue;
            }
            let s = &profile.shortcuts[*i];
            let row = rect(area.x + 8.0, y, area.w - 16.0, row_h - 4.0);
            let res = ui.interact(id.with(1000 + *i as u64), row);
            let selected = self.row == Some(*i);
            if selected || res.hovered {
                ui.fill(row, 7.0, if selected { t.select } else { t.hover });
            }
            let end = chord_caps(ui, &ctx, row.x + 10.0, row.y + 9.0, 22.0, s.from);
            let arrow_x = (row.x + 190.0).max(end + 14.0);
            ui.icon(Icon::Arrow, pt(arrow_x, row.y + row.h / 2.0), 11.0, t.text3);
            let to = rect(arrow_x + 16.0, row.y, 220.0, row.h);
            action_summary(ui, &ctx, to, &s.to);
            let mut note = s.note.clone();
            match &s.scope {
                Scope::Only(list) => note = format!("{}  Only in {}", note, list.join(", ")),
                Scope::Except(list) => note = format!("{}  Not in {}", note, list.join(", ")),
                Scope::All => {}
            }
            let nx = to.right() + 12.0;
            if nx + 60.0 < row.right() {
                ui.label(rect(nx, row.y, row.right() - nx - 10.0, row.h), note.trim(), SMALL, Weight::Regular, t.text2, Align::Left);
            }
            if res.pressed {
                self.row = Some(*i);
                self.store.prefs.inspector = true;
            }
        }
        ui.scroll_end();
    }

    fn shortcut_inspector(&mut self, ui: &mut Ui, col: &mut Col) {
        let t = ui.theme.clone();
        let id = Id::new("shortcut-inspector");
        let mut profile = self.profile().clone();
        let Some(i) = self.row.filter(|i| *i < profile.shortcuts.len()) else {
            ui.label(col.row(26.0), "Shortcuts", TITLE, Weight::Medium, t.text, Align::Left);
            col.note(ui, "Choose a shortcut in the list to change it.");
            return;
        };
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true, theme: &t };
        let layers: Vec<String> = profile.layers.iter().map(|l| l.name.clone()).collect();
        let profiles: Vec<String> = self.store.names().into_iter().filter(|n| *n != profile.name).collect();
        let ed = Ed { look: &ctx, layers: &layers, profiles: &profiles };
        let sid = id.with(i as u64 * 131);
        let s = &mut profile.shortcuts[i];
        ui.label(col.row(26.0), "Shortcut", TITLE, Weight::Medium, t.text, Align::Left);
        col.heading(ui, "When this is pressed");
        chord_editor(ui, &mut self.pick, &ed, sid.with(1), col.row(30.0), &mut s.from);
        ui.checkbox(sid.with(2), col.row(26.0), "Only with exactly these modifiers", &mut s.exact);
        col.heading(ui, "Do this instead");
        action_editor(ui, &mut self.pick, &ed, sid.with(3), col, &mut s.to, s.from.key, true);
        col.heading(ui, "Where");
        let mut mode = match s.scope {
            Scope::All => 0,
            Scope::Only(_) => 1,
            Scope::Except(_) => 2,
        };
        let mut apps = match &s.scope {
            Scope::All => String::new(),
            Scope::Only(l) | Scope::Except(l) => l.join(", "),
        };
        let mode_changed = ui.segmented(sid.with(4), col.row(28.0), &["Everywhere", "Only in", "Except in"], &mut mode);
        let mut apps_changed = false;
        if mode != 0 {
            apps_changed = ui.text_field(sid.with(5), col.row(30.0), &mut apps, "com.example.app, other*").changed;
            let hint = if cfg!(target_os = "macos") { "Apps by bundle identifier, with commas between them. A * at the end matches the rest." } else { "Apps by program name such as notepad.exe, with commas between them. A * at the end matches the rest." };
            col.note(ui, hint);
            if !self.front.is_empty() {
                col.note(ui, &format!("The app in front before Wikkey was {}.", self.front));
            }
        }
        if mode_changed || apps_changed {
            let list: Vec<String> = apps.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
            s.scope = match mode {
                0 => Scope::All,
                1 => Scope::Only(list),
                _ => Scope::Except(list),
            };
        }
        col.heading(ui, "Note");
        ui.text_field(sid.with(6), col.row(30.0), &mut s.note, "What this is for");
        col.gap(6.0);
        let r = col.row(28.0);
        if ui.button(sid.with(7), rect(r.x, r.y, 150.0, r.h), "Delete this shortcut", false) {
            profile.shortcuts.remove(i);
            self.row = None;
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
    }

    // ---- combinations --------------------------------------------------------------------

    fn combos_view(&mut self, ui: &mut Ui, mut area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("combos");
        let profile = self.profile().clone();
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true, theme: &t };
        let head = area.cut_top(52.0);
        ui.label(rect(head.x + EDGE, head.y + 12.0, head.w - 200.0, 28.0), "Keys pressed together", TITLE, Weight::Medium, t.text, Align::Left);
        if ui.button(id.with(2), rect(head.right() - EDGE - 160.0, head.y + 12.0, 160.0, 28.0), "Add a combination", true) {
            let j = Key::from_name("j").unwrap_or(Key::A);
            let k = Key::from_name("k").unwrap_or(Key::Z);
            self.profile_mut().combos.push(Combo { keys: vec![j, k], to: Action::Key(Key::ESCAPE) });
            self.row = Some(profile.combos.len());
            self.store.prefs.inspector = true;
            return;
        }
        if profile.combos.is_empty() {
            let c = area.inset_xy(EDGE, 0.0);
            ui.paragraph(
                rect(c.x, c.y + 8.0, c.w.min(560.0), 100.0),
                "A combination is two or more keys pressed at the same moment that together do something else: J and K for Escape, S and D for Backspace. Pressed one after the other, the keys type as usual. How close together they must be pressed is set under Options.",
                BODY,
                t.text2,
            );
            return;
        }
        let row_h = 44.0;
        let off = ui.scroll_begin(id.with(3), area, profile.combos.len() as f32 * row_h + 12.0);
        for (i, c) in profile.combos.iter().enumerate() {
            let y = area.y + i as f32 * row_h - off;
            let row = rect(area.x + 8.0, y, area.w - 16.0, row_h - 4.0);
            let res = ui.interact(id.with(1000 + i as u64), row);
            let selected = self.row == Some(i);
            if selected || res.hovered {
                ui.fill(row, 7.0, if selected { t.select } else { t.hover });
            }
            let mut x = row.x + 10.0;
            for (n, key) in c.keys.iter().enumerate() {
                if n > 0 {
                    ui.icon(Icon::Plus, pt(x + 6.0, row.y + row.h / 2.0), 8.0, t.text3);
                    x += 14.0;
                }
                x = chord_caps(ui, &ctx, x, row.y + 9.0, 22.0, Chord { mods: Mods(0), key: *key }) + 2.0;
            }
            let arrow_x = (row.x + 190.0).max(x + 14.0);
            ui.icon(Icon::Arrow, pt(arrow_x, row.y + row.h / 2.0), 11.0, t.text3);
            action_summary(ui, &ctx, rect(arrow_x + 16.0, row.y, row.right() - arrow_x - 26.0, row.h), &c.to);
            if res.pressed {
                self.row = Some(i);
                self.store.prefs.inspector = true;
            }
        }
        ui.scroll_end();
    }

    fn combo_inspector(&mut self, ui: &mut Ui, col: &mut Col) {
        let t = ui.theme.clone();
        let id = Id::new("combo-inspector");
        let mut profile = self.profile().clone();
        let Some(i) = self.row.filter(|i| *i < profile.combos.len()) else {
            ui.label(col.row(26.0), "Combinations", TITLE, Weight::Medium, t.text, Align::Left);
            col.note(ui, "Choose a combination in the list to change it.");
            return;
        };
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true, theme: &t };
        let layers: Vec<String> = profile.layers.iter().map(|l| l.name.clone()).collect();
        let profiles: Vec<String> = self.store.names().into_iter().filter(|n| *n != profile.name).collect();
        let ed = Ed { look: &ctx, layers: &layers, profiles: &profiles };
        let cid = id.with(i as u64 * 131);
        let c = &mut profile.combos[i];
        ui.label(col.row(26.0), "Combination", TITLE, Weight::Medium, t.text, Align::Left);
        col.heading(ui, "These keys, pressed together");
        let mut remove = None;
        let count = c.keys.len();
        for (n, key) in c.keys.iter_mut().enumerate() {
            let r = col.row(30.0);
            key_field(ui, &mut self.pick, &ed, cid.with(10 + n as u64), rect(r.x, r.y, r.w - 30.0, r.h), key, None);
            if count > 2 && ui.tool_button(cid.with(30 + n as u64), rect(r.right() - 24.0, r.y + 3.0, 24.0, 24.0), Icon::Close, "", false) {
                remove = Some(n);
            }
        }
        if let Some(n) = remove {
            c.keys.remove(n);
        }
        if c.keys.len() < 4 {
            let r = col.row(26.0);
            if ui.button(cid.with(2), rect(r.x, r.y, 110.0, r.h), "Add a key", false) {
                c.keys.push(Key::from_name("l").unwrap_or(Key::A));
            }
        }
        col.heading(ui, "Do this");
        let home = c.keys.first().copied().unwrap_or(Key::A);
        action_editor(ui, &mut self.pick, &ed, cid.with(3), col, &mut c.to, home, true);
        col.gap(6.0);
        let r = col.row(28.0);
        if ui.button(cid.with(4), rect(r.x, r.y, 170.0, r.h), "Delete this combination", false) {
            profile.combos.remove(i);
            self.row = None;
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
    }

    // ---- options -------------------------------------------------------------------------

    fn options_view(&mut self, ui: &mut Ui, host: &mut Host, area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("options");
        let mut p = self.profile().clone();
        let off = ui.scroll_begin(id.with(1), area, self.options_h);
        let w = (area.w - EDGE * 2.0).min(720.0);
        let x = area.x + ((area.w - w) / 2.0).max(EDGE);
        let mut y = area.y + 10.0 - off;
        let top = y;

        group_title(ui, x, &mut y, w, "Profile");
        let r = option_row(ui, x, &mut y, w, "Name", "");
        let res = ui.text_field(id.with(10), r, &mut p.name, "Name");
        if res.lost_focus || res.submitted {
            let wanted = if p.name.trim().is_empty() { "Untitled".to_string() } else { p.name.trim().to_string() };
            p.name = self.store.unique_name(&wanted, Some(self.sel));
        }
        let r = option_row(ui, x, &mut y, w, "Description", "A line to remember what this profile is for.");
        ui.text_field(id.with(11), r, &mut p.description, "Description");
        let forms: Vec<(&str, &str)> = std::iter::once(("auto", "This computer's keyboard")).chain(wikkey_core::layout::FORMS.iter().copied()).collect();
        let labels: Vec<String> = forms.iter().map(|f| f.1.to_string()).collect();
        let mut index = forms.iter().position(|f| f.0 == p.settings.form).unwrap_or(0);
        let r = option_row(ui, x, &mut y, w, "Keyboard drawn", "The shape of the keyboard in the Keys view. It changes the drawing only.");
        if ui.dropdown(id.with(12), r, &labels, &mut index) {
            p.settings.form = forms[index].0.to_string();
        }
        let mut flavor = match p.settings.flavor.as_str() {
            "mac" => 1,
            "pc" => 2,
            _ => 0,
        };
        let r = option_row(ui, x, &mut y, w, "Key names", "Option and Command, or Alt and Win.");
        if ui.segmented(id.with(13), r, &["Auto", "Apple", "PC"], &mut flavor) {
            p.settings.flavor = ["auto", "mac", "pc"][flavor].to_string();
        }
        let r = option_row(ui, x, &mut y, w, "Symbols on modifier keys", "\u{2318} \u{2325} \u{21E7} \u{2303} in place of the words.");
        ui.toggle(id.with(14), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut p.settings.symbol_legends);
        let r = option_row(ui, x, &mut y, w, "This profile as a file", "A profile is one small text file. It works the same on a Mac and on Windows.");
        let half = (r.w - 8.0) / 2.0;
        if ui.button(id.with(15), rect(r.x, r.y, half, r.h), "Export\u{2026}", false) {
            host.save_file(2, "Save this profile as a file", &format!("{}.json", p.name));
        }
        if ui.button(id.with(16), rect(r.x + half + 8.0, r.y, half, r.h), "Duplicate", false) {
            let mut copy = p.clone();
            copy.name = format!("{} copy", copy.name);
            self.add_profile(copy);
            ui.scroll_end();
            return;
        }
        let r = option_row(ui, x, &mut y, w, "Delete this profile", "The file is removed from the profiles folder.");
        if self.confirm_delete {
            if ui.button(id.with(17), rect(r.x, r.y, half, r.h), "Cancel", false) {
                self.confirm_delete = false;
            }
            if ui.button(id.with(18), rect(r.x + half + 8.0, r.y, half, r.h), "Delete", true) {
                self.delete_profile();
                ui.scroll_end();
                return;
            }
        } else if ui.button(id.with(19), rect(r.x + half + 8.0, r.y, half, r.h), "Delete\u{2026}", false) {
            self.confirm_delete = true;
        }

        group_title(ui, x, &mut y, w, "Tap and hold");
        let s = &mut p.settings;
        let r = option_row(ui, x, &mut y, w, "Hold time", "How long a tap-and-hold key must be down to count as held.");
        ui.number_field(id.with(20), r, &mut s.tap_ms, 50, 2000, 10, "ms");
        let mut mode = match s.hold_mode {
            HoldMode::Timeout => 0,
            HoldMode::OnOtherPress => 1,
            HoldMode::OnOtherRelease => 2,
        };
        let modes: Vec<String> = ["After the hold time", "Or on another key press", "Or on another press and release"].iter().map(|m| m.to_string()).collect();
        let r = option_row(ui, x, &mut y, w, "A key becomes \u{201C}held\u{201D}", "The second choice suits fast typists who use a held key as a modifier.");
        if ui.dropdown(id.with(21), r, &modes, &mut mode) {
            s.hold_mode = [HoldMode::Timeout, HoldMode::OnOtherPress, HoldMode::OnOtherRelease][mode];
        }
        let r = option_row(ui, x, &mut y, w, "Late tap", "A key held past the time and released alone still sends its tap.");
        ui.toggle(id.with(22), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut s.retro_tap);
        let r = option_row(ui, x, &mut y, w, "Tap, then hold, to repeat", "Tap and press again within this time to repeat the tap key. 0 turns it off.");
        ui.number_field(id.with(23), r, &mut s.quick_tap_ms, 0, 1000, 10, "ms");
        let r = option_row(ui, x, &mut y, w, "Double tap", "The longest pause between the taps of a double tap.");
        ui.number_field(id.with(24), r, &mut s.double_tap_ms, 50, 1000, 10, "ms");
        let r = option_row(ui, x, &mut y, w, "Combinations", "How close together the keys of a combination must be pressed.");
        ui.number_field(id.with(25), r, &mut s.combo_ms, 10, 300, 5, "ms");

        group_title(ui, x, &mut y, w, "Modifiers");
        let r = option_row(ui, x, &mut y, w, "Sticky modifiers", "Every modifier waits for the next key, so a shortcut can be typed one key at a time.");
        ui.toggle(id.with(30), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut s.sticky_modifiers);
        let r = option_row(ui, x, &mut y, w, "Two taps lock a sticky modifier", "It stays down until it is tapped again.");
        ui.toggle(id.with(31), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut s.sticky_lock);
        let r = option_row(ui, x, &mut y, w, "Sticky keys give up after", "How long a sticky modifier or a one-key layer waits. 0 waits for ever.");
        ui.number_field(id.with(32), r, &mut s.oneshot_ms, 0, 30000, 250, "ms");
        let r = option_row(ui, x, &mut y, w, "Capitals for one word end after", "Without a key press for this long. 0 never ends by itself.");
        ui.number_field(id.with(33), r, &mut s.caps_word_idle_ms, 0, 60000, 500, "ms");

        group_title(ui, x, &mut y, w, "Repeating and worn keys");
        let mut repeat = match s.repeat {
            Repeat::System => 0,
            Repeat::Off => 1,
            Repeat::Custom => 2,
        };
        let r = option_row(ui, x, &mut y, w, "Held keys repeat", "As the system does it, never, or at a speed set here.");
        if ui.segmented(id.with(40), r, &["System", "Never", "Own"], &mut repeat) {
            s.repeat = [Repeat::System, Repeat::Off, Repeat::Custom][repeat];
        }
        if s.repeat == Repeat::Custom {
            let r = option_row(ui, x, &mut y, w, "Wait before repeating", "");
            ui.number_field(id.with(41), r, &mut s.repeat_delay_ms, 50, 3000, 10, "ms");
            let r = option_row(ui, x, &mut y, w, "Time between repeats", "");
            ui.number_field(id.with(42), r, &mut s.repeat_rate_ms, 5, 1000, 5, "ms");
        }
        let mut text = keys_text(&s.no_repeat);
        let r = option_row(ui, x, &mut y, w, "Keys that never repeat", "Key names with commas between them, such as escape, enter.");
        if ui.text_field(id.with(43), r, &mut text, "none").changed {
            if let Some(keys) = parse_keys(&text) {
                s.no_repeat = keys;
            }
        }
        let r = option_row(ui, x, &mut y, w, "Ignore double presses", "For a worn switch that types twice: a press this soon after a release is ignored. 0 is off.");
        ui.number_field(id.with(44), r, &mut s.debounce_ms, 0, 200, 5, "ms");
        let mut pairs = s.opposing.iter().map(|p| keys_text(p).replace(", ", "+")).collect::<Vec<_>>().join(", ");
        let r = option_row(ui, x, &mut y, w, "Opposing keys", "For games: of two keys such as a+d held together, the one pressed last wins. Pairs with commas between them.");
        if ui.text_field(id.with(45), r, &mut pairs, "a+d, w+s").changed {
            let parsed: Option<Vec<Vec<Key>>> = pairs.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|pair| parse_keys(&pair.replace('+', ","))).collect();
            if let Some(list) = parsed.filter(|l| l.iter().all(|p| p.len() == 2)) {
                s.opposing = list;
            }
        }

        group_title(ui, x, &mut y, w, "Typed text and the pointer");
        let r = option_row(ui, x, &mut y, w, "Pause between typed characters", "For apps that drop characters when text arrives too fast.");
        ui.number_field(id.with(50), r, &mut s.type_delay_ms, 0, 500, 5, "ms");
        let r = option_row(ui, x, &mut y, w, "Pointer keys, top speed", "Points per second when a key moves the pointer.");
        ui.number_field(id.with(51), r, &mut s.pointer_speed, 50, 6000, 50, "pt/s");
        let r = option_row(ui, x, &mut y, w, "Pointer keys, time to top speed", "");
        ui.number_field(id.with(52), r, &mut s.pointer_accel_ms, 0, 5000, 50, "ms");
        let r = option_row(ui, x, &mut y, w, "Scroll keys", "Lines per second.");
        ui.number_field(id.with(53), r, &mut s.wheel_speed, 1, 200, 1, "lines/s");

        group_title(ui, x, &mut y, w, "Where the profile applies");
        let mut only = s.only_apps.join(", ");
        let r = option_row(ui, x, &mut y, w, "Only in these apps", "Empty means everywhere.");
        if ui.text_field(id.with(60), r, &mut only, "everywhere").changed {
            s.only_apps = only.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
        }
        let mut except = s.except_apps.join(", ");
        let front = if self.front.is_empty() { String::new() } else { format!("The app in front before Wikkey was {}.", self.front) };
        let r = option_row(ui, x, &mut y, w, "Never in these apps", &front);
        if ui.text_field(id.with(61), r, &mut except, "none").changed {
            s.except_apps = except.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
        }
        if cfg!(target_os = "macos") {
            let r = option_row(ui, x, &mut y, w, "Capture Caps Lock", "Lets Caps Lock be held and tapped like any key when the profile gives it another job.");
            ui.toggle(id.with(62), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut s.capture_caps_lock);
            let r = option_row(ui, x, &mut y, w, "See the media keys", "Brightness, volume and playback keys can be given other jobs.");
            ui.toggle(id.with(63), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut s.capture_media_keys);
        }

        group_title(ui, x, &mut y, w, "Wikkey");
        let current = crate::board::set_index(&self.store.prefs.caps);
        let r = option_row(ui, x, &mut y, w, "Keycaps", crate::board::SETS[current].name);
        if let Some(i) = keycap_swatches(ui, id.with(80), r, current) {
            self.store.prefs.caps = crate::board::SETS[i].id.to_string();
        }
        let r = option_row(ui, x, &mut y, w, "Open at login", "Starts in the background, with its mark in the menu bar.");
        let mut auto = self.autostart;
        if ui.toggle(id.with(70), rect(r.right() - 32.0, r.y, 32.0, r.h), &mut auto) && self.live {
            match crate::autostart::set(auto) {
                Ok(()) => self.autostart = auto,
                Err(e) => self.say(&format!("That could not be changed: {e}")),
            }
        }
        let r = option_row(ui, x, &mut y, w, "The way out", "Both Shift keys and Escape together pause Wikkey, whatever the profile says. The same keys resume.");
        ui.label(r, "\u{21E7} + \u{21E7} + esc", BODY, Weight::Regular, t.text2, Align::Right);
        let r = option_row(ui, x, &mut y, w, "Privacy", "Wikkey has no network code. Key presses are changed and passed on, never stored. Profiles stay in a folder on this computer.");
        if ui.button(id.with(71), rect(r.x + half + 8.0, r.y, half, r.h), "Show folder", false) {
            let folder = self.store.dir.join("profiles");
            if self.live {
                let _ = std::fs::create_dir_all(&folder);
            }
            host.open_url(&crate::app::file_url(&folder));
        }
        self.options_h = y - top + 30.0;
        ui.scroll_end();
        if p != *self.profile() {
            *self.profile_mut() = p;
        }
    }

    // ---- try -----------------------------------------------------------------------------

    fn try_view(&mut self, ui: &mut Ui, mut area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("try");
        let profile = self.profile().clone();
        let form = self.form();
        let flavor = self.flavor();
        self.tester.set_profile(&profile);
        let now = (ui.time * 1000.0) as u64;
        if !ui.any_popup() {
            ui.capture_keys = true;
            let presses = ui.input.keys.clone();
            for press in presses {
                let Some(key) = press.key else { continue };
                if key == Key::CAPS_LOCK {
                    // Inside a window Caps Lock reports only that its light changed.
                    self.tester.key(key, true, false, now, flavor);
                    self.tester.key(key, false, false, now, flavor);
                } else {
                    self.tester.key(key, press.down, press.repeat, now, flavor);
                }
            }
        }
        if self.tester.deadline().is_some_and(|d| d <= now) {
            self.tester.tick(now, flavor);
        }
        if self.tester.deadline().is_some() {
            ui.request_animation();
        }
        let ctx = LookContext { legends: &self.legends, flavor, symbols: profile.settings.symbol_legends, theme: &t };

        let head = area.cut_top(52.0);
        ui.label(rect(head.x + EDGE, head.y + 8.0, head.w - 160.0, 20.0), "Press keys to see what this profile does with them", BODY, Weight::Medium, t.text, Align::Left);
        ui.label(
            rect(head.x + EDGE, head.y + 28.0, head.w - 160.0, 18.0),
            "While this view is open, key presses stay in this window and the system gets them unchanged.",
            SMALL,
            Weight::Regular,
            t.text2,
            Align::Left,
        );
        if ui.button(id.with(1), rect(head.right() - EDGE - 90.0, head.y + 12.0, 90.0, 28.0), "Start over", false) {
            self.tester.clear();
        }

        let log_h = (area.h * 0.36).clamp(120.0, 260.0);
        let log = area.cut_bottom(log_h);
        let layers = self.tester.layers();
        let held = self.tester.held.clone();
        let board = area.inset_xy(22.0, 10.0);
        let p = place(rect(board.x, board.y, board.w, board.h - 22.0), &form, 64.0);
        draw_form(ui, id.with(2), p, &form, Frame::Case, board, |key| {
            let action = effective(&profile, &layers, key);
            let mut look = ctx.look(key, &action);
            look.pressed = held.contains(&key);
            look
        });

        ui.hrule(log.x, log.y, log.w, t.line);
        let left = rect(log.x + EDGE, log.y + 10.0, 250.0, log.h - 16.0);
        ui.label(rect(left.x, left.y, left.w, 18.0), "Held for the system now", SMALL, Weight::Regular, t.text2, Align::Left);
        let mut x = left.x;
        let outputs = self.tester.outputs();
        if outputs.is_empty() {
            ui.label(rect(left.x, left.y + 24.0, left.w, 22.0), "Nothing", BODY, Weight::Regular, t.text3, Align::Left);
        }
        for key in outputs.iter().take(8) {
            let legend = ctx.key(*key);
            let w = small_cap_width(ui, &legend, 24.0);
            small_cap(ui, rect(x, left.y + 24.0, w, 24.0), &legend, key.is_modifier());
            x += w + 4.0;
        }
        ui.label(rect(left.x, left.y + 62.0, left.w, 18.0), "Layers on", SMALL, Weight::Regular, t.text2, Align::Left);
        let on: Vec<String> = profile.layers.iter().enumerate().filter(|(i, _)| self.tester.layer_on(*i)).map(|(_, l)| l.name.clone()).collect();
        ui.dot(pt(left.x + 4.0, left.y + 95.0), 3.0, t.blue);
        ui.label(rect(left.x + 14.0, left.y + 84.0, left.w - 14.0, 22.0), &on.join(", "), BODY, Weight::Regular, t.text, Align::Left);

        let list = rect(left.right() + 16.0, log.y + 10.0, log.right() - left.right() - 32.0, log.h - 14.0);
        ui.label(rect(list.x, list.y, list.w, 18.0), "Last presses, newest first", SMALL, Weight::Regular, t.text2, Align::Left);
        let rows = rect(list.x, list.y + 24.0, list.w, list.h - 24.0);
        let off = ui.scroll_begin(id.with(3), rows, self.tester.log.len() as f32 * 22.0);
        if self.tester.log.is_empty() {
            ui.label(rect(rows.x, rows.y, rows.w, 22.0), "Nothing pressed yet", BODY, Weight::Regular, t.text3, Align::Left);
        }
        for (i, (what, result)) in self.tester.log.iter().enumerate() {
            let y = rows.y + i as f32 * 22.0 - off;
            let color = if i == 0 { t.text } else { t.text2 };
            ui.label(rect(rows.x, y, 170.0, 22.0), what, BODY, Weight::Regular, color, Align::Left);
            ui.icon(Icon::Arrow, pt(rows.x + 182.0, y + 11.0), 10.0, t.text3);
            ui.label(rect(rows.x + 198.0, y, rows.w - 210.0, 22.0), result, BODY, Weight::Regular, color, Align::Left);
        }
        ui.scroll_end();
    }

    // ---- the on-screen keyboard ----------------------------------------------------------

    pub(crate) fn onscreen_window(&mut self, ui: &mut Ui, host: &mut Host) {
        crate::board::use_set(&self.store.prefs.caps);
        let t = ui.theme.clone();
        let id = Id::new("onscreen");
        let profile = self.profile().clone();
        let form = self.form();
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: profile.settings.symbol_legends, theme: &t };
        let mut area = ui.full();
        let usable = !self.live || (self.perm && self.snap.running);
        if !usable {
            let note = area.cut_bottom(30.0);
            ui.label(note.inset_xy(12.0, 0.0), "The on-screen keyboard can press keys once Wikkey has the permission to do so.", SMALL, Weight::Regular, t.text2, Align::Left);
        }
        let layers = if self.snap.layers.is_empty() { vec![true] } else { self.snap.layers.clone() };
        let paused = self.store.prefs.paused;
        let held = self.snap.physical.clone();
        let latched = self.latched.clone();
        let p = place(area, &form, 80.0);
        let hit = draw_form(ui, id.with(1), p, &form, Frame::Fill, area, |key| {
            let action = if paused { Action::Transparent } else { effective(&profile, &layers, key) };
            let mut look = ctx.look(key, &action);
            look.pressed = held.contains(&key) || latched.contains(&key);
            look
        });
        let Some(hook) = &self.hook else { return };
        if !usable {
            return;
        }
        // The key that went down with the mouse comes up with it, wherever the pointer is.
        if let Some(key) = self.osk_down.filter(|_| !ui.input.down) {
            self.osk_down = None;
            hook.press(key, false);
            for m in std::mem::take(&mut self.latched) {
                hook.press(m, false);
            }
            host.redraw(crate::app::ONSCREEN);
        }
        let Some((key, res)) = hit else { return };
        if !res.pressed {
            return;
        }
        if key.is_modifier() {
            // Modifiers stay down until the next key, so shortcuts can be clicked.
            if let Some(i) = self.latched.iter().position(|k| *k == key) {
                self.latched.remove(i);
                hook.press(key, false);
            } else {
                self.latched.push(key);
                hook.press(key, true);
            }
        } else {
            hook.press(key, true);
            self.osk_down = Some(key);
        }
        host.redraw(crate::app::ONSCREEN);
    }
}
