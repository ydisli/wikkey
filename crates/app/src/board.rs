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
    /// A second, smaller legend under the main one (the "hold" half of a key).
    pub sub: String,
    /// What is printed on the physical key, shown small when the key does something else.
    pub corner: String,
    pub mark: Option<Color>,
    pub socket: bool,
    pub modifier: bool,
    pub pressed: bool,
    pub selected: bool,
    /// The key is not part of what is being looked at.
    pub faint: bool,
}

pub struct CapColors {
    pub top: Color,
    pub skirt: Color,
    pub text: Color,
    pub text2: Color,
}

pub fn cap_colors(t: &Theme, modifier: bool) -> CapColors {
    match (t.dark, modifier) {
        (false, false) => CapColors { top: rgb(0xEFEADD), skirt: rgb(0xD2CCBD), text: rgb(0x262522), text2: rgb(0x7B766B) },
        (false, true) => CapColors { top: rgb(0xBDB9AE), skirt: rgb(0xA29E93), text: rgb(0x262522), text2: rgb(0x625E55) },
        (true, false) => CapColors { top: rgb(0x55524C), skirt: rgb(0x403E39), text: rgb(0xF1EEE6), text2: rgb(0xAAA69C) },
        (true, true) => CapColors { top: rgb(0x383632), skirt: rgb(0x2B2A27), text: rgb(0xE4E1D9), text2: rgb(0x96928A) },
    }
}

