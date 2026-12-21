//! The main window: the top bar, the strip of profiles, the keyboard with the deck of
//! panels under it, the lists and the inspector.

use crate::app::{delete_layer, duplicate_layer, fill_layer, refers_to_layer, rename_layer, Wikkey, MAIN, VIEWS, V_COMBOS, V_KEYS, V_OPTIONS, V_SHORTCUTS};
use crate::board::{case_rect, case_size, draw_form, draw_miniature, effective, lone_cap, place, Frame, Look, LookContext, Placement, CASE_PAD};
use wikkey_ui::Color;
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

const TOP_H: f32 = 54.0;
const STRIP_H: f32 = 58.0;
const INSPECTOR_W: f32 = 320.0;
const SIDE_W: f32 = 340.0;
const NOTES_H: f32 = 108.0;
const EDGE: f32 = 16.0;
/// The margin of the keyboard and the deck from the sides of the window.
const SIDE: f32 = 28.0;
/// Inside a panel of the deck.
const PAD: f32 = 16.0;
const PANEL_R: f32 = 12.0;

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

/// What a changed key does, in a few words.
fn brief(ctx: &LookContext, key: Key, action: &Action) -> String {
    let words = |a: &Action| -> String {
        match a {
            Action::Key(k) => k.title(ctx.flavor),
            Action::Chord(c) => c.display(ctx.flavor),
            other => other.describe(ctx.flavor),
        }
    };
    match action {
        Action::TapHold { tap, hold, .. } => {
            if **tap == Action::Key(key) {
                format!("{} when held", words(hold))
            } else {
                format!("{} when tapped, {} when held", words(tap), words(hold))
            }
        }
        other => other.describe(ctx.flavor),
    }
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

/// A name in at most two lines no wider than `w`: the second is cut if it is still too long.
fn two_lines(ui: &Ui, text: &str, size: f32, w: f32) -> (String, String) {
    if ui.text_width(text, size, Weight::Regular) <= w {
        return (text.to_string(), String::new());
    }
    let mut first = String::new();
    let mut rest = Vec::new();
    for word in text.split(' ') {
        let trial = if first.is_empty() { word.to_string() } else { format!("{first} {word}") };
        if rest.is_empty() && (first.is_empty() || ui.text_width(&trial, size, Weight::Regular) <= w) {
            first = trial;
        } else {
            rest.push(word);
        }
    }
    (first, rest.join(" "))
}

/// A panel of the deck: a dark card with a hairline.
fn panel(ui: &mut Ui, r: Rect) {
    let t = ui.theme.clone();
    ui.fill(r, PANEL_R, t.panel);
    ui.border(r, PANEL_R, ui.px(), t.line);
}

fn marks_of(changes: &[(Key, Action)], t: &wikkey_ui::ui::Theme) -> Vec<(Key, Color)> {
    changes.iter().filter_map(|(k, a)| crate::board::mark_for(a, t).map(|m| (*k, m))).collect()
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
        let bar = area.cut_top(TOP_H);
        self.top_bar(ui, host, bar);
        if self.live && !self.perm {
            let b = area.cut_top(60.0);
            self.banner(ui, host, b);
        }
        let prefs = self.store.prefs.clone();
        let sh = ui.animate(Id::new("strip-height"), if prefs.sidebar { STRIP_H } else { 0.0 }, 600.0);
        if sh > 0.5 {
            let s = area.cut_top(sh);
            ui.push_clip(s);
            self.profile_strip(ui, host, rect(s.x, s.bottom() - STRIP_H, s.w, STRIP_H));
            ui.pop_clip();
        }
        let bh = ui.animate(Id::new("notes-height"), if prefs.bottom { NOTES_H } else { 0.0 }, 900.0);
        if bh > 0.5 {
            let b = area.cut_bottom(bh);
            ui.push_clip(b);
            self.notes(ui, rect(b.x + SIDE, b.y, b.w - SIDE * 2.0, NOTES_H - 14.0));
            ui.pop_clip();
        }
        let wants = prefs.inspector && matches!(prefs.view, V_SHORTCUTS | V_COMBOS);
        let iw = ui.animate(Id::new("inspector-width"), if wants { INSPECTOR_W } else { 0.0 }, 2200.0);
        if iw > 0.5 {
            let i = area.cut_right(iw);
            ui.push_clip(i);
            ui.fill(i, 0.0, t.panel);
            self.inspector(ui, rect(i.x, i.y, INSPECTOR_W, i.h));
            ui.pop_clip();
            ui.vrule(i.x, i.y, i.h, t.line);
            ui.hrule(i.x, i.y, i.w, t.line);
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

    /// The app's mark and name, the panel switches, the state of Wikkey in the middle and
    /// the areas of the app on the right.
    fn top_bar(&mut self, ui: &mut Ui, host: &mut Host, bar: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("toolbar");
        let mid = bar.y + bar.h / 2.0;

        // The mark: the W of the keycap lettering, in brass.
        let mark = 17.0;
        let mw = ui.legend_width("W", mark);
        ui.legend(rect(bar.x + SIDE, mid - mark / 2.0, mw, mark), "W", mark, t.brass, Align::Left);
        let nx = bar.x + SIDE + mw + 10.0;
        let name_w = ui.label(rect(nx, bar.y, 120.0, bar.h), "Wikkey", TITLE, Weight::Medium, t.text, Align::Left);

        // The panels and the on-screen keyboard, small, beside the name.
        let mut x = nx + name_w + 22.0;
        let switches: [(Icon, &str, u64); 4] = [
            (Icon::Strip, "Show or hide the profiles", 1),
            (Icon::BottomPanel, "Show or hide the key panel", 2),
            (Icon::Notes, "Show or hide the notes", 3),
            (Icon::Keyboard, "On-screen keyboard", 4),
        ];
        for (icon, tip, n) in switches {
            let r = rect(x, mid - 15.0, 30.0, 30.0);
            let on = n == 4 && self.store.prefs.onscreen;
            if ui.tool_button(id.with(n), r, icon, "", on) {
                match n {
                    1 => self.store.prefs.sidebar = !self.store.prefs.sidebar,
                    2 => self.store.prefs.inspector = !self.store.prefs.inspector,
                    3 => self.store.prefs.bottom = !self.store.prefs.bottom,
                    _ => self.toggle_onscreen(host),
                }
            }
            ui.tooltip(id.with(10 + n), r, tip);
            x += 32.0;
        }
        let left_end = x;

        // The areas, as one group of buttons at the right.
        let views: [(Icon, &str); 5] = [(Icon::Key, VIEWS[0]), (Icon::Shortcut, VIEWS[1]), (Icon::Combo, VIEWS[2]), (Icon::Sliders, VIEWS[3]), (Icon::Play, VIEWS[4])];
        let widths: Vec<f32> = views.iter().map(|(_, l)| 12.0 + 14.0 + 8.0 + ui.text_width(l, BODY, Weight::Regular) + 14.0).collect();
        let full: f32 = widths.iter().sum::<f32>() + 8.0;
        let paused = self.store.prefs.paused;
        let (color, words) = if !self.perm {
            (t.red, "Wikkey needs permission")
        } else if self.snap.locked {
            (t.madder, "The keyboard is locked")
        } else if paused {
            (t.ochre, "Wikkey is paused")
        } else if self.snap.running || !self.live {
            (t.green, "Wikkey is on")
        } else {
            (t.text3, "Wikkey is starting")
        };
        let ww = ui.text_width(words, BODY, Weight::Medium);
        let cap_w = 16.0 + 8.0 + 10.0 + ww + 12.0 + 32.0 + 4.0;
        // Labels go when the window is too narrow for them; the icons stay, with tips.
        let labelled = left_end + 24.0 + cap_w + 24.0 + full + SIDE <= bar.right();
        let group_w = if labelled { full } else { views.len() as f32 * 40.0 + 8.0 };
        let group = rect(bar.right() - SIDE - group_w, mid - 21.0, group_w, 42.0);
        ui.fill(group, PANEL_R, t.panel);
        ui.border(group, PANEL_R, ui.px(), t.line);
        let mut bx = group.x + 4.0;
        for (i, (icon, label)) in views.iter().enumerate() {
            let w = if labelled { widths[i] } else { 40.0 };
            let r = rect(bx, group.y + 4.0, w, group.h - 8.0);
            let res = ui.interact(id.with(40 + i as u64), r);
            let current = self.store.prefs.view == i;
            if current {
                ui.fill(r, 8.0, t.select);
            } else if res.hovered {
                ui.fill(r, 8.0, t.hover);
            }
            let ink = if current || res.hovered { t.text } else { t.text2 };
            if labelled {
                ui.icon(*icon, pt(r.x + 12.0 + 7.0, r.y + r.h / 2.0), 14.0, ink);
                ui.label(rect(r.x + 34.0, r.y, w - 34.0, r.h), label, BODY, Weight::Regular, ink, Align::Left);
            } else {
                ui.icon(*icon, r.center(), 15.0, ink);
                ui.tooltip(id.with(50 + i as u64), r, label);
            }
            if res.clicked && !current {
                self.store.prefs.view = i;
                self.row = None;
                self.search.clear();
            }
            bx += w;
        }

        // The state, in a capsule in the middle, with the button that pauses and resumes.
        let cx = (bar.x + bar.w / 2.0 - cap_w / 2.0).clamp(left_end + 16.0, (group.x - 16.0 - cap_w).max(left_end + 16.0));
        let cap = rect(cx.round(), mid - 21.0, cap_w, 42.0);
        ui.fill(cap, 21.0, t.panel);
        ui.border(cap, 21.0, ui.px(), t.line);
        ui.dot(pt(cap.x + 20.0, mid), 4.5, color);
        ui.label(rect(cap.x + 34.0, cap.y, ww + 4.0, cap.h), words, BODY, Weight::Medium, t.text, Align::Left);
        let knob = rect(cap.right() - 36.0, mid - 16.0, 32.0, 32.0);
        let res = ui.interact(id.with(5), knob);
        ui.fill(knob, 16.0, if res.held { t.select } else if res.hovered { t.hover.mix(t.select, 0.5) } else { t.surface });
        ui.icon(if paused { Icon::Play } else { Icon::Pause }, knob.center(), 13.0, t.text);
        ui.tooltip(id.with(15), knob, if paused { "Resume: use the profile again" } else { "Pause: every key back to normal" });
        if res.clicked {
            self.store.prefs.paused = !paused;
            self.sync(host);
        }
    }

    fn banner(&mut self, ui: &mut Ui, host: &mut Host, b: Rect) {
        let t = ui.theme.clone();
        let card = b.inset_xy(SIDE, 6.0);
        ui.fill(card, 10.0, t.panel);
        ui.border(card, 10.0, ui.px(), t.line);
        ui.dot(pt(card.x + 18.0, card.y + 17.0), 4.0, t.red);
        let text_w = card.w - 300.0;
        ui.label(rect(card.x + 32.0, card.y + 6.0, text_w, 22.0), "macOS has not yet allowed Wikkey to read the keyboard", BODY, Weight::Medium, t.text, Align::Left);
        ui.label(
            rect(card.x + 32.0, card.y + 26.0, text_w, 18.0),
            if self.asked_at.is_some_and(|at| self.time - at > 2.5) {
                "No request appeared? macOS asks only once. Open Settings, then switch Wikkey on in the Accessibility list (or add it with +)."
            } else {
                "You can edit and try profiles now. Keys change everywhere once Wikkey is allowed under Privacy & Security, Accessibility."
            },
            SMALL,
            Weight::Regular,
            t.text2,
            Align::Left,
        );
        let id = Id::new("banner");
        if ui.button(id.with(1), rect(card.right() - 256.0, card.y + 10.0, 116.0, 28.0), "Ask macOS", false) {
            Hook::ask_permission();
            self.asked_at = Some(self.time);
        }
        if ui.button(id.with(2), rect(card.right() - 132.0, card.y + 10.0, 120.0, 28.0), "Open Settings", true) {
            host.open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
        }
    }

    /// The profiles as a row of cards, the one in use outlined in brass, and at the end the
    /// card that makes a new one.
    fn profile_strip(&mut self, ui: &mut Ui, host: &mut Host, s: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("profiles");
        let card_h = 44.0;
        let cy = s.y + (s.h - card_h) / 2.0 - 2.0;
        let label_size = 15.0;
        let lw = ui.label(rect(s.x + SIDE, cy, 80.0, card_h), "Profile", label_size, Weight::Regular, t.text2, Align::Left);
        let new_w = 156.0;
        let new = rect(s.right() - SIDE - new_w, cy, new_w, card_h);
        let list = rect(s.x + SIDE + lw + 16.0, cy - 3.0, new.x - 10.0 - (s.x + SIDE + lw + 16.0), card_h + 6.0);

        let n = self.store.entries.len();
        let text_max = 150.0;
        let mut cards: Vec<(f32, String, String)> = Vec::new();
        for e in &self.store.entries {
            let (a, b) = two_lines(ui, &e.profile.name, BODY, text_max);
            let tw = ui.text_width(&a, BODY, Weight::Medium).max(if b.is_empty() { 0.0 } else { ui.text_width(&b, BODY, Weight::Medium) }).min(text_max);
            cards.push(((10.0 + 48.0 + 10.0 + tw + 14.0).max(130.0), a, b));
        }
        let gap = 10.0;
        let total: f32 = cards.iter().map(|c| c.0 + gap).sum::<f32>() - gap;
        let max = (total - list.w).max(0.0);
        let mut off = self.strip_off;
        if ui.hovering(list) && !ui.any_popup() {
            off -= ui.input.scroll.x + ui.input.scroll.y;
        }
        // A profile chosen elsewhere (a menu, a key) is scrolled into view.
        if self.strip_sel != self.sel {
            self.strip_sel = self.sel;
            let start: f32 = cards.iter().take(self.sel).map(|c| c.0 + gap).sum();
            let end = start + cards.get(self.sel).map(|c| c.0).unwrap_or(0.0);
            if start < off {
                off = start;
            } else if end > off + list.w {
                off = end - list.w;
            }
        }
        self.strip_off = off.clamp(0.0, max);
        let off = self.strip_off.round();

        ui.push_clip(list);
        let mut choose = None;
        let mut menu = None;
        let mut x = list.x - off;
        for i in 0..n {
            let (w, a, b) = cards[i].clone();
            let r = rect(x, cy, w, card_h);
            x += w + gap;
            if r.right() < list.x || r.x > list.right() {
                continue;
            }
            let res = ui.interact(id.with(100 + i as u64), r);
            let selected = i == self.sel;
            ui.fill(r, 10.0, if res.hovered && !selected { t.hover } else { t.panel });
            if selected {
                ui.border(r, 10.0, 1.5, t.brass);
            } else {
                ui.border(r, 10.0, ui.px(), t.line);
            }
            let p = &self.store.entries[i].profile;
            let form = crate::board::form_for(p, self.hardware);
            let changes: Vec<(Key, Action)> = p.layers[0].keys.iter().map(|(k, a)| (*k, a.clone())).collect();
            draw_miniature(ui, rect(r.x + 10.0, r.y + (r.h - 24.0) / 2.0, 48.0, 24.0), &form, &marks_of(&changes, &t));
            let tx = r.x + 10.0 + 48.0 + 10.0;
            let tw = r.right() - tx - 12.0;
            let weight = if selected { Weight::Medium } else { Weight::Regular };
            if b.is_empty() {
                ui.label(rect(tx, r.y, tw, r.h), &a, BODY, weight, t.text, Align::Left);
            } else {
                ui.label(rect(tx, r.y + 4.0, tw, 18.0), &a, SMALL, weight, t.text, Align::Left);
                ui.label(rect(tx, r.y + 21.0, tw, 18.0), &b, SMALL, weight, t.text, Align::Left);
            }
            ui.tooltip(id.with(300 + i as u64), r, &summary(p));
            if res.clicked {
                choose = Some(i);
            }
            if res.right_clicked {
                menu = Some(i);
            }
        }
        ui.pop_clip();

        // The card that makes a new profile, always in view.
        let res = ui.interact(id.with(2), new);
        let open = ui.popup_is_open(id.with(2));
        ui.fill(new, 10.0, if res.hovered || open { t.hover } else { t.panel });
        ui.border(new, 10.0, ui.px(), t.line);
        let nw = ui.text_width("New profile", BODY, Weight::Regular);
        let nx = new.x + (new.w - nw - 24.0) / 2.0;
        ui.icon(Icon::Plus, pt(nx + 6.0, new.y + new.h / 2.0), 12.0, t.text);
        ui.label(rect(nx + 24.0, new.y, nw + 2.0, new.h), "New profile", BODY, Weight::Regular, t.text, Align::Left);
        if res.clicked {
            let h = self.new_menu_height();
            ui.open_popup(id.with(2), rect(new.right() - 400.0, new.bottom() + 6.0, 400.0, h.min(ui.height - new.bottom() - 18.0)));
        }
        self.new_profile_menu(ui, host, id.with(2));

        if let Some(i) = menu {
            self.strip_menu = i;
            let m = ui.input.mouse;
            ui.open_popup(id.with(3), rect(m.x, m.y, 230.0, 5.0 * 30.0 + 8.0));
        }
        if let Some(p) = ui.begin_popup(id.with(3)) {
            let items = ["Use this profile", "Name and settings\u{2026}", "Duplicate", "Export\u{2026}", "Delete\u{2026}"];
            let mut picked = None;
            for (k, label) in items.iter().enumerate() {
                let r = rect(p.x + 4.0, p.y + 4.0 + k as f32 * 30.0, p.w - 8.0, 30.0);
                let ir = ui.interact(id.with(400 + k as u64), r);
                if ir.hovered {
                    ui.fill(r, 6.0, t.hover);
                }
                ui.label(r.inset_xy(12.0, 0.0), label, BODY, Weight::Regular, t.text, Align::Left);
                if ir.clicked {
                    picked = Some(k);
                }
            }
            ui.end_popup();
            if let Some(k) = picked {
                ui.close_popup();
                if self.strip_menu != self.sel {
                    self.select(self.strip_menu);
                }
                match k {
                    1 => self.store.prefs.view = V_OPTIONS,
                    2 => {
                        let mut copy = self.profile().clone();
                        copy.name = format!("{} copy", copy.name);
                        self.add_profile(copy);
                    }
                    3 => host.save_file(2, "Save this profile as a file", &format!("{}.json", self.profile().name)),
                    4 => {
                        self.store.prefs.view = V_OPTIONS;
                        self.confirm_delete = true;
                    }
                    _ => {}
                }
                self.sync(host);
            }
        }
        if let Some(i) = choose {
            self.select(i);
            self.sync(host);
        }
    }

    /// The groups of ready-made profiles: for this kind of computer, for any keyboard, for
    /// the other kind.
    fn ready_made_groups() -> [(&'static str, Vec<usize>); 3] {
        let here = if cfg!(target_os = "macos") { "mac" } else { "windows" };
        let (own, other): (Vec<usize>, Vec<usize>) = (0..presets().len()).filter(|i| presets()[*i].home != "any").partition(|i| presets()[*i].home == here);
        let any: Vec<usize> = (0..presets().len()).filter(|i| presets()[*i].home == "any").collect();
        [
            (if here == "mac" { "Ready-made, for this Mac" } else { "Ready-made, for this PC" }, own),
            ("Ready-made, for any keyboard", any),
            (if here == "mac" { "Ready-made, for a Windows PC" } else { "Ready-made, for a Mac" }, other),
        ]
    }

    fn new_menu_height(&self) -> f32 {
        8.0 + 2.0 * 40.0 + 12.0 + Self::ready_made_groups().iter().filter(|g| !g.1.is_empty()).map(|g| 34.0 + g.1.len() as f32 * 50.0).sum::<f32>() + 8.0
    }

    /// The pop-up of the New profile card: an empty profile, a file, or a ready-made one.
    fn new_profile_menu(&mut self, ui: &mut Ui, host: &mut Host, id: Id) {
        let t = ui.theme.clone();
        let Some(p) = ui.begin_popup(id) else { return };
        let content = self.new_menu_height();
        let off = ui.scroll_begin(id.with(1), p, content);
        let mut y = p.y + 8.0 - off;
        let mut action: Option<i64> = None;
        for (k, (icon, label)) in [(Icon::Plus, "Empty profile"), (Icon::Import, "Import from a file\u{2026}")].into_iter().enumerate() {
            let r = rect(p.x + 6.0, y, p.w - 12.0, 36.0);
            let res = ui.interact(id.with(10 + k as u64), r);
            if res.hovered {
                ui.fill(r, 6.0, t.hover);
            }
            ui.icon(icon, pt(r.x + 20.0, r.y + r.h / 2.0), 13.0, t.text2);
            ui.label(rect(r.x + 42.0, r.y, r.w - 50.0, r.h), label, BODY, Weight::Regular, t.text, Align::Left);
            if res.clicked {
                action = Some(-1 - k as i64);
            }
            y += 40.0;
        }
        ui.hrule(p.x + 12.0, y + 4.0, p.w - 24.0, t.line);
        y += 12.0;
        for (title, items) in Self::ready_made_groups().iter() {
            if items.is_empty() {
                continue;
            }
            ui.label(rect(p.x + 18.0, y + 6.0, p.w - 36.0, 22.0), title, SMALL, Weight::Regular, t.text2, Align::Left);
            y += 34.0;
            for i in items {
                let info = &presets()[*i];
                let r = rect(p.x + 6.0, y, p.w - 12.0, 46.0);
                let res = ui.interact(id.with(500 + *i as u64), r);
                if res.hovered {
                    ui.fill(r, 6.0, t.hover);
                }
                draw_miniature(ui, rect(r.x + 10.0, r.y + 10.0, 52.0, 26.0), &info.form, &marks_of(&info.changes, &t));
                let tx = r.x + 76.0;
                ui.label(rect(tx, r.y + 4.0, r.right() - tx - 10.0, 20.0), &info.name, BODY, Weight::Regular, t.text, Align::Left);
                ui.label(rect(tx, r.y + 23.0, r.right() - tx - 10.0, 18.0), &info.description, SMALL, Weight::Regular, t.text2, Align::Left);
                if res.clicked {
                    action = Some(*i as i64);
                }
                y += 50.0;
            }
        }
        ui.scroll_end();
        ui.end_popup();
        let Some(a) = action else { return };
        ui.close_popup();
        match a {
            -1 => {
                self.add_profile(Profile::new("New profile"));
                self.store.prefs.view = V_KEYS;
            }
            -2 => host.open_file(1, "Choose a Wikkey profile file"),
            i => {
                self.add_preset(i as usize);
                self.store.prefs.view = if self.profile().layers.iter().all(|l| l.keys.is_empty()) { V_SHORTCUTS } else { V_KEYS };
            }
        }
        self.sync(host);
    }

    fn notes(&mut self, ui: &mut Ui, b: Rect) {
        let t = ui.theme.clone();
        panel(ui, b);
        let mut lines: Vec<(Color, String)> = Vec::new();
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
        ui.label(rect(b.x + PAD, b.y + 8.0, 200.0, 22.0), "Notes", BODY, Weight::Medium, t.text, Align::Left);
        let list = rect(b.x, b.y + 32.0, b.w, b.h - 36.0);
        let off = ui.scroll_begin(Id::new("notes"), list, lines.len() as f32 * 24.0 + 6.0);
        for (i, (color, text)) in lines.iter().enumerate() {
            let y = list.y + i as f32 * 24.0 - off;
            ui.dot(pt(b.x + PAD + 4.0, y + 11.0), 3.0, *color);
            ui.label(rect(b.x + PAD + 16.0, y, b.w - PAD * 2.0 - 24.0, 22.0), text, BODY, Weight::Regular, t.text, Align::Left);
        }
        ui.scroll_end();
    }

    // ---- keys ----------------------------------------------------------------------------

    /// The keyboard, as large as the room allows, the keys it does not draw in a slim strip
    /// under it, and the deck of panels at the bottom.
    fn keys_view(&mut self, ui: &mut Ui, area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("keys");
        let profile = self.profile().clone();
        let form = self.form();
        let layer = self.layer.min(profile.layers.len() - 1);

        // The key panel on the right; the keyboard and its colour key get the rest.
        let mut room = area;
        let pw = ui.animate(Id::new("key-panel-width"), if self.store.prefs.inspector { SIDE_W } else { 0.0 }, 2200.0);
        if pw > 0.5 {
            let side = room.cut_right(pw);
            ui.push_clip(side);
            ui.fill(side, 0.0, t.panel);
            self.side_panel(ui, rect(side.x, side.y, SIDE_W, side.h));
            ui.pop_clip();
            ui.vrule(side.x, side.y, side.h, t.line);
        }
        ui.hrule(area.x, area.y, area.w, t.line);

        // The line above the keyboard: what to do, and the layers.
        let content = room.inset_xy(SIDE, 0.0);
        let head = rect(content.x, room.y + 18.0, content.w, 30.0);
        let hint = if layer == 0 { "Click a key to change what it does." } else { "Click a key to change what it does on this layer. Pale keys fall through to the layer below." };
        let tabs_w = self.layer_tabs(ui, head);
        ui.label(rect(head.x, head.y, head.w - tabs_w - 16.0, head.h), hint, BODY, Weight::Regular, t.text2, Align::Left);

        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: profile.settings.symbol_legends };

        // Keys that are on no keyboard drawing: fn, media keys, mouse buttons, and keys this
        // layer changes that the drawing does not have.
        let mut extras: Vec<Key> = Vec::new();
        if !form.caps.iter().any(|c| c.key == Key::FN) && cfg!(target_os = "macos") {
            extras.push(Key::FN);
        }
        extras.extend((0x101..=0x110).map(Key).filter(|k| !form.caps.iter().any(|c| c.key == *k)));
        extras.extend((0x122..=0x124).map(Key));
        let mut stray: Vec<Key> = profile.layers[layer].keys.keys().copied().filter(|k| !form.caps.iter().any(|c| c.key == *k) && !extras.contains(k)).collect();
        stray.sort_by_key(|k| k.0);
        extras.extend(stray);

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

        // From the bottom up: the colour key, the strip of other keys, then the keyboard.
        // The keyboard, the strip of other keys and the colour key are one group, centred
        // in the room under the line.
        let below = rect(content.x, head.bottom() + 8.0, content.w, room.bottom() - head.bottom() - 20.0);
        let key_w = 1.6;
        let strip = Form {
            id: "strip",
            name: "strip",
            flavor: form.flavor,
            width: extras.len() as f32 * key_w,
            height: 1.0,
            caps: extras.iter().enumerate().map(|(i, k)| Cap { key: *k, x: i as f32 * key_w, y: 0.0, w: key_w, h: 1.0, extra: None }).collect(),
        };
        let (sw, sh) = case_size(&strip);
        let legend_h = 30.0;
        let gap = 16.0;
        let guess = place(rect(below.x, below.y, below.w, below.h - 90.0), &form, 60.0);
        let su = if extras.is_empty() { 0.0 } else { (guess.unit * 0.42).min(below.w / sw.max(1.0)).clamp(14.0, 26.0).floor() };
        let strip_h = if extras.is_empty() { 0.0 } else { (sh * su).ceil() + gap };
        let mut p = place(rect(below.x, below.y, below.w, below.h - strip_h - legend_h - gap), &form, 60.0);
        let case_h = case_rect(p, &form).h;
        let stack = case_h + strip_h + gap + legend_h;
        let top = (below.y + (below.h - stack) / 2.0).max(below.y);
        p.y = (p.y + top - case_rect(p, &form).y).round();
        let case = case_rect(p, &form);
        let strip_area = if extras.is_empty() { None } else { Some(rect(below.x, case.bottom() + gap, below.w, strip_h - gap)) };
        let legend_row = rect(below.x, case.bottom() + strip_h + gap - 6.0, below.w, legend_h);
        self.board_at = Some(p);
        self.board_unit = p.unit;
        if let Some((key, res)) = draw_form(ui, id.with(4), p, &form, Frame::Case, case, &look_of) {
            if res.pressed {
                self.key = Some(key);
                self.store.prefs.inspector = true;
            }
        }
        if let Some(sa) = strip_area {
            let x = (content.x + (content.w - sw * su) / 2.0).round();
            let sp = Placement { unit: su, x: x + (CASE_PAD * su).round(), y: (sa.y + CASE_PAD * su).round() };
            let sc = case_rect(sp, &strip);
            if let Some((key, res)) = draw_form(ui, id.with(7), sp, &strip, Frame::Strip, sc, &look_of) {
                if res.pressed {
                    self.key = Some(key);
                    self.store.prefs.inspector = true;
                }
            }
        }
        self.colour_key(ui, legend_row, &profile.layers[layer]);

        // Asked after the caps, so that a press on a cap is theirs: only a press on the
        // empty background takes the selection away.
        if ui.interact(id.with(1), room).pressed {
            self.key = None;
        }
    }

    /// What the colours on the keys mean, with how many keys of this layer wear each.
    fn colour_key(&mut self, ui: &mut Ui, r: Rect, layer: &Layer) {
        let t = ui.theme.clone();
        let count = |f: &dyn Fn(&Action) -> bool| layer.keys.values().filter(|a| f(a)).count();
        let mut items: Vec<(Option<Color>, &str, usize)> = crate::board::INKS
            .iter()
            .map(|(c, name)| (Some(*c), *name, count(&|a: &Action| crate::board::ink_for(a) == Some(*c))))
            .collect();
        items.push((None, "Switched off", count(&|a: &Action| *a == Action::None)));
        let widths: Vec<f32> = items
            .iter()
            .map(|(_, name, n)| 14.0 + 8.0 + ui.text_width(name, SMALL, Weight::Regular) + if *n > 0 { 6.0 + ui.text_width(&n.to_string(), SMALL, Weight::Regular) } else { 0.0 })
            .collect();
        let gap = 22.0;
        let total: f32 = widths.iter().sum::<f32>() + gap * (items.len() as f32 - 1.0);
        let mut x = (r.x + (r.w - total) / 2.0).max(r.x).round();
        let y = r.y + 8.0;
        for (i, (ink, name, n)) in items.iter().enumerate() {
            let sw = rect(x, y + 4.0, 14.0, 12.0);
            match ink {
                Some(c) => {
                    ui.fill(sw, 3.0, crate::board::ink_edge(*c));
                    ui.fill(rect(sw.x, sw.y, sw.w, sw.h - 2.0), 3.0, *c);
                }
                None => ui.border(sw, 3.0, 1.2, t.text3),
            }
            let ink_c = if *n > 0 { t.text } else { t.text2 };
            let nw = ui.label(rect(x + 22.0, y, 200.0, 20.0), name, SMALL, Weight::Regular, ink_c, Align::Left);
            if *n > 0 {
                ui.label(rect(x + 22.0 + nw + 6.0, y, 40.0, 20.0), &n.to_string(), SMALL, Weight::Regular, t.text3, Align::Left);
            }
            x += widths[i] + gap;
        }
    }

    /// The layers as small tabs at the right of the line above the keyboard, with a button
    /// that adds one. Returns the width used.
    fn layer_tabs(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let t = ui.theme.clone();
        let id = Id::new("layer-tabs");
        let profile = self.profile().clone();
        let add_w = ui.text_width("Add layer", SMALL, Weight::Regular) + 34.0;
        let widths: Vec<f32> = profile.layers.iter().enumerate().map(|(i, l)| ui.text_width(&l.name, SMALL, Weight::Regular) + if i > 0 { 38.0 } else { 24.0 }).collect();
        let tabs: f32 = if profile.layers.len() > 1 { widths.iter().sum::<f32>() + 8.0 } else { 0.0 };
        let total = tabs + add_w + if tabs > 0.0 { 8.0 } else { 0.0 };
        let mut x = r.right() - total;
        if profile.layers.len() > 1 {
            let group = rect(x, r.y, tabs, r.h);
            ui.fill(group, 8.0, t.panel);
            ui.border(group, 8.0, ui.px(), t.line);
            let mut bx = group.x + 4.0;
            for (i, l) in profile.layers.iter().enumerate() {
                let b = rect(bx, r.y + 3.0, widths[i], r.h - 6.0);
                let res = ui.interact(id.with(10 + i as u64), b);
                let current = i == self.layer;
                if current {
                    ui.fill(b, 6.0, t.select);
                } else if res.hovered {
                    ui.fill(b, 6.0, t.hover);
                }
                let ink = if current { t.text } else { t.text2 };
                if i == 0 {
                    ui.label(b, &l.name, SMALL, Weight::Regular, ink, Align::Center);
                } else {
                    // Every layer but the base has its own menu, opened from the arrow.
                    ui.label(rect(b.x + 12.0, b.y, b.w - 30.0, b.h), &l.name, SMALL, Weight::Regular, ink, Align::Left);
                    ui.icon(Icon::ChevronDown, pt(b.right() - 13.0, b.y + b.h / 2.0), 8.0, ink);
                }
                if i > 0 && self.snap.layers.get(i).copied().unwrap_or(false) {
                    ui.dot(pt(b.right() - 6.0, b.y + 6.0), 2.5, t.green);
                }
                let on_arrow = i > 0 && ui.input.mouse.x > b.right() - 24.0;
                if (res.clicked && (on_arrow || current) && i > 0) || (res.right_clicked && i > 0) {
                    self.layer_menu = i;
                    ui.open_popup(id.with(5), rect(b.x, b.bottom() + 6.0, 200.0, 5.0 * 30.0 + 8.0));
                }
                if res.pressed {
                    self.layer = i;
                    self.key = None;
                }
                bx += widths[i];
            }
            x += tabs + 8.0;
        }
        if let Some(p) = ui.begin_popup(id.with(5)) {
            let i = self.layer_menu.min(profile.layers.len() - 1);
            let items = ["Rename\u{2026}", "Duplicate", "Move left", "Move right", "Delete"];
            let mut picked = None;
            for (k, label) in items.iter().enumerate() {
                let row = rect(p.x + 4.0, p.y + 4.0 + k as f32 * 30.0, p.w - 8.0, 30.0);
                let usable = match k {
                    2 => i > 1,
                    3 => i + 1 < profile.layers.len(),
                    _ => true,
                };
                let ir = ui.interact(id.with(60 + k as u64), row);
                if ir.hovered && usable {
                    ui.fill(row, 6.0, t.hover);
                }
                let ink = if !usable { t.text3 } else if k == 4 { t.red } else { t.text };
                ui.label(row.inset_xy(12.0, 0.0), label, BODY, Weight::Regular, ink, Align::Left);
                if ir.clicked && usable {
                    picked = Some(k);
                }
            }
            ui.end_popup();
            if let Some(k) = picked {
                ui.close_popup();
                let mut p = self.profile().clone();
                self.key = None;
                match k {
                    0 => {
                        self.layer = i;
                        self.store.prefs.inspector = true;
                    }
                    1 => self.layer = duplicate_layer(&mut p, i),
                    2 => {
                        p.layers.swap(i, i - 1);
                        self.layer = i - 1;
                    }
                    3 => {
                        p.layers.swap(i, i + 1);
                        self.layer = i + 1;
                    }
                    _ => {
                        delete_layer(&mut p, i);
                        self.layer = i - 1;
                    }
                }
                *self.profile_mut() = p;
            }
        }
        let add = rect(x, r.y, add_w, r.h);
        let res = ui.interact(id.with(2), add);
        ui.fill(add, 8.0, if res.hovered { t.hover } else { t.window });
        ui.border(add, 8.0, ui.px(), t.line);
        ui.icon(Icon::Plus, pt(add.x + 14.0, add.y + add.h / 2.0), 10.0, t.text2);
        ui.label(rect(add.x + 25.0, add.y, add_w - 27.0, add.h), "Add layer", SMALL, Weight::Regular, t.text2, Align::Left);
        ui.tooltip(id.with(3), add, "A second set of keys, switched on by a key you choose");
        if res.clicked && profile.layers.len() < 16 {
            let name = (profile.layers.len()..).map(|n| format!("Layer {n}")).find(|n| profile.layer_index(n).is_none()).unwrap_or_default();
            self.profile_mut().layers.push(Layer { name, ..Layer::default() });
            self.layer = profile.layers.len();
            self.key = None;
        }
        total
    }

    /// The panel at the right: with no key chosen, a few one-click starting points; with a
    /// key chosen, what it does in words and the choices for it.
    fn side_panel(&mut self, ui: &mut Ui, r: Rect) {
        let off = ui.scroll_begin(Id::new("side-scroll"), r, self.deck_h);
        let mut col = Col::new(r.x + PAD + 4.0, r.y + 20.0 - off, r.w - PAD * 2.0 - 8.0);
        let top = col.y;
        let layer = self.layer.min(self.profile().layers.len() - 1);
        match self.key {
            Some(key) => self.key_panel(ui, &mut col, key),
            None if layer == 0 => self.start_here(ui, &mut col),
            None => {
                let t = ui.theme.clone();
                let name = self.profile().layers[layer].name.clone();
                ui.label(rect(col.x, col.y, col.w, 26.0), &format!("Layer \u{201C}{name}\u{201D}"), TITLE, Weight::Medium, t.text, Align::Left);
                col.y += 36.0;
                col.note(ui, "Click a key to set what it does on this layer. A layer is switched on by a key that has the job \u{201C}Layer\u{201D}.");
                self.layer_settings(ui, &mut col);
            }
        }
        self.deck_h = col.y - top + 40.0;
        ui.scroll_end();
    }

    /// One-click starting points, so the first screen says what Wikkey is for.
    fn start_here(&mut self, ui: &mut Ui, col: &mut Col) {
        let t = ui.theme.clone();
        let id = Id::new("start");
        ui.label(rect(col.x, col.y, col.w, 26.0), "Start here", TITLE, Weight::Medium, t.text, Align::Left);
        col.y += 32.0;
        let h = ui.paragraph(rect(col.x, col.y, col.w, 80.0), "Wikkey changes what the keys of your keyboard do, in every app. Pick one of these, or click any key.", BODY, t.text2);
        col.y += h + 18.0;
        let caps_tap = Action::TapHold { tap: Box::new(Action::Key(Key::ESCAPE)), hold: Box::new(Action::Key(Key::LEFT_CONTROL)), ms: None };
        let swap: [(Key, Key); 4] = [
            (Key::LEFT_COMMAND, Key::LEFT_ALT),
            (Key::LEFT_ALT, Key::LEFT_COMMAND),
            (Key::RIGHT_COMMAND, Key::RIGHT_ALT),
            (Key::RIGHT_ALT, Key::RIGHT_COMMAND),
        ];
        let (cmd, opt) = if cfg!(target_os = "macos") { ("Command", "Option") } else { ("Windows", "Alt") };
        let starts: [(&str, String, Color, Vec<(Key, Action)>); 4] = [
            ("Caps Lock as Escape and Control", "Escape when tapped, Control when held".into(), crate::board::INK_TAP, vec![(Key::CAPS_LOCK, caps_tap)]),
            ("Switch off Caps Lock", "Pressing it does nothing".into(), t.text3, vec![(Key::CAPS_LOCK, Action::None)]),
            (
                if cfg!(target_os = "macos") { "Swap Command and Option" } else { "Swap Windows and Alt" },
                format!("{cmd} and {opt} change places, as on a keyboard made for {}", if cfg!(target_os = "macos") { "Windows" } else { "a Mac" }),
                crate::board::INK_KEY,
                swap.iter().map(|(a, b)| (*a, Action::Key(*b))).collect(),
            ),
            ("Right Command as a second Escape", "Handy on keyboards without a real Escape".into(), crate::board::INK_KEY, vec![(Key::RIGHT_COMMAND, Action::Key(Key::ESCAPE))]),
        ];
        let mut profile = self.profile().clone();
        for (i, (title, detail, ink, changes)) in starts.iter().enumerate() {
            let applied = changes.iter().all(|(k, a)| profile.layers[0].keys.get(k) == Some(a));
            let row = rect(col.x - 10.0, col.y, col.w + 20.0, 58.0);
            let res = ui.interact(id.with(i as u64), row);
            ui.fill(row, 10.0, if res.hovered { t.hover } else { t.surface });
            let sw = rect(row.x + 14.0, row.y + 18.0, 16.0, 16.0);
            if *ink == t.text3 {
                ui.border(sw, 4.0, 1.4, t.text3);
            } else {
                ui.fill(sw, 4.0, crate::board::ink_edge(*ink));
                ui.fill(rect(sw.x, sw.y, sw.w, sw.h - 2.0), 4.0, *ink);
            }
            let tx = row.x + 44.0;
            let tw = row.right() - tx - 34.0;
            ui.label(rect(tx, row.y + 10.0, tw, 20.0), title, BODY, Weight::Medium, t.text, Align::Left);
            ui.label(rect(tx, row.y + 30.0, tw, 18.0), detail, SMALL, Weight::Regular, t.text2, Align::Left);
            if applied {
                ui.icon(Icon::Check, pt(row.right() - 20.0, row.y + row.h / 2.0), 12.0, t.green);
                ui.tooltip(id.with(50 + i as u64), row, "In use. Click to put the keys back as they were");
            } else {
                ui.icon(Icon::Plus, pt(row.right() - 20.0, row.y + row.h / 2.0), 11.0, t.text2);
            }
            if res.clicked {
                for (k, a) in changes {
                    if applied {
                        profile.layers[0].keys.remove(k);
                    } else {
                        profile.layers[0].keys.insert(*k, a.clone());
                    }
                }
                self.layer = 0;
            }
            col.y += 64.0;
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
        // The ready-made profiles, in view: each one is a whole set of changes, used with
        // one click (added the first time, chosen after that).
        col.y += 18.0;
        ui.label(rect(col.x, col.y, col.w, 24.0), "Ready-made profiles", TITLE, Weight::Medium, t.text, Align::Left);
        col.y += 30.0;
        let mut use_preset = None;
        for (title, items) in Self::ready_made_groups().iter() {
            if items.is_empty() {
                continue;
            }
            // Under the heading "Ready-made profiles", "Ready-made, for this Mac" says it twice.
            let short = title.strip_prefix("Ready-made, for").map(|r| format!("For{r}")).unwrap_or_else(|| title.to_string());
            ui.label(rect(col.x, col.y, col.w, 18.0), &short, SMALL, Weight::Regular, t.text2, Align::Left);
            col.y += 24.0;
            for i in items {
                let info = &presets()[*i];
                let row = rect(col.x - 10.0, col.y, col.w + 20.0, 50.0);
                let res = ui.interact(id.with(500 + *i as u64), row);
                let in_use = self.profile().name == info.name;
                ui.fill(row, 10.0, if in_use { t.select } else if res.hovered { t.hover } else { t.window });
                if in_use {
                    ui.border(row, 10.0, 1.5, t.brass);
                }
                draw_miniature(ui, rect(row.x + 10.0, row.y + 12.0, 52.0, 26.0), &info.form, &marks_of(&info.changes, &t));
                let tx = row.x + 74.0;
                let tw = row.right() - tx - 10.0;
                ui.label(rect(tx, row.y + 6.0, tw, 20.0), &info.name, BODY, Weight::Regular, t.text, Align::Left);
                ui.label(rect(tx, row.y + 26.0, tw, 18.0), &info.description, SMALL, Weight::Regular, t.text2, Align::Left);
                ui.tooltip(id.with(900 + *i as u64), row, &info.description);
                if res.clicked {
                    use_preset = Some(*i);
                }
                col.y += 54.0;
            }
            col.y += 8.0;
        }
        if let Some(i) = use_preset {
            let name = presets()[i].name.clone();
            match self.store.entries.iter().position(|e| e.profile.name == name) {
                Some(found) => self.select(found),
                None => self.add_preset(i),
            }
            self.key = None;
            self.layer = 0;
        }
        col.note(ui, "Shortcuts, Combinations and Options hold the rest: shortcuts that send other shortcuts, keys pressed together, and how Wikkey behaves.");
    }

    /// The chosen key: a portrait, what it does in words, the choices and the way back.
    fn key_panel(&mut self, ui: &mut Ui, col: &mut Col, key: Key) {
        let t = ui.theme.clone();
        let id = Id::new("key-panel");
        let profile = self.profile().clone();
        let layer = self.layer.min(profile.layers.len() - 1);
        let flavor = self.flavor();
        let ctx = LookContext { legends: &self.legends, flavor, symbols: profile.settings.symbol_legends };
        let bound = profile.layers[layer].keys.get(&key).cloned();
        let action = bound.clone().unwrap_or(Action::Transparent);
        let size = 64.0;
        let cap = rect(col.x, col.y, size, size);
        let mut look = ctx.look(key, &action);
        if bound.is_none() && layer > 0 {
            let below = effective(&profile, &(0..profile.layers.len()).map(|i| i < layer).collect::<Vec<_>>(), key);
            look = if profile.layers[layer].block { ctx.look(key, &Action::None) } else { ctx.look(key, &below) };
        }
        lone_cap(ui, cap, size, &look);
        if key == Key::CAPS_LOCK && cfg!(target_os = "macos") && bound.is_some() {
            ui.tooltip(id.with(4), cap, "Captured while this profile is on, so it can be held; put back when Wikkey pauses or quits");
        }
        let tx = cap.right() + 16.0;
        let tw = col.x + col.w - tx;
        ui.label(rect(tx, col.y + 4.0, tw, 26.0), &key.title(flavor), TITLE, Weight::Medium, t.text, Align::Left);
        let now = match &bound {
            Some(a) => brief(&ctx, key, a),
            None if layer == 0 => "Does what it always did".to_string(),
            None if profile.layers[layer].block => "Does nothing on this layer".to_string(),
            None => "Falls through to the layer below".to_string(),
        };
        ui.push_clip(rect(tx, col.y + 32.0, tw, 40.0));
        ui.paragraph(rect(tx, col.y + 32.0, tw, 40.0), &now, SMALL, t.text2);
        ui.pop_clip();
        col.y += size + 22.0;
        ui.hrule(col.x, col.y - 10.0, col.w, t.line);

        // The choices: what kind of job the key has, then the details of that job.
        col.heading(ui, "What it does");
        self.what_it_does = Some(rect(col.x, col.y, col.w, 28.0));
        self.key_editor(ui, col, key);
        col.y += 8.0;
        // Read again: the editor above may have just changed the key.
        let bound = self.profile().layers[layer].keys.get(&key).cloned();
        let b = rect(col.x, col.y, col.w, 30.0);
        if bound.is_some() {
            if ui.button(id.with(2), b, "Put this key back to normal", false) {
                self.profile_mut().layers[layer].keys.remove(&key);
            }
            col.y += 38.0;
        } else {
            if ui.button(id.with(3), b, "Switch this key off", false) {
                self.profile_mut().layers[layer].keys.insert(key, Action::None);
            }
            col.y += 38.0;
        }
    }

    fn key_editor(&mut self, ui: &mut Ui, col: &mut Col, key: Key) {
        let id = Id::new("key-inspector");
        let mut profile = self.profile().clone();
        let layer = self.layer.min(profile.layers.len() - 1);
        let flavor = self.flavor();
        let ctx = LookContext { legends: &self.legends, flavor, symbols: profile.settings.symbol_legends };
        let bound = profile.layers[layer].keys.get(&key).cloned();
        let mut action = bound.clone().unwrap_or(Action::Transparent);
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
        match &action {
            Action::Transparent if layer == 0 => col.note(ui, "Unchanged: the key does what it always did. Choose what it should do instead from the menu above."),
            Action::Transparent => col.note(ui, "Unchanged: the key does what the layer below says. Choose what it should do on this layer from the menu above."),
            Action::None => col.note(ui, "Switched off: pressing it has no effect at all."),
            Action::CapsWord | Action::LockKeyboard | Action::NextProfile | Action::Pause | Action::OnScreen => {
                let what = action.describe(flavor);
                col.note(ui, &format!("{what}. Nothing more to set."));
            }
            _ => {}
        }
        if key == Key::FN {
            col.note(ui, "The fn key can be given another job, but the top row keeps reacting to it: that happens inside the keyboard.");
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
    }

    fn layer_settings(&mut self, ui: &mut Ui, col: &mut Col) {
        let t = ui.theme.clone();
        let id = Id::new("layer-inspector");
        let mut profile = self.profile().clone();
        let layer = self.layer.min(profile.layers.len() - 1);
        if layer == 0 {
            col.note(ui, "The base layer is always on. Add a layer for a second set of keys: arrows under the right hand, a numpad, letters of another language.");
            return;
        }
        let flavor = self.flavor();
        let name = profile.layers[layer].name.clone();
        col.heading(ui, "Name");
        let mut edit = name.clone();
        let res = ui.text_field(id.with(1), col.row(30.0), &mut edit, "Name");
        let taken = profile.layers.iter().enumerate().any(|(i, l)| i != layer && l.name.eq_ignore_ascii_case(edit.trim()));
        if res.changed && !edit.trim().is_empty() && !taken {
            rename_layer(&mut profile, layer, edit.trim());
        }

        // A whole language at once: every letter, digit and symbol key types what it
        // types in that layout, whatever layout the system is set to.
        col.y += 6.0;
        col.heading(ui, "Fill with a language");
        let alt = if cfg!(target_os = "macos") { "Option" } else { "AltGr" };
        let levels = ["Letters and Shift".to_string(), format!("With {alt} held")];
        let level_labels: Vec<&str> = levels.iter().map(String::as_str).collect();
        let mut level = self.fill_level;
        if ui.segmented(id.with(19), col.row(28.0), &level_labels, &mut level) {
            self.fill_level = level;
        }
        let r = col.row(30.0);
        let lid = id.with(20);
        let res = ui.interact(lid, r);
        let open = ui.popup_is_open(lid);
        ui.fill(r, 6.0, if res.hovered || open { t.hover } else { t.surface });
        ui.border(r, 6.0, ui.px(), t.line);
        ui.icon(Icon::Keyboard, pt(r.x + 16.0, r.y + r.h / 2.0), 13.0, t.text2);
        ui.label(rect(r.x + 32.0, r.y, r.w - 56.0, r.h), "Choose a keyboard layout\u{2026}", BODY, Weight::Regular, t.text, Align::Left);
        ui.icon(Icon::ChevronDown, pt(r.right() - 14.0, r.y + r.h / 2.0), 10.0, t.text2);
        if res.clicked {
            if self.layout_list.is_empty() && self.live {
                self.layout_list = wikkey_hook::layouts();
            }
            self.lang_search.clear();
            let h = 380.0f32.min(ui.height - r.bottom() - 16.0).max(200.0);
            ui.open_popup(lid, rect(r.x, r.bottom() + 4.0, r.w, h));
            ui.set_focus(lid.with(1));
        }
        let mut chosen: Option<(String, String)> = None;
        if let Some(p) = ui.begin_popup(lid) {
            ui.text_field(lid.with(1), rect(p.x + 8.0, p.y + 8.0, p.w - 16.0, 30.0), &mut self.lang_search, "Search, such as Greek or Arabic");
            let needle = self.lang_search.trim().to_lowercase();
            let shown: Vec<(String, String)> = self.layout_list.iter().filter(|(_, n)| needle.is_empty() || n.to_lowercase().contains(&needle)).cloned().collect();
            let list = rect(p.x, p.y + 46.0, p.w, p.h - 46.0);
            if shown.is_empty() {
                let words = if self.layout_list.is_empty() { "The layouts are read from the system while Wikkey runs." } else { "No layout by that name." };
                ui.label(rect(list.x + 14.0, list.y, list.w - 28.0, 30.0), words, SMALL, Weight::Regular, t.text2, Align::Left);
            }
            let row = 28.0;
            let off = ui.scroll_begin(lid.with(2), list, shown.len() as f32 * row + 8.0);
            for (i, (lid_, name)) in shown.iter().enumerate() {
                let item = rect(list.x + 4.0, list.y + i as f32 * row - off, list.w - 8.0, row);
                if item.bottom() < list.y || item.y > list.bottom() {
                    continue;
                }
                let ir = ui.interact(lid.with(100 + i as u64), item);
                if ir.hovered {
                    ui.fill(item, 5.0, t.hover);
                }
                ui.label(item.inset_xy(10.0, 0.0), name, BODY, Weight::Regular, t.text, Align::Left);
                if ir.clicked {
                    chosen = Some((lid_.clone(), name.clone()));
                }
            }
            ui.scroll_end();
            ui.end_popup();
        }
        if let Some((layout_id, lang)) = chosen {
            ui.close_popup();
            let (n, accents) = fill_layer(&mut profile, layer, &layout_id, &lang, self.fill_level == 1);
            let accents = match accents.len() {
                0 => String::new(),
                1 => format!(", and the accent key {} types accented letters", accents[0]),
                _ => format!(", and the accent keys {} type accented letters", accents.join(" ")),
            };
            self.notice = Some((format!("{n} keys on this layer now type {lang}{accents}"), self.time + 5.0));
        }
        if self.fill_level == 0 {
            col.note(ui, "Every letter, digit and symbol key on this layer types what it types in that layout, capitals with Shift, whatever the system is set to.");
        } else {
            col.note(ui, &format!("Every key types what it types in that layout with {alt} held, and with {alt} and Shift. Languages with more letters than keys keep the rest there: fill one layer with each, and switch them on with different keys."));
        }

        // What switches the layer on, and a way to add a key that does.
        col.y += 6.0;
        col.heading(ui, "Switched on by");
        let hows = ["While held", "Press to switch on and off", "For the next key only"];
        let name_here = profile.layers[layer].name.clone();
        let how_of = |a: &Action| match a {
            Action::LayerToggle(_) | Action::LayerSwitch(_) => hows[1],
            Action::LayerOneShot(_) => hows[2],
            Action::LayerHold(_) => hows[0],
            Action::TapHold { .. } => "When held, as part of tap and hold",
            Action::ByShift { plain, .. } if refers_to_layer(plain, &name_here) => "For the next key, pressed without Shift",
            Action::ByShift { .. } => "For the next key, pressed with Shift",
            _ => "As one of its taps",
        };
        let mut switches: Vec<(usize, Key, String)> = Vec::new();
        for (li, l) in profile.layers.iter().enumerate() {
            for (k, a) in &l.keys {
                if refers_to_layer(a, &profile.layers[layer].name) {
                    switches.push((li, *k, how_of(a).to_string()));
                }
            }
        }
        switches.sort_by_key(|(li, k, _)| (*li, k.0));
        if switches.is_empty() {
            col.note(ui, "No key switches this layer on yet, so it never takes effect. Choose a key for it:");
        }
        let mut remove = None;
        for (n, (li, k, how)) in switches.iter().enumerate() {
            let r = col.row(36.0);
            ui.fill(r, 8.0, t.surface);
            let legend = self.legends.of(*k, flavor, profile.settings.symbol_legends);
            let cw = small_cap_width(ui, &legend, 24.0).min(70.0);
            small_cap(ui, rect(r.x + 6.0, r.y + 6.0, cw, 24.0), &legend, true);
            let where_ = if *li == 0 { String::new() } else { format!(", on {}", profile.layers[*li].name) };
            ui.label(rect(r.x + cw + 14.0, r.y, r.w - cw - 44.0, r.h), &format!("{}: {}{}", k.title(flavor), how.to_lowercase(), where_), SMALL, Weight::Regular, t.text, Align::Left);
            if ui.tool_button(id.with(200 + n as u64), rect(r.right() - 28.0, r.y + 6.0, 24.0, 24.0), Icon::Close, "Remove this switch", false) {
                remove = Some((*li, *k));
            }
        }
        if let Some((li, k)) = remove {
            profile.layers[li].keys.remove(&k);
        }
        let r = col.row(30.0);
        let mut how = self.switch_how;
        let how_labels: Vec<String> = hows.iter().map(|h| h.to_string()).collect();
        if ui.dropdown(id.with(5), r, &how_labels, &mut how) {
            self.switch_how = how;
        }
        let r = col.row(30.0);
        let layers: Vec<String> = profile.layers.iter().map(|l| l.name.clone()).collect();
        let profiles: Vec<String> = Vec::new();
        let ctx = LookContext { legends: &self.legends, flavor, symbols: profile.settings.symbol_legends };
        let ed = Ed { look: &ctx, layers: &layers, profiles: &profiles };
        let kw = r.w - 80.0;
        key_field(ui, &mut self.pick, &ed, id.with(6), rect(r.x, r.y, kw, r.h), &mut self.switch_key, None);
        if ui.button(id.with(7), rect(r.x + kw + 8.0, r.y, 72.0, r.h), "Add", true) {
            let target = profile.layers[layer].name.clone();
            let action = match self.switch_how {
                1 => Action::LayerToggle(target),
                2 => Action::LayerOneShot(target),
                _ => Action::LayerHold(target),
            };
            profile.layers[0].keys.insert(self.switch_key, action);
        }
        col.note(ui, "The key gets this job on the base layer, in place of what it did there.");

        col.y += 6.0;
        col.heading(ui, "Keys left empty here");
        let r = col.row(28.0);
        ui.checkbox(id.with(2), r, "Do nothing", &mut profile.layers[layer].block);
        col.note(ui, "Otherwise they fall through to the layer below.");
        col.heading(ui, "On by itself in these apps");
        let mut apps = profile.layers[layer].apps.join(", ");
        if ui.text_field(id.with(3), col.row(30.0), &mut apps, "com.example.app, other*").changed {
            profile.layers[layer].apps = apps.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
        }
        if !self.front.is_empty() {
            col.note(ui, &format!("The app in front before Wikkey was {}.", self.front));
        }
        col.y += 6.0;
        let r = col.row(30.0);
        let half = (r.w - 8.0) / 2.0;
        if ui.button(id.with(8), rect(r.x, r.y, half, r.h), "Duplicate", false) {
            self.layer = duplicate_layer(&mut profile, layer);
        }
        if ui.button(id.with(4), rect(r.x + half + 8.0, r.y, half, r.h), "Delete layer", false) {
            delete_layer(&mut profile, layer);
            self.layer = layer - 1;
        }
        if profile != *self.profile() {
            *self.profile_mut() = profile;
        }
    }

    // ---- inspector -----------------------------------------------------------------------

    fn inspector(&mut self, ui: &mut Ui, r: Rect) {
        let view = self.store.prefs.view;
        let off = ui.scroll_begin(Id::new("inspector-scroll"), r, self.inspector_h);
        let mut col = Col::new(r.x + EDGE, r.y + EDGE - off, r.w - EDGE * 2.0);
        let top = col.y;
        match view {
            V_SHORTCUTS => self.shortcut_inspector(ui, &mut col),
            _ => self.combo_inspector(ui, &mut col),
        }
        self.inspector_h = col.y - top + EDGE * 2.0;
        ui.scroll_end();
    }

    // ---- shortcuts -----------------------------------------------------------------------

    fn shortcuts_view(&mut self, ui: &mut Ui, mut area: Rect) {
        let t = ui.theme.clone();
        let id = Id::new("shortcuts");
        let profile = self.profile().clone();
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true };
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
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true };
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
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true };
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
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: true };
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
        let ctx = LookContext { legends: &self.legends, flavor, symbols: profile.settings.symbol_legends };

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
        let ctx = LookContext { legends: &self.legends, flavor: self.flavor(), symbols: profile.settings.symbol_legends };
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
