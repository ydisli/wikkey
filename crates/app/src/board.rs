//! Drawing a keyboard: keycaps, their legends and the marks that say what a key does.

use std::collections::HashMap;
use wikkey_core::layout::{Cap, Form};
use wikkey_core::{Action, Flavor, Key, Profile};
use wikkey_ui::ui::{Align, Id, Response, Theme, Ui};
use wikkey_ui::{legend, pt, rect, rgb, Color, Rect};

/// What the system's current layout prints on each key, read once and kept.
#[derive(Default)]
pub struct Legends {
    pub layout: String,
    map: HashMap<Key, String>,
}

impl Legends {
    pub fn load(layout: String, read: impl Fn(Key) -> Option<String>) -> Legends {
        let mut map = HashMap::new();
        for info in wikkey_core::key::KEYS {
            use wikkey_core::Group::*;
            if matches!(info.group, Letter | Digit | Symbol | Intl) {
                if let Some(text) = read(info.key) {
                    map.insert(info.key, text);
                }
            }
        }
        Legends { layout, map }
    }

    /// The legend of a key as printed on a keyboard with this layout.
    pub fn of(&self, key: Key, flavor: Flavor, symbols: bool) -> String {
        if let Some(text) = self.map.get(&key) {
            let upper: String = text.chars().flat_map(char::to_uppercase).collect();
            // Letters are printed as capitals; ß and friends stay as they are.
            return if upper.chars().count() == text.chars().count() { upper } else { text.clone() };
        }
        let Some(info) = key.info() else { return "?".into() };
        let symbol_always = matches!(key.0, 0x4F..=0x52) || info.group == wikkey_core::Group::Media;
        if !info.symbol.is_empty() && (symbols || symbol_always) && legend::covers(info.symbol) {
            return info.symbol.to_string();
        }
        key.label(flavor).to_string()
    }
}

#[derive(Clone, Default)]
pub struct Look {
    pub main: String,
    pub mark: Option<Color>,
    /// The ink the cap is printed in when the key does something else.
    pub ink: Option<Color>,
    pub socket: bool,
    pub modifier: bool,
    pub pressed: bool,
    pub selected: bool,
    /// The key is not part of what is being looked at.
    pub faint: bool,
}

/// The colours of one kind of cap in a set: the top it is touched on, the skirt round its
/// sides and the inks of its legends.
#[derive(Copy, Clone)]
pub struct CapInk {
    pub top: Color,
    pub skirt: Color,
    pub text: Color,
    pub text2: Color,
}

/// A keycap set, named for what it is made of: the letter caps, the modifier caps, the
/// case they sit in and the plate under them.
#[derive(Copy, Clone)]
pub struct CapSet {
    pub id: &'static str,
    pub name: &'static str,
    pub alpha: CapInk,
    pub modifier: CapInk,
    pub case: Color,
    pub plate: Color,
}

const fn ink(top: u32, skirt: u32, text: u32, text2: u32) -> CapInk {
    CapInk { top: rgb(top), skirt: rgb(skirt), text: rgb(text), text2: rgb(text2) }
}

pub const SETS: [CapSet; 4] = [
    CapSet {
        id: "umber",
        name: "Umber and paper",
        alpha: ink(0x37322B, 0x24201B, 0xF1EBE0, 0xB8AFA2),
        modifier: ink(0x2B2722, 0x1C1915, 0xF1EBE0, 0xB8AFA2),
        case: rgb(0x221F1A),
        plate: rgb(0x12100D),
    },
    CapSet {
        id: "bone",
        name: "Bone and slate",
        alpha: ink(0xE9E4D8, 0xC4BDAD, 0x1F1E1B, 0x5F5A4F),
        modifier: ink(0xB9B6AB, 0x918E83, 0x1A1917, 0x47453F),
        case: rgb(0x2E2F31),
        plate: rgb(0x1C1D1F),
    },
    CapSet {
        id: "graphite",
        name: "Graphite",
        alpha: ink(0x3C3D40, 0x28292B, 0xF1EEE6, 0xB7B4AC),
        modifier: ink(0x2B2C2E, 0x1C1D1E, 0xF1EEE6, 0xABA8A0),
        case: rgb(0x161718),
        plate: rgb(0x0C0C0D),
    },
    CapSet {
        id: "porcelain",
        name: "Porcelain and aluminium",
        alpha: ink(0xF3F2EE, 0xCFCDC6, 0x26272A, 0x64656A),
        modifier: ink(0xD6D6D2, 0xAEAEA9, 0x232427, 0x55565A),
        case: rgb(0xC6C8CA),
        plate: rgb(0x6C6F73),
    },
];