/// Draws one keycap in the rectangle `r` (and `extra`, for L-shaped Enter keys).
pub fn draw_cap(ui: &mut Ui, r: Rect, extra: Option<Rect>, unit: f32, look: &Look) {
    let t = ui.theme.clone();
    let radius = (unit * 0.1).clamp(2.0, 7.0);
    let fade = if look.faint { 0.42 } else { 1.0 };
    // Faint caps are mixed into the window colour, not made see-through, so the two
    // pieces of an L-shaped key do not show where they overlap.
    let window = t.window;
    let soft = |c: Color| if look.faint { window.mix(c, 0.42) } else { c };
    if look.socket {
        // A switch with no cap on it: the plate, the housing and the cross of the stem.
        for q in std::iter::once(r).chain(extra) {
            ui.fill(q, radius, soft(t.panel.mix(t.line, 0.5)));
            ui.border(q, radius, ui.px(), t.line.mix(t.text3, 0.5).fade(fade));
        }
        let c = r.center();
        let s = (unit * 0.2).min(r.h * 0.3);
        let housing = rect(c.x - s, c.y - s, s * 2.0, s * 2.0);
        ui.border(housing, s * 0.3, 1.0, t.text3.fade(0.7 * fade));
        let k = s * 0.45;
        ui.line(pt(c.x - k, c.y), pt(c.x + k, c.y), 1.3, t.text3.fade(fade));
        ui.line(pt(c.x, c.y - k), pt(c.x, c.y + k), 1.3, t.text3.fade(fade));
    } else {
        let c = cap_colors(&t, look.modifier);
        let press = if look.pressed { 1.0 } else { 0.0 };
        let top_color = if look.pressed { c.top.mix(c.skirt, 0.75) } else { c.top };
        let side = (unit * 0.045).clamp(1.0, 3.0);
        let lip = (unit * 0.1).clamp(2.0, 6.0) * (1.0 - 0.6 * press);
        for q in std::iter::once(r).chain(extra) {
            ui.fill(q, radius, soft(c.skirt));
        }
        for q in std::iter::once(r).chain(extra) {
            let face = rect(q.x + side, q.y + side * 0.6 + press, q.w - side * 2.0, q.h - side * 0.6 - lip);
            ui.fill(face, (radius - 1.0).max(1.0), soft(top_color));
        }
        let face = rect(r.x + side, r.y + side * 0.6 + press, r.w - side * 2.0, r.h - side * 0.6 - lip);
        let pad = (unit * 0.11).max(2.0);
        let inner = face.inset_xy(pad, pad * 0.7);
        let text = c.text.fade(fade);
        let text2 = c.text2.fade(fade);
        let has_corner = !look.corner.is_empty();
        if has_corner {
            let mut size = (unit * 0.125).clamp(4.5, 8.0);
            let room = if look.mark.is_some() { inner.w - unit * 0.14 } else { inner.w };
            let natural = ui.legend_width(&look.corner, size);
            if natural > room && natural > 0.0 {
                size = (size * room / natural).max(4.0);
            }
            let w = ui.legend_width(&look.corner, size).min(room);
            ui.push_clip(rect(face.x, face.y, inner.x - face.x + room, face.h));
            ui.legend(rect(inner.x, inner.y, w, size * 1.4), &look.corner, size, text2, Align::Left);
            ui.pop_clip();
        }
        let single = look.main.chars().count() <= 1;
        let mut size = if single { unit * 0.27 } else { unit * 0.165 };
        size = size.clamp(5.0, 22.0);
        // Shrink long legends until they fit the cap.
        let mut w = ui.legend_width(&look.main, size);
        if w > inner.w && w > 0.0 {
            size = (size * inner.w / w).max(4.2);
            w = ui.legend_width(&look.main, size);
        }
        let has_sub = !look.sub.is_empty();
        let mut area = face;
        if has_corner {
            area.y += unit * 0.1;
            area.h -= unit * 0.1;
        }
        if has_sub {
            area.h -= unit * 0.2;
        }
        ui.push_clip(face);
        if w <= inner.w + 0.5 {
            ui.legend(area, &look.main, size, text, Align::Center);
        } else {
            ui.legend(rect(inner.x, area.y, inner.w, area.h), &look.main, size, text, Align::Left);
        }
        if has_sub {
            let mut s = (unit * 0.125).clamp(4.5, 9.0);
            let sw = ui.legend_width(&look.sub, s);
            if sw > inner.w {
                s = (s * inner.w / sw).max(4.0);
            }
            let line = rect(face.x, face.bottom() - unit * 0.27, face.w, unit * 0.22);
            ui.legend(line, &look.sub, s, text2, Align::Center);
        }
        ui.pop_clip();
        if let Some(mark) = look.mark {
            let d = (unit * 0.055).clamp(1.8, 3.4);
            ui.dot(pt(face.right() - pad * 0.9 - d * 0.2, face.y + pad * 0.9 + d * 0.2), d, mark.fade(fade));
        }
    }
    if look.selected {
        for q in std::iter::once(r).chain(extra) {
            ui.border(q.inset(-2.5), radius + 2.5, 1.8, t.ink);
        }
    }
}

/// How a form is placed in an area: the size of one key unit and the top-left corner.
#[derive(Copy, Clone)]
pub struct Placement {
    pub unit: f32,
    pub x: f32,
    pub y: f32,
}

pub fn place(area: Rect, form: &Form, max_unit: f32) -> Placement {
    let unit = (area.w / form.width).min(area.h / form.height).min(max_unit).max(8.0);
    let unit = (unit * 2.0).floor() / 2.0;
    Placement { unit, x: (area.x + (area.w - form.width * unit) / 2.0).round(), y: (area.y + (area.h - form.height * unit) / 2.0).round() }
}

pub fn cap_rects(p: Placement, cap: &Cap) -> (Rect, Option<Rect>) {
    let gap = (p.unit * 0.04).max(1.0);
    let make = |x: f32, y: f32, w: f32, h: f32| rect(p.x + x * p.unit + gap, p.y + y * p.unit + gap, w * p.unit - gap * 2.0, h * p.unit - gap * 2.0);
    (make(cap.x, cap.y, cap.w, cap.h), cap.extra.map(|(x, y, w, h)| make(x, y, w, h)))
}

