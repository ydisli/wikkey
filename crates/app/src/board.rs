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
    /// The ring round a selected key, drawn on the plate.
    pub ring: Color,
    /// A metal case: brushed, lighter at the top and darker towards the front.
    pub metal: bool,
}

const fn ink(top: u32, skirt: u32, text: u32, text2: u32) -> CapInk {
    CapInk { top: rgb(top), skirt: rgb(skirt), text: rgb(text), text2: rgb(text2) }
}

/// The outline round a selected key: brass, in every set.
const BRASS: Color = rgb(0xD8A441);

pub const SETS: [CapSet; 6] = [
    CapSet {
        id: "night",
        name: "Night and aluminium",
        alpha: ink(0x2B2C2F, 0x151618, 0xF6F4EE, 0xC4C1B9),
        modifier: ink(0x343538, 0x1B1C1E, 0xF6F4EE, 0xC4C1B9),
        case: rgb(0x6E6962),
        plate: rgb(0x070708),
        ring: BRASS,
        metal: true,
    },
    CapSet {
        id: "bone",
        name: "Bone and slate",
        alpha: ink(0xE9E4D8, 0xC4BDAD, 0x1F1E1B, 0x5F5A4F),
        modifier: ink(0xB9B6AB, 0x918E83, 0x1A1917, 0x47453F),
        case: rgb(0x2E2F31),
        plate: rgb(0x1C1D1F),
        ring: BRASS,
        metal: false,
    },
    CapSet {
        id: "graphite",
        name: "Graphite",
        alpha: ink(0x3C3D40, 0x28292B, 0xF1EEE6, 0xB7B4AC),
        modifier: ink(0x2B2C2E, 0x1C1D1E, 0xF1EEE6, 0xABA8A0),
        case: rgb(0x161718),
        plate: rgb(0x0C0C0D),
        ring: BRASS,
        metal: false,
    },
    CapSet {
        id: "porcelain",
        name: "Porcelain and aluminium",
        alpha: ink(0xF3F2EE, 0xCFCDC6, 0x26272A, 0x64656A),
        modifier: ink(0xD6D6D2, 0xAEAEA9, 0x232427, 0x55565A),
        case: rgb(0xC6C8CA),
        plate: rgb(0x6C6F73),
        ring: BRASS,
        metal: false,
    },
    CapSet {
        id: "olive",
        name: "Olive and clay",
        alpha: ink(0xD9D0BA, 0xB3A88E, 0x211F1A, 0x5A5344),
        modifier: ink(0x485040, 0x333A2D, 0xF3F0E6, 0xCDCFC0),
        case: rgb(0x33362F),
        plate: rgb(0x1E201B),
        ring: BRASS,
        metal: false,
    },
    CapSet {
        id: "indigo",
        name: "Indigo and paper",
        alpha: ink(0xEDEAE3, 0xC9C4B8, 0x1B1E25, 0x575A65),
        modifier: ink(0x2C4064, 0x1D2B46, 0xF3F1EB, 0xB9C1D1),
        case: rgb(0x20242C),
        plate: rgb(0x111318),
        ring: BRASS,
        metal: false,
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

/// Draws the body of a keycap and returns its top face (of the main piece). The cap is
/// a skirt, the footprint seen from slightly above and in front, and a top face inset
/// from it: a little at the back, more at the sides, most at the front.
fn cap_body(ui: &mut Ui, r: Rect, extra: Option<Rect>, unit: f32, look: &Look) -> Rect {
    let t = ui.theme.clone();
    let set = set();
    let px = ui.px();
    let r = snap_rect(ui, r);
    let extra = extra.map(|q| snap_rect(ui, q));
    let pieces: Vec<Rect> = std::iter::once(r).chain(extra).collect();
    let (y0, y1) = pieces.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q.y), b.max(q.bottom())));
    let skirt_r = (unit * 0.12).max(1.5);
    let face_r = (unit * 0.10).max(1.0);
    let plate = set.plate;
    // Faint caps recede into the plate they stand on.
    let soft = |c: Color| if look.faint { plate.mix(c, 0.5) } else { c };

    if look.selected {
        let (gap, ring) = (snap(ui, 1.0), snap(ui, 2.0));
        for q in &pieces {
            ui.fill(q.inset(-(gap + ring)), skirt_r + gap + ring, set.ring);
        }
        for q in &pieces {
            ui.fill(q.inset(-gap), skirt_r + gap, plate);
        }
    }

    if look.socket {
        // A pulled cap: an empty well in the plate, the switch housing, its opening and
        // the stem standing in it, cross-shaped on top.
        let fade = if look.faint { 0.5 } else { 1.0 };
        for q in &pieces {
            ui.fill(*q, skirt_r, plate.mix(BLACK, 0.45).fade(fade));
        }
        for q in &pieces {
            // The far wall of the well is in shade: the floor starts a little lower.
            ui.fill(rect(q.x, q.y + snap(ui, unit * 0.03), q.w, q.h - snap(ui, unit * 0.03)), skirt_r, plate.mix(BLACK, 0.18).fade(fade));
        }
        let c = r.center();
        let s = snap(ui, (unit * 0.62).min(r.h * 0.66).min(r.w * 0.66));
        let housing = snap_rect(ui, rect(c.x - s / 2.0, c.y - s / 2.0, s, s));
        ui.fill(housing, s * 0.1, plate.mix(WHITE, 0.24).fade(fade));
        ui.fill(rect(housing.x, housing.y + px, housing.w, housing.h - px), s * 0.1, plate.mix(WHITE, 0.13).fade(fade));
        let opening = snap_rect(ui, housing.inset(s * 0.15));
        ui.fill(opening, s * 0.05, plate.mix(BLACK, 0.5).fade(fade));
        let b = snap(ui, s * 0.48);
        let base = snap_rect(ui, rect(c.x - b / 2.0, c.y - b / 2.0, b, b));
        ui.fill(base, b * 0.18, rgb(0x1A1615).fade(fade));
        let len = b * 0.8;
        let th = snap(ui, (b * 0.27).max(1.0));
        let stem = t.red.mix(rgb(0x5A4A44), 0.3).fade(fade);
        let lit = t.red.mix(WHITE, 0.15).mix(rgb(0x5A4A44), 0.3).fade(fade);
        let bar_h = snap_rect(ui, rect(c.x - len / 2.0, c.y - th / 2.0, len, th));
        let bar_v = snap_rect(ui, rect(c.x - th / 2.0, c.y - len / 2.0, th, len));
        for bar in [bar_h, bar_v] {
            ui.fill(bar, th * 0.15, stem);
        }
        // A sliver of light on the top edges says the bars stand up.
        ui.fill(rect(bar_h.x, bar_h.y, bar_h.w, px), 0.0, lit);
        ui.fill(rect(bar_v.x, bar_v.y, bar_v.w, px), 0.0, lit);
        return housing;
    }

    let ink = if look.modifier { set.modifier } else { set.alpha };
    let side = snap(ui, unit * 0.085);
    let back = snap(ui, unit * 0.04);
    let front = snap(ui, unit * 0.15).max(px * 2.0);
    let dip = if look.pressed { snap(ui, unit * 0.06).min(front - px) } else { 0.0 };
    let top = if look.pressed { ink.top.mix(ink.skirt, 0.5) } else { ink.top };

    // The thin dark line where the skirt meets the plate. Only its lowest rows show, so
    // only they are drawn.
    for q in &pieces {
        ui.push_clip(rect(q.x, q.bottom() - skirt_r, q.w, skirt_r + px * 2.0));
        ui.fill(q.offset(0.0, px), skirt_r, soft(plate.mix(BLACK, 0.55)));
        ui.pop_clip();
    }
    // The skirt: the sides catch a little more light than the front.
    let side_c = soft(ink.skirt.mix(ink.top, 0.38));
    let front_c = soft(ink.skirt);
    for q in &pieces {
        ui.fill_blend(*q, skirt_r, side_c, front_c, y0, y1);
    }
    let faces: Vec<Rect> = pieces.iter().map(|q| rect(q.x + side, q.y + back + dip, q.w - side * 2.0, q.h - back - front)).collect();
    // A one-pixel highlight along the top edge, then the face, shaded as if dished.
    // A pressed cap sinks out of the light: no highlight on its edge.
    let shine = if look.pressed { soft(top) } else { soft(top.mix(WHITE, if ink.top.r as u32 + ink.top.g as u32 + ink.top.b as u32 > 384 { 0.55 } else { 0.16 })) };
    for f in &faces {
        ui.push_clip(rect(f.x, f.y, f.w, face_r + px * 2.0));
        ui.fill(*f, face_r, shine);
        ui.pop_clip();
    }
    let (f0, f1) = (y0 + back + dip, y1 - front + dip);
    for f in &faces {
        let dark = (ink.top.r as u32 + ink.top.g as u32 + ink.top.b as u32) < 384;
        let (lift, sink) = if dark { (0.07, 0.10) } else { (0.045, 0.035) };
        ui.fill_blend(rect(f.x, f.y + px, f.w, f.h - px), face_r, soft(top.mix(WHITE, lift)), soft(top.mix(BLACK, sink)), f0, f1);
    }
    faces[0]
}