/// The index of a set by its short name or its full name; the default set if unknown.
pub fn set_index(name: &str) -> usize {
    let n = name.trim().to_lowercase();
    SETS.iter().position(|s| s.id == n || s.name.to_lowercase() == n || s.name.to_lowercase().replace(' ', "-") == n).unwrap_or(0)
}

thread_local! {
    static SET: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Chooses the set every keycap is drawn in from now on (in this thread).
pub fn use_set(name: &str) {
    SET.with(|s| s.set(set_index(name)));
}

pub fn set() -> &'static CapSet {
    &SETS[SET.with(|s| s.get()).min(SETS.len() - 1)]
}

const WHITE: Color = rgb(0xFFFFFF);
const BLACK: Color = rgb(0x000000);

/// Rounds a length to whole device pixels, never below one.
fn snap(ui: &Ui, v: f32) -> f32 {
    ((v * ui.scale).round() / ui.scale).max(ui.px())
}

fn snap_rect(ui: &Ui, r: Rect) -> Rect {
    let s = ui.scale;
    let (x0, y0) = ((r.x * s).round() / s, (r.y * s).round() / s);
    let (x1, y1) = ((r.right() * s).round() / s, (r.bottom() * s).round() / s);
    rect(x0, y0, x1 - x0, y1 - y0)
}

/// Draws the body of a keycap and returns its top face (of the main piece). A cap is
/// flat, like a printed diagram of one: its face, and under it a solid edge one step
/// darker that gives it thickness. A key that does something else is printed in the ink
/// of what it does now. A switched-off key is an empty outline.
fn cap_body(ui: &mut Ui, r: Rect, extra: Option<Rect>, unit: f32, look: &Look) -> Rect {
    let set = set();
    let px = ui.px();
    let r = snap_rect(ui, r);
    let extra = extra.map(|q| snap_rect(ui, q));
    let pieces: Vec<Rect> = std::iter::once(r).chain(extra).collect();
    let rad = (unit * 0.09).max(1.5);
    let plate = set.plate;
    let soft = |c: Color| if look.faint { plate.mix(c, 0.45) } else { c };

    if look.selected {
        let (gap, ring) = (snap(ui, 1.5), snap(ui, 2.0));
        let paper = ui.theme.text;
        for q in &pieces {
            ui.fill(q.inset(-(gap + ring)), rad + gap + ring, paper);
        }
        for q in &pieces {
            ui.fill(q.inset(-gap), rad + gap, plate);
        }
    }
    let base = if look.modifier { set.modifier } else { set.alpha };
    if look.socket {
        let line = snap(ui, (unit * 0.025).max(1.0));
        for q in &pieces {
            ui.border(*q, rad, line, soft(base.top.mix(base.text2, 0.35)));
        }
        return r;
    }
    let (top, edge_c) = match look.ink {
        Some(c) => (c, ink_edge(c)),
        None => (base.top, base.skirt),
    };
    let edge = snap(ui, (unit * 0.065).max(2.0)).max(px * 2.0);
    let dip = if look.pressed { edge - px } else { 0.0 };
    for q in &pieces {
        ui.fill(*q, rad, soft(edge_c));
    }
    let faces: Vec<Rect> = pieces.iter().map(|q| rect(q.x, q.y + dip, q.w, q.h - edge)).collect();
    for f in &faces {
        ui.fill(*f, rad, soft(top));
    }
    faces[0]
}

/// The edge under a cap printed in an ink: the same ink, deeper.
pub fn ink_edge(c: Color) -> Color {
    c.mix(BLACK, 0.42)
}

/// Black or paper, whichever reads better on an ink.
pub fn ink_text(c: Color) -> Color {
    if luminance(c) > 0.3 {
        rgb(0x1B1814)
    } else {
        rgb(0xF6F1E7)
    }
}