/// Draws a whole keyboard and reports the key under the pointer with what happened to it.
pub fn draw_form(ui: &mut Ui, id: Id, area: Rect, form: &Form, max_unit: f32, mut look: impl FnMut(Key) -> Look) -> Option<(Key, Response)> {
    let p = place(area, form, max_unit);
    let mut hit = None;
    for cap in &form.caps {
        let (r, extra) = cap_rects(p, cap);
        let res = ui.interact(id.with(cap.key.0 as u64), r);
        let mut l = look(cap.key);
        l.pressed |= res.held;
        draw_cap(ui, r, extra, p.unit, &l);
        if res.hovered || res.held || res.clicked {
            hit = Some((cap.key, res));
        }
    }
    hit
}

/// The colours of the marks: one per kind of thing a key can do.
pub fn mark_for(action: &Action, t: &Theme) -> Option<Color> {
    Some(match action {
        Action::Transparent => return None,
        Action::None => t.red,
        Action::Key(_) | Action::Chord(_) | Action::Toggle(_) | Action::Turbo { .. } | Action::Sticky(_) => t.text2,
        Action::TapHold { .. } | Action::TapDance(_) => t.ochre,
        Action::LayerHold(_) | Action::LayerToggle(_) | Action::LayerOneShot(_) | Action::LayerSwitch(_) => t.blue,
        Action::Text { .. } => t.green,
        Action::Macro(_) => t.madder,
        _ => t.ochre,
    })
}

pub struct LookContext<'a> {
    pub legends: &'a Legends,
    pub flavor: Flavor,
    pub symbols: bool,
    pub theme: &'a Theme,
}

impl LookContext<'_> {
    pub fn key(&self, key: Key) -> String {
        self.legends.of(key, self.flavor, self.symbols)
    }

    /// The short legend of an action, as it would be printed on a keycap.
    pub fn short(&self, action: &Action) -> String {
        match action {
            Action::Transparent | Action::None => String::new(),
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
                look.main = self.short(other);
                look.corner = printed;
                look.mark = mark_for(other, self.theme);
                if let Action::TapHold { hold, .. } = other {
                    look.sub = self.short(hold);
                }
                if let Action::TapDance(list) = other {
                    look.sub = list.get(1).map(|a| self.short(a)).unwrap_or_default();
                }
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
        return wikkey_core::layout::form(id);
    }
    let shape = hardware.unwrap_or("ansi");
    if cfg!(target_os = "macos") {
        wikkey_core::layout::form(&format!("mac-compact-{shape}"))
    } else {
        wikkey_core::layout::form(if shape == "iso" { "pc-tkl-iso" } else { "pc-tkl-ansi" })
    }
}

pub fn flavor_for(profile: &Profile, form: &Form) -> Flavor {
    match profile.settings.flavor.as_str() {
        "mac" => Flavor::Mac,
        "pc" => Flavor::Pc,
        _ => form.flavor,
    }
}

/// A small drawing of a keyboard for list rows: rows of dots, with one in colour.
pub fn draw_miniature(ui: &mut Ui, r: Rect, color: Color, mark: Option<Color>) {
    let t = ui.theme.clone();
    ui.fill(r, 5.0, t.surface);
    ui.border(r, 5.0, ui.px(), t.line);
    let rows = [5, 5, 4];
    let cell = (r.w - 10.0) / 5.0;
    for (j, n) in rows.iter().enumerate() {
        let y = r.y + 6.5 + j as f32 * ((r.h - 13.0) / 2.0);
        for i in 0..*n {
            let w = if j == 2 && i == 1 { cell * 2.0 - 2.0 } else { cell - 2.0 };
            let skip = if j == 2 && i > 1 { cell } else { 0.0 };
            let x = r.x + 5.0 + i as f32 * cell + skip + 1.0;
            let c = if j == 1 && i == 0 { mark.unwrap_or(color) } else { color };
            ui.fill(rect(x, y - 1.5, w, 3.0), 1.2, c);
        }
    }
}