/// Draws one keycap in the rectangle `r` (and `extra`, for L-shaped Enter keys).
pub fn draw_cap(ui: &mut Ui, r: Rect, extra: Option<Rect>, unit: f32, look: &Look) {
    let face = cap_body(ui, r, extra, unit, look);
    if look.socket {
        return;
    }
    let set = set();
    let ink = if look.modifier { set.modifier } else { set.alpha };
    let soft = |c: Color| if look.faint { set.plate.mix(c, 0.5) } else { c };
    let text = soft(ink.text);
    let text2 = soft(ink.text2);
    let pad = (unit * 0.085).max(1.5);
    let inner = face.inset_xy(pad, pad * 0.75);
    let has_corner = !look.corner.is_empty();
    if has_corner {
        let mut size = (unit * 0.12).clamp(4.5, 9.0);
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
    let before = ui.legend_weight;
    if set.metal {
        ui.legend_weight = 1.3;
    }
    let single = look.main.chars().count() <= 1;
    // Large, bright legends: they are what the keyboard is read by.
    let mut size = if single { unit * 0.31 } else { unit * 0.205 };
    size = size.clamp(5.0, 28.0);
    // Shrink long legends until they fit the cap.
    let (size, w) = fit_legend(ui, &look.main, size, inner.w);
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
        let mut s = (unit * 0.12).clamp(4.5, 9.0);
        let sw = ui.legend_width(&look.sub, s);
        if sw > inner.w {
            s = (s * inner.w / sw).max(4.0);
        }
        let line = rect(face.x, face.bottom() - unit * 0.25, face.w, unit * 0.2);
        ui.legend(line, &look.sub, s, text2, Align::Center);
    }
    ui.pop_clip();
    ui.legend_weight = before;
    if let Some(mark) = look.mark {
        let d = (unit * 0.05).clamp(1.8, 3.6);
        let mark = if look.faint { set.plate.mix(mark, 0.6) } else { mark };
        ui.dot(pt(face.right() - pad - d * 0.2, face.y + pad * 0.8 + d * 0.6), d, mark);
    }
}