pub fn luminance(c: Color) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// Draws one keycap in the rectangle `r` (and `extra`, for L-shaped Enter keys).
pub fn draw_cap(ui: &mut Ui, r: Rect, extra: Option<Rect>, unit: f32, look: &Look) {
    let face = cap_body(ui, r, extra, unit, look);
    let set = set();
    let base = if look.modifier { set.modifier } else { set.alpha };
    let mut text = match look.ink {
        Some(c) => ink_text(c),
        None => base.text,
    };
    if look.socket {
        text = base.text2.mix(set.plate, 0.3);
    }
    if look.faint {
        text = set.plate.mix(text, 0.5);
    }
    let pad = (unit * 0.08).max(1.5);
    let inner = face.inset_xy(pad, pad * 0.75);
    let single = look.main.chars().count() <= 1;
    let size = if single { unit * 0.24 } else { unit * 0.15 };
    let (size, w) = fit_legend(ui, &look.main, size.clamp(4.0, 18.0), inner.w);
    ui.push_clip(face);
    if w <= inner.w + 0.5 {
        ui.legend(face, &look.main, size, text, Align::Center);
    } else {
        ui.legend(rect(inner.x, face.y, inner.w, face.h), &look.main, size, text, Align::Left);
    }
    ui.pop_clip();
    if let Some(mark) = look.mark {
        let d = (unit * 0.05).clamp(1.8, 3.2);
        ui.dot(pt(face.right() - pad - d * 0.2, face.y + pad * 0.8 + d * 0.6), d, if look.faint { set.plate.mix(mark, 0.6) } else { mark });
    }
}

/// The largest size up to `size` at which a legend fits `room`.
fn fit_legend(ui: &Ui, text: &str, mut size: f32, room: f32) -> (f32, f32) {
    let mut w = ui.legend_width(text, size);
    for _ in 0..6 {
        if w <= room || w <= 0.0 || size <= 4.0 {
            break;
        }
        size = (size * room / w * 0.97).max(4.0);
        w = ui.legend_width(text, size);
    }
    (size, w)
}

/// A cap drawn on its own, as a portrait.
pub fn lone_cap(ui: &mut Ui, r: Rect, unit: f32, look: &Look) {
    draw_cap(ui, r, None, unit, look);
}

/// A small cap with one legend, sized for list rows and buttons.
pub fn small_cap(ui: &mut Ui, r: Rect, legend: &str, modifier: bool) {
    let look = Look { modifier, ..Look::default() };
    let unit = r.h;
    let face = cap_body(ui, r, None, unit, &look);
    let ink = if modifier { set().modifier } else { set().alpha };
    let single = legend.chars().count() <= 1;
    let size = if single { r.h * 0.34 } else { r.h * 0.25 };
    let size = fit_legend(ui, legend, size, face.w - 4.0).0;
    ui.legend(face, legend, size.max(4.0), ink.text, Align::Center);
}

/// The width a small cap needs for its legend.
pub fn small_cap_width(ui: &Ui, legend: &str, h: f32) -> f32 {
    let single = legend.chars().count() <= 1;
    let size = if single { h * 0.34 } else { h * 0.25 };
    (ui.legend_width(legend, size) + 12.0).max(h)
}

/// How a form is placed in an area: the size of one key unit and the top-left corner of
/// the key field. The case is drawn round it.
#[derive(Copy, Clone, Debug)]
pub struct Placement {
    pub unit: f32,
    pub x: f32,
    pub y: f32,
}

/// The case round the keys, in key units: the border on each side and the front lip.
pub const CASE_PAD: f32 = 0.24;
pub const CASE_LIP: f32 = 0.0;

/// How a keyboard is set in its surroundings.
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Frame {
    /// A case standing on the window, with its shadow.
    Case,
    /// The area is the case: it fills it to the edges.
    Fill,
    /// A small companion case beside a keyboard, with only a light shadow.
    Strip,
}

/// The whole size of a form in its case, in key units.
pub fn case_size(form: &Form) -> (f32, f32) {
    (form.width + CASE_PAD * 2.0, form.height + CASE_PAD * 2.0 + CASE_LIP)
}

pub fn place(area: Rect, form: &Form, max_unit: f32) -> Placement {
    let (cw, ch) = case_size(form);
    let unit = (area.w / cw).min(area.h / ch).min(max_unit).max(6.0);
    let unit = (unit * 2.0).floor() / 2.0;
    let x = area.x + (area.w - cw * unit) / 2.0 + CASE_PAD * unit;
    let y = area.y + (area.h - ch * unit) / 2.0 + CASE_PAD * unit;
    Placement { unit, x: x.round(), y: y.round() }
}

/// The rectangle of the case of a placed form.
pub fn case_rect(p: Placement, form: &Form) -> Rect {
    let (cw, ch) = case_size(form);
    rect(p.x - CASE_PAD * p.unit, p.y - CASE_PAD * p.unit, cw * p.unit, ch * p.unit)
}

pub fn cap_rects(p: Placement, cap: &Cap) -> (Rect, Option<Rect>) {
    let gap = (p.unit * 0.04).max(1.0);
    let make = |x: f32, y: f32, w: f32, h: f32| rect(p.x + x * p.unit + gap, p.y + y * p.unit + gap, w * p.unit - gap * 2.0, h * p.unit - gap * 2.0);
    (make(cap.x, cap.y, cap.w, cap.h), cap.extra.map(|(x, y, w, h)| make(x, y, w, h)))
}

/// Where the cap of a key is, if the form has it.
#[cfg(test)]
pub fn key_rect(p: Placement, form: &Form, key: Key) -> Option<Rect> {
    form.caps.iter().find(|c| c.key == key).map(|c| cap_rects(p, c).0)
}

/// The case and the plate the caps stand on: two flat shapes, one hairline round the case.
fn draw_case(ui: &mut Ui, p: Placement, form: &Form, frame: Frame, area: Rect) {
    let set = set();
    let u = p.unit;
    let px = ui.px();
    if frame == Frame::Fill {
        ui.fill(area, 0.0, set.plate);
        return;
    }
    let case = snap_rect(ui, case_rect(p, form));
    let rad = u * 0.2;
    ui.fill(case.inset(-px), rad + px, set.case.mix(WHITE, 0.08));
    ui.fill(case, rad, set.case);
    let well = snap_rect(ui, rect(p.x - u * 0.08, p.y - u * 0.08, form.width * u + u * 0.16, form.height * u + u * 0.16));
    ui.fill(well, u * 0.1, set.plate);
}

/// Draws a whole keyboard and reports the key under the pointer with what happened to it.
pub fn draw_form(ui: &mut Ui, id: Id, p: Placement, form: &Form, frame: Frame, area: Rect, mut look: impl FnMut(Key) -> Look) -> Option<(Key, Response)> {
    draw_case(ui, p, form, frame, area);
    let mut hit = None;
    let mut last = None;
    for cap in &form.caps {
        let (r, extra) = cap_rects(p, cap);
        let res = ui.interact(id.with(cap.key.0 as u64), r);
        let mut l = look(cap.key);
        l.pressed |= res.held;
        if l.selected {
            // Drawn last, so its ring is not covered by the keys next to it.
            last = Some((r, extra, l));
        } else {
            draw_cap(ui, r, extra, p.unit, &l);
        }
        if res.hovered || res.held || res.clicked {
            hit = Some((cap.key, res));
        }
    }
    if let Some((r, extra, l)) = last {
        draw_cap(ui, r, extra, p.unit, &l);
    }
    hit
}

/// The colours of the marks: one per kind of thing a key can do.
/// The ink a key is printed in when it does something else, by what it does now. Printing
/// inks, deep enough for paper-coloured legends (chrome yellow takes black).
///
/// (An accent key switches on a layer named for its accent, "French ^": see [`accent_mark`].)
pub fn ink_for(action: &Action) -> Option<Color> {
    Some(match action {
        Action::Transparent | Action::None => return None,
        Action::ByShift { plain, shift } => return ink_for(plain).or_else(|| ink_for(shift)),
        // An accent key of a language types letters too.
        Action::LayerOneShot(n) if accent_mark(n).is_some() => INK_TEXT,
        Action::Key(_) | Action::Toggle(_) | Action::Turbo { .. } | Action::Sticky(_) => INK_KEY,
        Action::Chord(_) => INK_SHORTCUT,
        Action::Text { .. } => INK_TEXT,
        Action::TapHold { .. } | Action::TapDance(_) => INK_TAP,
        Action::LayerHold(_) | Action::LayerToggle(_) | Action::LayerOneShot(_) | Action::LayerSwitch(_) => INK_LAYER,
        _ => INK_OTHER,
    })
}