/// The largest size up to `size` at which a legend fits `room`. Type is set at whole
/// point sizes, so its width does not shrink in proportion: a few steps make sure.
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

/// A cap standing alone on paper: a thin contact shadow keeps it from floating.
pub fn lone_cap(ui: &mut Ui, r: Rect, unit: f32, look: &Look) {
    let a = if ui.theme.dark { 120 } else { 60 };
    ui.shadow(r.offset(0.0, unit * 0.04).inset_xy(unit * 0.03, 0.0), unit * 0.12, (unit * 0.1).max(1.5), BLACK.alpha(a), Some(r.inset(unit * 0.15)));
    draw_cap(ui, r, None, unit, look);
}

/// A small cap with one legend, sized for list rows and buttons.
pub fn small_cap(ui: &mut Ui, r: Rect, legend: &str, modifier: bool) {
    let look = Look { modifier, ..Look::default() };
    let unit = r.h;
    let a = if ui.theme.dark { 120 } else { 60 };
    ui.shadow(r.offset(0.0, 0.8).inset_xy(0.6, 0.0), unit * 0.14, 1.6, BLACK.alpha(a), Some(r.inset(unit * 0.2)));
    let face = cap_body(ui, r, None, unit, &look);
    let ink = if modifier { set().modifier } else { set().alpha };
    let single = legend.chars().count() <= 1;
    let mut size = if single { r.h * 0.34 } else { r.h * 0.25 };
    size = fit_legend(ui, legend, size, face.w - 4.0).0;
    let before = ui.legend_weight;
    if set().metal {
        ui.legend_weight = 1.25;
    }
    ui.legend(face, legend, size.max(4.0), ink.text, Align::Center);
    ui.legend_weight = before;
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
pub const CASE_LIP: f32 = 0.10;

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

/// The case and the recessed plate the caps stand in.
fn draw_case(ui: &mut Ui, p: Placement, form: &Form, frame: Frame, area: Rect) {
    let set = set();
    let u = p.unit;
    let px = ui.px();
    let case = if frame == Frame::Fill { area } else { snap_rect(ui, case_rect(p, form)) };
    let rad = if frame == Frame::Fill { 0.0 } else { u * 0.22 };
    let lip = if frame == Frame::Fill { 0.0 } else { snap(ui, u * CASE_LIP) };
    if frame != Frame::Fill {
        let (strength, fall) = match (frame, ui.theme.dark) {
            (Frame::Case, true) => (120, 0.45),
            (Frame::Case, false) => (46, 0.45),
            (_, true) => (80, 0.25),
            (_, false) => (28, 0.25),
        };
        ui.shadow(case.offset(0.0, u * fall * 0.27).inset_xy(u * 0.05, 0.0), rad, u * fall, BLACK.alpha(strength), Some(case.inset(rad * 0.3 + px)));
        if ui.theme.dark {
            // On a dark desk the rim of the case catches the light, so its outline reads.
            ui.fill(case.inset(-px), rad + px, set.case.mix(WHITE, if set.metal { 0.26 } else { 0.16 }));
        }
        // The front lip, and the lit rim along the top: only the bands that show.
        ui.push_clip(rect(case.x, case.bottom() - lip - rad - px, case.w, lip + rad + px));
        ui.fill(case, rad, set.case.mix(BLACK, if set.metal { 0.56 } else { 0.38 }));
        ui.pop_clip();
        ui.push_clip(rect(case.x, case.y, case.w, rad + px * 2.0));
        ui.fill(rect(case.x, case.y, case.w, case.h - lip), rad, set.case.mix(WHITE, if set.metal { 0.45 } else { 0.2 }));
        ui.pop_clip();
    }
    let body = rect(case.x, case.y + if frame != Frame::Fill { px } else { 0.0 }, case.w, case.h - lip - if frame != Frame::Fill { px } else { 0.0 });
    // The plate sits a little below the rim: its far wall is in shade, its near wall lit.
    let well = snap_rect(ui, rect(p.x - u * 0.07, p.y - u * 0.07, form.width * u + u * 0.14, form.height * u + u * 0.14));
    let wr = u * 0.07;
    // The body is drawn only round the plate, which covers the rest.
    let inner = well.inset(wr + px);
    for band in [
        rect(case.x, case.y, case.w, inner.y - case.y),
        rect(case.x, inner.bottom(), case.w, case.bottom() - inner.bottom()),
        rect(case.x, inner.y, inner.x - case.x, inner.h),
        rect(inner.right(), inner.y, case.right() - inner.right(), inner.h),
    ] {
        ui.push_clip(band);
        // Metal is brushed: much lighter under the top bevel than at the front.
        let (hi, lo) = if set.metal { (0.24, 0.36) } else { (0.05, 0.05) };
        ui.fill_blend(body, rad, set.case.mix(WHITE, hi), set.case.mix(BLACK, lo), body.y, body.bottom());
        ui.pop_clip();
    }
    ui.push_clip(rect(well.x, well.bottom() - wr - px * 2.0, well.w, wr + px * 2.0));
    ui.fill(well, wr, set.case.mix(WHITE, if set.metal { 0.14 } else { 0.09 }));
    ui.pop_clip();
    ui.push_clip(rect(well.x, well.y, well.w, wr + px * 3.0));
    ui.fill(rect(well.x, well.y, well.w, well.h - px), wr, set.plate.mix(BLACK, 0.4));
    ui.pop_clip();
    ui.fill(rect(well.x, well.y + px * 2.0, well.w, well.h - px * 3.0), wr, set.plate);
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
                // One label per cap. A key that now types another key or a shortcut shows
                // what it types; anything with more to it keeps its own name. The mark says
                // it is changed and the key panel says how.
                look.main = match other {
                    Action::Key(_) | Action::Chord(_) => self.short(other),
                    _ => printed,
                };
                look.mark = mark_for(other, self.theme);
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
    ui.fill(case, u * 0.35, set.case.mix(BLACK, 0.35));
    ui.fill(rect(case.x, case.y, case.w, case.h - px), u * 0.35, set.case);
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
        let color = marks.iter().find(|m| m.0 == cap.key).map(|m| ink.top.mix(m.1, 0.8)).unwrap_or(ink.top);
        for (x, y, cw, chh) in std::iter::once((cap.x, cap.y, cap.w, cap.h)).chain(cap.extra) {
            let x0 = edge(ox + x * u);
            let y0 = edge(oy + y * u);
            let x1 = edge(ox + (x + cw) * u) - px;
            let y1 = edge(oy + (y + chh) * u) - px;
            ui.fill(rect(x0, y0, (x1 - x0).max(px), (y1 - y0).max(px)), 0.0, color);
        }
    }
}