pub const INK_KEY: Color = rgb(0x2F5E93);
pub const INK_SHORTCUT: Color = rgb(0xB0402A);
pub const INK_TEXT: Color = rgb(0xDDAE3C);
pub const INK_TAP: Color = rgb(0x2B7763);
pub const INK_LAYER: Color = rgb(0x5E6A20);
pub const INK_OTHER: Color = rgb(0x7A5236);

/// The inks, named, in the order the colour key shows them.
pub const INKS: [(Color, &str); 6] = [
    (INK_KEY, "Another key"),
    (INK_SHORTCUT, "Shortcut"),
    (INK_TEXT, "Text"),
    (INK_TAP, "Tap and hold"),
    (INK_LAYER, "Layer"),
    (INK_OTHER, "Macro and more"),
];

/// A key's ink as a small mark on the dark panels and in miniatures; switched-off keys
/// are a dark grey.
pub fn mark_for(action: &Action, _t: &Theme) -> Option<Color> {
    match action {
        Action::None => Some(rgb(0x4A453D)),
        a => ink_for(a).map(|c| c.mix(WHITE, 0.18)),
    }
}

pub struct LookContext<'a> {
    pub legends: &'a Legends,
    pub flavor: Flavor,
    pub symbols: bool,
}

impl LookContext<'_> {
    pub fn key(&self, key: Key) -> String {
        self.legends.of(key, self.flavor, self.symbols)
    }

    /// The short legend of an action, as it would be printed on a keycap.
    pub fn short(&self, action: &Action) -> String {
        match action {
            Action::Transparent | Action::None => String::new(),
            Action::ByShift { plain, .. } => self.short(plain),
            Action::Key(k) | Action::Toggle(k) | Action::Sticky(k) => self.key(*k),
            Action::Turbo { key, .. } => self.key(*key),
            Action::Chord(c) => {
                let mut s = String::new();
                for (kind, symbol) in [(0x111u16, "\u{2303}"), (0x444, "\u{2325}"), (0x222, "\u{21E7}"), (0x888, "\u{2318}")] {
                    if c.mods.0 & kind != 0 {
                        s.push_str(symbol);
                    }
                }
                s + &self.key(c.key)
            }
            Action::TapHold { tap, .. } => self.short(tap),
            Action::TapDance(list) => list.first().map(|a| self.short(a)).unwrap_or_default(),
            Action::LayerHold(n) | Action::LayerToggle(n) | Action::LayerOneShot(n) | Action::LayerSwitch(n) => n.clone(),
            Action::Text { plain, .. } => wikkey_core::profile::shorten(plain, 5),
            Action::Macro(_) => "macro".into(),
            Action::CapsWord => "caps word".into(),
            Action::LockKeyboard => "lock".into(),
            Action::Profile(n) => wikkey_core::profile::shorten(n, 8),
            Action::NextProfile => "next".into(),
            Action::Pause => "pause".into(),
            Action::OnScreen => "keys".into(),
        }
    }

    /// How the cap of `key` looks when it does `action`.
    pub fn look(&self, key: Key, action: &Action) -> Look {
        let printed = self.key(key);
        let modifier = !matches!(
            key.info().map(|i| i.group),
            Some(wikkey_core::Group::Letter | wikkey_core::Group::Digit | wikkey_core::Group::Symbol | wikkey_core::Group::Intl)
        ) && key != Key::SPACE;
        let mut look = Look { modifier, ..Look::default() };
        match action {
            Action::Transparent => look.main = printed,
            Action::Key(k) if *k == key => look.main = printed,
            Action::None => look.socket = true,
            other => {
                // One label per cap. A key that now types another key or a shortcut shows
                // what it types; anything with more to it keeps its own name. The mark says
                // it is changed and the key panel says how.
                // A key that is one thing with Shift and another without shows the first.
                let shown = match other {
                    Action::ByShift { plain, .. } => plain.as_ref(),
                    a => a,
                };
                look.main = match shown {
                    Action::Key(_) | Action::Chord(_) => self.short(shown),
                    // An accent key shows its accent.
                    Action::LayerOneShot(n) if accent_mark(n).is_some() => accent_mark(n).unwrap_or_default().to_string(),
                    // A key that types a letter of another language shows that letter,
                    // as its capital where Shift gives one.
                    Action::Text { plain, shift } if plain.chars().count() <= 2 => shift.clone().filter(|s| s.chars().count() <= 2).unwrap_or_else(|| plain.clone()),
                    _ => printed,
                };
                look.ink = ink_for(other);
            }
        }
        look
    }
}

/// What a key does in a profile when the given layers are on: the topmost layer that says
/// something about the key wins.
pub fn effective(profile: &Profile, layers_on: &[bool], key: Key) -> Action {
    for (i, layer) in profile.layers.iter().enumerate().rev() {
        if i != 0 && !layers_on.get(i).copied().unwrap_or(false) {
            continue;
        }
        match layer.keys.get(&key) {
            Some(Action::Transparent) | None => {
                if layer.block && i != 0 {
                    return Action::None;
                }
            }
            Some(a) => return a.clone(),
        }
    }
    Action::Transparent
}

/// The form drawn for a profile: its own choice, or one that suits this computer.
pub fn form_for(profile: &Profile, hardware: Option<&str>) -> Form {
    let id = profile.settings.form.as_str();
    if wikkey_core::layout::FORMS.iter().any(|(f, _)| *f == id) {
        return form_by_id(id);
    }
    let shape = hardware.unwrap_or("ansi");
    if cfg!(target_os = "macos") {
        form_by_id(&format!("mac-compact-{shape}"))
    } else {
        form_by_id(if shape == "iso" { "pc-tkl-iso" } else { "pc-tkl-ansi" })
    }
}

thread_local! {
    static FORMS: std::cell::RefCell<HashMap<String, Form>> = std::cell::RefCell::new(HashMap::new());
}

/// A form by its name, built once and then copied: the sidebar asks for one per row and
/// per frame.
fn form_by_id(id: &str) -> Form {
    FORMS.with(|f| f.borrow_mut().entry(id.to_string()).or_insert_with(|| wikkey_core::layout::form(id)).clone())
}

pub fn flavor_for(profile: &Profile, form: &Form) -> Flavor {
    match profile.settings.flavor.as_str() {
        "mac" => Flavor::Mac,
        "pc" => Flavor::Pc,
        _ => form.flavor,
    }
}

/// A small true picture of a keyboard for list rows: the case and its rows of caps in
/// the current set, the changed keys tinted with their marks.
pub fn draw_miniature(ui: &mut Ui, r: Rect, form: &Form, marks: &[(Key, Color)]) {
    let set = set();
    let (cw, ch) = case_size(form);
    let s = ui.scale;
    let u = (r.w / cw).min(r.h / ch);
    let (w, h) = (cw * u, ch * u);
    let case = snap_rect(ui, rect(r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, w, h));
    let px = ui.px();
    ui.fill(case, u * 0.35, set.case);
    let ox = case.x + CASE_PAD * u;
    let oy = case.y + CASE_PAD * u;
    ui.fill(snap_rect(ui, rect(ox - px, oy - px, form.width * u + px * 2.0, form.height * u + px * 2.0)), 0.0, set.plate);
    let edge = |v: f32| (v * s).round() / s;
    for cap in &form.caps {
        let modifier = !matches!(
            cap.key.info().map(|i| i.group),
            Some(wikkey_core::Group::Letter | wikkey_core::Group::Digit | wikkey_core::Group::Symbol | wikkey_core::Group::Intl)
        ) && cap.key != Key::SPACE;
        let ink = if modifier { set.modifier } else { set.alpha };
        let color = marks.iter().find(|m| m.0 == cap.key).map(|m| m.1).unwrap_or(ink.top);
        for (x, y, cw, chh) in std::iter::once((cap.x, cap.y, cap.w, cap.h)).chain(cap.extra) {
            let x0 = edge(ox + x * u);
            let y0 = edge(oy + y * u);
            let x1 = edge(ox + (x + cw) * u) - px;
            let y1 = edge(oy + (y + chh) * u) - px;
            ui.fill(rect(x0, y0, (x1 - x0).max(px), (y1 - y0).max(px)), 0.0, color);
        }
    }
}

/// The accent of a layer a language fill made for a dead key, "French ^" giving "^": the
/// last word of the name, one or two marks that are not letters or digits.
pub fn accent_mark(layer: &str) -> Option<&str> {
    let (_, last) = layer.rsplit_once(' ')?;
    (!last.is_empty() && last.chars().count() <= 2 && last.chars().all(|c| !c.is_alphanumeric())).then_some(last)
}
