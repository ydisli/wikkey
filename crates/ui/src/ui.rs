//! The interface layer: an immediate-mode context. Each frame the app describes its whole
//! window with plain function calls; the context keeps the little state that must outlive a
//! frame (focus, scroll positions, the text being edited, animations).

use crate::canvas::{pt, rect, rgb, Color, Pixmap, Point, Rect};
use crate::legend::{self, Icon};
use std::collections::HashMap;
use std::rc::Rc;
use wikkey_core::Key;

pub type WindowId = u32;

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Id(pub u64);

impl Id {
    pub const NONE: Id = Id(0);
    pub fn new(name: &str) -> Id {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in name.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        Id(h | 1)
    }
    pub fn with(self, n: u64) -> Id {
        Id((self.0 ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0x0100_0000_01b3) | 1)
    }
}

/// Keycap legend sizes are the height of a capital letter; the system typeface is set
/// by its point size, of which a capital is about seven tenths.
pub const LEGEND_TO_POINTS: f32 = 1.4;

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Weight {
    Regular,
    Medium,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// System text, provided by the platform shell.
pub trait TextSystem {
    /// Width of the text in points.
    fn measure(&self, text: &str, size: f32, weight: Weight) -> f32;
    /// Called before and after a batch of `draw` calls on one pixmap.
    fn begin(&self, pixmap: &mut Pixmap, scale: f32);
    fn draw(&self, text: &str, x: f32, baseline: f32, size: f32, weight: Weight, color: Color, clip: Rect);
    fn end(&self);
}

#[derive(Clone)]
pub struct Theme {
    pub dark: bool,
    pub window: Color,
    pub panel: Color,
    pub surface: Color,
    pub line: Color,
    pub text: Color,
    pub text2: Color,
    pub text3: Color,
    pub select: Color,
    pub hover: Color,
    /// Ink for primary buttons and the text cursor.
    pub ink: Color,
    pub ink_text: Color,
    /// Small marks only: Prussian blue, verdigris, vermilion, ochre, madder.
    pub blue: Color,
    pub green: Color,
    pub red: Color,
    pub ochre: Color,
    pub madder: Color,
    /// The accent, a metal: outlines of what is chosen, small dots and the app's mark.
    pub brass: Color,
}

impl Theme {
    /// The app's one look: near-black window, dark panels, warm light text.
    pub fn dark() -> Theme {
        Theme {
            dark: true,
            window: rgb(0x121315),
            panel: rgb(0x1A1B1E),
            surface: rgb(0x242529),
            line: rgb(0x2E2F34),
            text: rgb(0xF2F0EA),
            text2: rgb(0xA9A7A1),
            text3: rgb(0x8C8A84),
            select: rgb(0x393A40),
            hover: rgb(0x2D2E33),
            ink: rgb(0xECE9E2),
            ink_text: rgb(0x16171A),
            blue: rgb(0x7EA2D0),
            green: rgb(0x5FB3A0),
            red: rgb(0xE0694F),
            ochre: rgb(0xD2A650),
            madder: rgb(0xC06A7C),
            brass: rgb(0xD8A441),
        }
    }
}

#[derive(Clone, Debug)]
pub struct KeyPress {
    pub key: Option<Key>,
    pub down: bool,
    pub repeat: bool,
    /// Modifier keys held, as `Mods` key bits (left control = 1 … fn = 0x1000).
    pub mods: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditCommand {
    Cut,
    Copy,
    Paste(String),
    SelectAll,
}

#[derive(Default, Clone)]
pub struct Input {
    pub mouse: Point,
    pub mouse_in: bool,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub clicks: u8,
    pub right_pressed: bool,
    pub scroll: Point,
    pub keys: Vec<KeyPress>,
    pub text: String,
    pub commands: Vec<EditCommand>,
    pub mods: u16,
}

impl Input {
    /// Forgets the events of the frame but keeps where the mouse is and what is held.
    pub fn settle(&mut self) {
        self.pressed = false;
        self.released = false;
        self.right_pressed = false;
        self.clicks = 0;
        self.scroll = Point::default();
        self.keys.clear();
        self.text.clear();
        self.commands.clear();
    }
    pub fn has_events(&self) -> bool {
        self.pressed
            || self.released
            || self.right_pressed
            || self.scroll != Point::default()
            || !self.keys.is_empty()
            || !self.text.is_empty()
            || !self.commands.is_empty()
    }
    pub fn key_down(&self, key: Key) -> bool {
        self.keys.iter().any(|k| k.down && k.key == Some(key))
    }
}

enum Cmd {
    Rect(Rect, f32, Color),
    Blend(Rect, f32, Color, Color, f32, f32),
    Shadow(Rect, f32, f32, Color, Option<Rect>),
    Border(Rect, f32, f32, Color),
    Line(Vec<Point>, f32, Color),
    Convex(Vec<Point>, Color),
    Text(String, f32, f32, f32, Weight, Color),
    Legend(String, f32, f32, f32, f32, Color),
    Icon(Icon, f32, f32, f32, f32, Color),
    Clip(Rect),
}

#[derive(Copy, Clone, Default, Debug)]
pub struct Response {
    pub hovered: bool,
    pub held: bool,
    pub pressed: bool,
    pub clicked: bool,
    pub double_clicked: bool,
    pub right_clicked: bool,
}

#[derive(Copy, Clone, Default, Debug)]
pub struct FieldResponse {
    pub changed: bool,
    pub submitted: bool,
    pub focused: bool,
    pub lost_focus: bool,
}

#[derive(Default)]
struct Edit {
    cursor: usize,
    anchor: usize,
    scroll: f32,
    /// Text of a number field while it is being typed.
    buffer: String,
    owner: Id,
}

#[derive(Copy, Clone)]
struct Popup {
    id: Id,
    rect: Rect,
    opened: u64,
}

pub struct Ui {
    pub theme: Theme,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub input: Input,
    pub time: f64,
    pub dt: f32,
    /// The app wants raw key presses (the tester, recording a shortcut): the shell stops
    /// turning keys into text and menu shortcuts while this is set.
    pub capture_keys: bool,
    /// How much heavier than regular keycap lettering is drawn: light ink on dark caps
    /// needs a firmer stroke to read as bright.
    pub legend_weight: f32,
    pub clipboard_out: Option<String>,
    text: Rc<dyn TextSystem>,
    layers: Vec<Vec<Cmd>>,
    layer: usize,
    clip: Rect,
    clips: Vec<Rect>,
    active: Id,
    focus: Id,
    focus_before: Id,
    focus_claimed: bool,
    scroll: HashMap<Id, f32>,
    scroll_stack: Vec<(Id, Rect, f32, f32)>,
    anims: HashMap<Id, f32>,
    popup: Option<Popup>,
    edit: Edit,
    animating: bool,
    again: bool,
    frame: u64,
    hover_tip: (Id, f64),
}

pub const BODY: f32 = 14.0;
pub const SMALL: f32 = 12.0;
pub const TITLE: f32 = 17.0;

impl Ui {
    pub fn new(text: Rc<dyn TextSystem>) -> Ui {
        Ui {
            theme: Theme::dark(),
            scale: 1.0,
            width: 0.0,
            height: 0.0,
            input: Input::default(),
            time: 0.0,
            dt: 0.0,
            capture_keys: false,
            legend_weight: 1.0,
            clipboard_out: None,
            text,
            layers: vec![Vec::new(), Vec::new(), Vec::new()],
            layer: 0,
            clip: Rect::EVERYTHING,
            clips: Vec::new(),
            active: Id::NONE,
            focus: Id::NONE,
            focus_before: Id::NONE,
            focus_claimed: false,
            scroll: HashMap::new(),
            scroll_stack: Vec::new(),
            anims: HashMap::new(),
            popup: None,
            edit: Edit::default(),
            animating: false,
            again: false,
            frame: 0,
            hover_tip: (Id::NONE, 0.0),
        }
    }

    /// Starts a frame. The app has one dark look, so the system's appearance (`_dark`)
    /// does not change the theme.
    pub fn begin_frame(&mut self, width: f32, height: f32, scale: f32, _dark: bool, time: f64) {
        self.dt = ((time - self.time) as f32).clamp(0.0, 0.1);
        self.time = time;
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.frame += 1;
        for l in &mut self.layers {
            l.clear();
        }
        self.layer = 0;
        self.clip = rect(0.0, 0.0, width, height);
        self.clips.clear();
        self.scroll_stack.clear();
        self.animating = false;
        self.again = false;
        self.focus_claimed = false;
        self.focus_before = self.focus;
        self.capture_keys = false;
    }

    /// Returns true when the frame should be run again before it is shown.
    pub fn end_frame(&mut self) -> bool {
        if self.input.pressed && !self.focus_claimed {
            self.focus = Id::NONE;
        }
        if let Some(p) = self.popup {
            let outside = self.input.pressed && !p.rect.contains(self.input.mouse) && p.opened != self.frame;
            if outside || self.input.key_down(Key::ESCAPE) {
                self.popup = None;
                self.again = true;
            }
        }
        if !self.input.down && !self.input.released {
            self.active = Id::NONE;
        }
        self.again || self.input.has_events()
    }

    pub fn wants_animation(&self) -> bool {
        self.animating
    }
    pub fn request_animation(&mut self) {
        self.animating = true;
    }
    pub fn request_again(&mut self) {
        self.again = true;
    }
    pub fn has_focus(&self) -> bool {
        self.focus != Id::NONE
    }
    pub fn focused(&self, id: Id) -> bool {
        self.focus == id
    }
    pub fn set_focus(&mut self, id: Id) {
        self.focus = id;
        self.focus_claimed = true;
    }
    pub fn full(&self) -> Rect {
        rect(0.0, 0.0, self.width, self.height)
    }
    /// One device pixel, in points.
    pub fn px(&self) -> f32 {
        1.0 / self.scale
    }

    /// Moves a value toward its target a little each frame. `speed` is in units per second.
    pub fn animate(&mut self, id: Id, target: f32, speed: f32) -> f32 {
        let v = self.anims.entry(id).or_insert(target);
        let step = speed * self.dt;
        if (*v - target).abs() <= step.max(0.0005) {
            *v = target;
        } else {
            *v += step * (target - *v).signum();
            self.animating = true;
        }
        *v
    }
    /// Sets an animated value at once, without motion.
    pub fn snap(&mut self, id: Id, value: f32) {
        self.anims.insert(id, value);
    }

    // ---- drawing -------------------------------------------------------------------------

    fn push(&mut self, c: Cmd) {
        self.layers[self.layer].push(c);
    }
    pub fn fill(&mut self, r: Rect, radius: f32, c: Color) {
        self.push(Cmd::Rect(r, radius, c));
    }
    /// A rounded rectangle whose colour runs from `top` at `y0` to `bottom` at `y1`.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_blend(&mut self, r: Rect, radius: f32, top: Color, bottom: Color, y0: f32, y1: f32) {
        self.push(Cmd::Blend(r, radius, top, bottom, y0, y1));
    }
    /// A soft shadow of a rounded rectangle, fading out over `soft` points. Nothing is
    /// drawn inside `hole`, the part a solid shape will cover.
    pub fn shadow(&mut self, r: Rect, radius: f32, soft: f32, c: Color, hole: Option<Rect>) {
        self.push(Cmd::Shadow(r, radius, soft, c, hole));
    }
    pub fn border(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        self.push(Cmd::Border(r, radius, width, c));
    }
    pub fn line(&mut self, a: Point, b: Point, width: f32, c: Color) {
        self.push(Cmd::Line(vec![a, b], width, c));
    }
    pub fn polyline(&mut self, pts: Vec<Point>, width: f32, c: Color) {
        self.push(Cmd::Line(pts, width, c));
    }
    pub fn convex(&mut self, pts: Vec<Point>, c: Color) {
        self.push(Cmd::Convex(pts, c));
    }
    pub fn dot(&mut self, center: Point, radius: f32, c: Color) {
        self.fill(rect(center.x - radius, center.y - radius, radius * 2.0, radius * 2.0), radius, c);
    }
    /// A one-pixel horizontal rule.
    pub fn hrule(&mut self, x: f32, y: f32, w: f32, c: Color) {
        let px = self.px();
        self.fill(rect(x, (y * self.scale).round() / self.scale, w, px), 0.0, c);
    }
    pub fn vrule(&mut self, x: f32, y: f32, h: f32, c: Color) {
        let px = self.px();
        self.fill(rect((x * self.scale).round() / self.scale, y, px, h), 0.0, c);
    }
    pub fn icon(&mut self, icon: Icon, center: Point, size: f32, c: Color) {
        let weight = if size <= 14.0 { 0.1 } else { 0.085 };
        self.push(Cmd::Icon(icon, center.x - size / 2.0, center.y - size / 2.0, size, weight, c));
    }

    pub fn text_width(&self, text: &str, size: f32, weight: Weight) -> f32 {
        self.text.measure(text, size, weight)
    }

    /// Text on one line, centred vertically in the rectangle, cut with an ellipsis if it
    /// does not fit. Returns the width drawn.
    pub fn label(&mut self, r: Rect, text: &str, size: f32, weight: Weight, color: Color, align: Align) -> f32 {
        if text.is_empty() || r.w <= 0.0 {
            return 0.0;
        }
        let mut shown = text;
        let cut: String;
        let mut w = self.text.measure(text, size, weight);
        if w > r.w + 0.5 {
            let chars: Vec<char> = text.chars().collect();
            let (mut lo, mut hi) = (0usize, chars.len());
            while lo < hi {
                let mid = (lo + hi).div_ceil(2);
                let candidate: String = chars[..mid].iter().collect::<String>() + "\u{2026}";
                if self.text.measure(&candidate, size, weight) <= r.w {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            cut = chars[..lo].iter().collect::<String>().trim_end().to_string() + "\u{2026}";
            w = self.text.measure(&cut, size, weight);
            shown = &cut;
        }
        let x = match align {
            Align::Left => r.x,
            Align::Center => r.x + (r.w - w) / 2.0,
            Align::Right => r.right() - w,
        };
        let baseline = r.y + r.h / 2.0 + size * 0.355;
        let owned = shown.to_string();
        self.push(Cmd::Text(owned, x, baseline, size, weight, color));
        w
    }

    /// Text wrapped to the width of the rectangle. Returns the height used.
    pub fn paragraph(&mut self, r: Rect, text: &str, size: f32, color: Color) -> f32 {
        let line_h = (size * 1.45).round();
        let mut y = r.y;
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && self.text.measure(&trial, size, Weight::Regular) > r.w {
                    self.label(rect(r.x, y, r.w, line_h), &line.clone(), size, Weight::Regular, color, Align::Left);
                    y += line_h;
                    line = word.to_string();
                } else {
                    line = trial;
                }
            }
            self.label(rect(r.x, y, r.w, line_h), &line, size, Weight::Regular, color, Align::Left);
            y += line_h;
        }
        y - r.y
    }

    /// Keycap lettering, capitals `size` points tall. Falls back to system text for
    /// characters the lettering does not have, so no script is left out.
    /// Keycap lettering. Words, letters and digits are set in the system typeface, like
    /// the print on a real keycap, so every language's letters look alike. Only symbols
    /// with no letter in them (arrows, media keys) use the drawn keycap symbols.
    pub fn legend(&mut self, r: Rect, text: &str, size: f32, color: Color, align: Align) {
        if text.is_empty() {
            return;
        }
        if Self::drawn_symbol(text) {
            let w = legend::width(text, size);
            let x = match align {
                Align::Left => r.x,
                Align::Center => r.x + (r.w - w) / 2.0,
                Align::Right => r.right() - w,
            };
            let weight = legend::REGULAR * self.legend_weight * (1.0 + ((13.0 - size) / 13.0).clamp(0.0, 0.4));
            self.push(Cmd::Legend(text.to_string(), x, r.y + r.h / 2.0 + size / 2.0, size, weight, color));
        } else {
            self.label(r, text, size * LEGEND_TO_POINTS, Weight::Medium, color, align);
        }
    }
    pub fn legend_width(&self, text: &str, size: f32) -> f32 {
        if Self::drawn_symbol(text) {
            legend::width(text, size)
        } else {
            self.text.measure(text, size * LEGEND_TO_POINTS, Weight::Medium)
        }
    }
    fn drawn_symbol(text: &str) -> bool {
        !text.is_ascii() && !text.chars().any(char::is_alphanumeric) && legend::covers(text)
    }

    pub fn push_clip(&mut self, r: Rect) {
        self.clips.push(self.clip);
        self.clip = self.clip.intersect(r);
        self.push(Cmd::Clip(self.clip));
    }
    pub fn pop_clip(&mut self) {
        self.clip = self.clips.pop().unwrap_or(self.full());
        self.push(Cmd::Clip(self.clip));
    }

    pub fn render(&mut self, p: &mut Pixmap) {
        let s = self.scale;
        let text = self.text.clone();
        text.begin(p, s);
        let full = rect(0.0, 0.0, p.w as f32, p.h as f32);
        for layer in &self.layers {
            let mut clip_pt = self.full();
            let mut clip = full;
            for cmd in layer {
                match cmd {
                    Cmd::Rect(r, radius, c) => p.fill_rect(r.scale(s), radius * s, *c, clip),
                    Cmd::Blend(r, radius, top, bottom, y0, y1) => p.fill_rect_blend(r.scale(s), radius * s, *top, *bottom, y0 * s, y1 * s, clip),
                    Cmd::Shadow(r, radius, soft, c, hole) => p.shadow_rect(r.scale(s), radius * s, soft * s, *c, hole.map(|h| h.scale(s)), clip),
                    Cmd::Border(r, radius, w, c) => p.stroke_rect(r.scale(s), radius * s, w * s, *c, clip),
                    Cmd::Line(pts, w, c) => {
                        let px: Vec<Point> = pts.iter().map(|q| pt(q.x * s, q.y * s)).collect();
                        p.polyline(&px, w * s, *c, clip);
                    }
                    Cmd::Convex(pts, c) => {
                        let px: Vec<Point> = pts.iter().map(|q| pt(q.x * s, q.y * s)).collect();
                        p.convex(&px, *c, clip);
                    }
                    Cmd::Text(t, x, baseline, size, weight, c) => text.draw(t, *x, *baseline, *size, *weight, *c, clip_pt),
                    Cmd::Legend(t, x, baseline, size, weight, c) => {
                        legend::draw(p, t, x * s, baseline * s, size * s, *weight, *c, clip)
                    }
                    Cmd::Icon(icon, x, y, size, weight, c) => {
                        legend::draw_icon(p, *icon, x * s, y * s, size * s, *weight, *c, clip)
                    }
                    Cmd::Clip(r) => {
                        clip_pt = *r;
                        clip = r.scale(s).intersect(full);
                    }
                }
            }
        }
        text.end();
    }

    // ---- interaction ---------------------------------------------------------------------

    fn accepts_mouse(&self) -> bool {
        self.popup.is_none() || self.layer >= 1
    }

    pub fn hovering(&self, r: Rect) -> bool {
        self.input.mouse_in && self.accepts_mouse() && r.contains(self.input.mouse) && self.clip.contains(self.input.mouse)
    }

    pub fn interact(&mut self, id: Id, r: Rect) -> Response {
        let inside = self.hovering(r);
        let mut out = Response::default();
        out.hovered = inside && (self.active == Id::NONE || self.active == id);
        if out.hovered && self.input.pressed {
            self.active = id;
            out.pressed = true;
            out.double_clicked = self.input.clicks >= 2;
        }
        if out.hovered && self.input.right_pressed {
            out.right_clicked = true;
        }
        if self.active == id {
            out.held = true;
            if self.input.released {
                out.clicked = inside;
                out.held = false;
                self.active = Id::NONE;
            }
        }
        out
    }

    /// A tip shown after the pointer rests on something.
    pub fn tooltip(&mut self, id: Id, r: Rect, text: &str) {
        if !self.hovering(r) || self.input.down {
            if self.hover_tip.0 == id {
                self.hover_tip = (Id::NONE, 0.0);
            }
            return;
        }
        if self.hover_tip.0 != id {
            self.hover_tip = (id, self.time);
        }
        if self.time - self.hover_tip.1 < 0.7 {
            self.animating = true;
            return;
        }
        let w = self.text.measure(text, SMALL, Weight::Regular) + 16.0;
        let mut x = (r.x + r.w / 2.0 - w / 2.0).max(6.0);
        if x + w > self.width - 6.0 {
            x = self.width - 6.0 - w;
        }
        let y = if r.bottom() + 30.0 < self.height { r.bottom() + 6.0 } else { r.y - 28.0 };
        let tip = rect(x, y, w, 22.0);
        let (layer, clip) = (self.layer, self.clip);
        self.layer = 2;
        self.clip = self.full();
        self.push(Cmd::Clip(self.clip));
        self.fill(tip, 5.0, self.theme.ink);
        self.label(tip, text, SMALL, Weight::Regular, self.theme.ink_text, Align::Center);
        self.layer = layer;
        self.clip = clip;
    }

    // ---- widgets -------------------------------------------------------------------------

    pub fn button(&mut self, id: Id, r: Rect, label: &str, primary: bool) -> bool {
        let res = self.interact(id, r);
        let t = self.theme.clone();
        if primary {
            let bg = if res.held { t.ink.mix(t.window, 0.25) } else if res.hovered { t.ink.mix(t.window, 0.12) } else { t.ink };
            self.fill(r, 6.0, bg);
            self.label(r.inset_xy(10.0, 0.0), label, BODY, Weight::Medium, t.ink_text, Align::Center);
        } else {
            let bg = if res.held { t.select } else if res.hovered { t.hover } else { t.surface };
            self.fill(r, 6.0, bg);
            self.border(r, 6.0, self.px(), t.line);
            self.label(r.inset_xy(10.0, 0.0), label, BODY, Weight::Regular, t.text, Align::Center);
        }
        res.clicked
    }

    /// A button with an icon and optionally a label after it.
    pub fn tool_button(&mut self, id: Id, r: Rect, icon: Icon, label: &str, on: bool) -> bool {
        let res = self.interact(id, r);
        let t = self.theme.clone();
        let bg = if res.held || on { t.select } else if res.hovered { t.hover } else { Color::CLEAR };
        self.fill(r, 6.0, bg);
        if label.is_empty() {
            self.icon(icon, r.center(), 15.0, t.text2);
        } else {
            self.icon(icon, pt(r.x + 16.0, r.y + r.h / 2.0), 14.0, t.text2);
            self.label(rect(r.x + 30.0, r.y, r.w - 36.0, r.h), label, BODY, Weight::Regular, t.text, Align::Left);
        }
        res.clicked
    }

    pub fn toggle(&mut self, id: Id, r: Rect, value: &mut bool) -> bool {
        let track = rect(r.x, r.y + (r.h - 18.0) / 2.0, 32.0, 18.0);
        let res = self.interact(id, track.inset(-4.0));
        if res.clicked {
            *value = !*value;
        }
        let t = self.theme.clone();
        let k = self.animate(id, if *value { 1.0 } else { 0.0 }, 9.0);
        // Off, the track is still plain to see against any panel.
        self.fill(track, 9.0, t.select.mix(t.text3, 0.3).mix(t.green, k));
        let knob = rect(track.x + 2.0 + 14.0 * k, track.y + 2.0, 14.0, 14.0);
        self.fill(knob, 7.0, if t.dark { rgb(0xF2EFE8) } else { rgb(0xFFFFFF) });
        res.clicked
    }

    pub fn checkbox(&mut self, id: Id, r: Rect, label: &str, value: &mut bool) -> bool {
        let res = self.interact(id, r);
        if res.clicked {
            *value = !*value;
        }
        let t = self.theme.clone();
        let b = rect(r.x, r.y + (r.h - 16.0) / 2.0, 16.0, 16.0);
        self.fill(b, 4.0, if *value { t.ink } else { t.surface });
        if !*value {
            self.border(b, 4.0, self.px(), t.line.mix(t.text3, if res.hovered { 0.6 } else { 0.2 }));
        } else {
            self.icon(Icon::Check, b.center(), 11.0, t.ink_text);
        }
        self.label(rect(r.x + 24.0, r.y, r.w - 24.0, r.h), label, BODY, Weight::Regular, t.text, Align::Left);
        res.clicked
    }

    /// A row of mutually exclusive choices. Returns true when the choice changed.
    pub fn segmented(&mut self, id: Id, r: Rect, labels: &[&str], value: &mut usize) -> bool {
        let t = self.theme.clone();
        self.fill(r, 7.0, t.window);
        self.border(r, 7.0, self.px(), t.line);
        let w = r.w / labels.len().max(1) as f32;
        let mut changed = false;
        let target = r.x + w * (*value as f32);
        let x = self.animate(id.with(999), target, 1400.0);
        self.fill(rect(x + 2.0, r.y + 2.0, w - 4.0, r.h - 4.0), 5.0, t.select);
        for (i, label) in labels.iter().enumerate() {
            let cell = rect(r.x + w * i as f32, r.y, w, r.h);
            if self.interact(id.with(i as u64), cell).pressed && *value != i {
                *value = i;
                changed = true;
            }
            let weight = if *value == i { Weight::Medium } else { Weight::Regular };
            let color = if *value == i { t.text } else { t.text2 };
            self.label(cell.inset_xy(6.0, 0.0), label, BODY, weight, color, Align::Center);
        }
        changed
    }

    fn field_frame(&mut self, r: Rect, focused: bool, hovered: bool) {
        let t = self.theme.clone();
        self.fill(r, 6.0, t.surface);
        if focused {
            self.border(r, 6.0, 1.5, t.text2);
        } else {
            self.border(r, 6.0, self.px(), if hovered { t.text3 } else { t.line });
        }
    }

    pub fn text_field(&mut self, id: Id, r: Rect, value: &mut String, placeholder: &str) -> FieldResponse {
        let mut out = FieldResponse::default();
        let res = self.interact(id, r);
        let pad = 8.0;
        let inner = r.inset_xy(pad, 0.0);
        let mut chars: Vec<char> = value.chars().collect();
        let measure = |ui: &Ui, n: usize| -> f32 {
            let s: String = chars[..n.min(chars.len())].iter().collect();
            ui.text.measure(&s, BODY, Weight::Regular)
        };
        let index_at = |ui: &Ui, x: f32, scroll: f32| -> usize {
            let target = x - inner.x + scroll;
            let mut best = (0usize, f32::MAX);
            for n in 0..=chars.len() {
                let d = (measure(ui, n) - target).abs();
                if d < best.1 {
                    best = (n, d);
                }
            }
            best.0
        };
        if res.pressed {
            let was = self.focus == id;
            self.focus = id;
            self.focus_claimed = true;
            if !was || self.edit.owner != id {
                self.edit = Edit { owner: id, ..Edit::default() };
            }
            let i = index_at(self, self.input.mouse.x, self.edit.scroll);
            self.edit.cursor = i;
            if self.input.mods & 0x22 == 0 {
                self.edit.anchor = i;
            }
            if res.double_clicked {
                self.edit.anchor = 0;
                self.edit.cursor = chars.len();
            }
        } else if res.held && self.focus == id {
            self.edit.cursor = index_at(self, self.input.mouse.x, self.edit.scroll);
        }
        if self.focus == id && self.active == id {
            self.focus_claimed = true;
        }
        let focused = self.focus == id;
        if focused && self.edit.owner != id {
            self.edit = Edit { owner: id, cursor: chars.len(), anchor: 0, ..Edit::default() };
        }
        if focused {
            self.edit.cursor = self.edit.cursor.min(chars.len());
            self.edit.anchor = self.edit.anchor.min(chars.len());
            let before = chars.clone();
            let (mut cur, mut anc) = (self.edit.cursor, self.edit.anchor);
            let delete_sel = |chars: &mut Vec<char>, cur: &mut usize, anc: &mut usize| -> bool {
                if cur == anc {
                    return false;
                }
                let (a, b) = ((*cur).min(*anc), (*cur).max(*anc));
                chars.drain(a..b);
                *cur = a;
                *anc = a;
                true
            };
            let word_left = |chars: &[char], mut i: usize| {
                while i > 0 && chars[i - 1] == ' ' {
                    i -= 1;
                }
                while i > 0 && chars[i - 1] != ' ' {
                    i -= 1;
                }
                i
            };
            let word_right = |chars: &[char], mut i: usize| {
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
                while i < chars.len() && chars[i] != ' ' {
                    i += 1;
                }
                i
            };
            for k in self.input.keys.clone() {
                if !k.down {
                    continue;
                }
                let Some(key) = k.key else { continue };
                let shift = k.mods & 0x22 != 0;
                let word = k.mods & 0x44 != 0 || (cfg!(windows) && k.mods & 0x11 != 0);
                let line = k.mods & 0x88 != 0 && !cfg!(windows);
                match key.name() {
                    "left" | "right" | "home" | "end" | "up" | "down" => {
                        let to = match key.name() {
                            "left" if line => 0,
                            "right" if line => chars.len(),
                            "left" if word => word_left(&chars, cur),
                            "right" if word => word_right(&chars, cur),
                            "left" if !shift && cur != anc => cur.min(anc),
                            "right" if !shift && cur != anc => cur.max(anc),
                            "left" => cur.saturating_sub(1),
                            "right" => (cur + 1).min(chars.len()),
                            "home" | "up" => 0,
                            _ => chars.len(),
                        };
                        cur = to;
                        if !shift {
                            anc = to;
                        }
                    }
                    "backspace" => {
                        if !delete_sel(&mut chars, &mut cur, &mut anc) && cur > 0 {
                            let from = if line { 0 } else if word { word_left(&chars, cur) } else { cur - 1 };
                            chars.drain(from..cur);
                            cur = from;
                            anc = from;
                        }
                    }
                    "delete" => {
                        if !delete_sel(&mut chars, &mut cur, &mut anc) && cur < chars.len() {
                            chars.remove(cur);
                        }
                    }
                    "enter" | "kp_enter" => out.submitted = true,
                    "escape" | "tab" => {
                        self.focus = Id::NONE;
                    }
                    _ => {}
                }
            }
            for command in self.input.commands.clone() {
                match command {
                    EditCommand::SelectAll => {
                        anc = 0;
                        cur = chars.len();
                    }
                    EditCommand::Copy | EditCommand::Cut => {
                        if cur != anc {
                            let (a, b) = (cur.min(anc), cur.max(anc));
                            self.clipboard_out = Some(chars[a..b].iter().collect());
                            if command == EditCommand::Cut {
                                delete_sel(&mut chars, &mut cur, &mut anc);
                            }
                        }
                    }
                    EditCommand::Paste(text) => {
                        delete_sel(&mut chars, &mut cur, &mut anc);
                        for c in text.chars().filter(|c| !c.is_control()) {
                            chars.insert(cur, c);
                            cur += 1;
                        }
                        anc = cur;
                    }
                }
            }
            let typed: Vec<char> = self.input.text.chars().filter(|c| !c.is_control()).collect();
            if !typed.is_empty() {
                delete_sel(&mut chars, &mut cur, &mut anc);
                for c in typed {
                    chars.insert(cur, c);
                    cur += 1;
                }
                anc = cur;
            }
            self.edit.cursor = cur;
            self.edit.anchor = anc;
            if chars != before {
                *value = chars.iter().collect();
                out.changed = true;
            }
            if out.submitted {
                self.focus = Id::NONE;
            }
        }
        out.focused = self.focus == id;
        out.lost_focus = self.focus_before == id && self.focus != id;
        if focused != (self.focus == id) {
            self.again = true;
        }

        self.field_frame(r, focused, res.hovered);
        let t = self.theme.clone();
        let chars: Vec<char> = value.chars().collect();
        let width_to = |ui: &Ui, n: usize| -> f32 {
            let s: String = chars[..n.min(chars.len())].iter().collect();
            ui.text.measure(&s, BODY, Weight::Regular)
        };
        self.push_clip(r.inset_xy(4.0, 1.0));
        if value.is_empty() && !focused {
            self.label(inner, placeholder, BODY, Weight::Regular, t.text3, Align::Left);
        }
        if focused {
            let cx = width_to(self, self.edit.cursor);
            if cx - self.edit.scroll > inner.w - 2.0 {
                self.edit.scroll = cx - inner.w + 2.0;
            }
            if cx - self.edit.scroll < 0.0 {
                self.edit.scroll = cx;
            }
            let scroll = self.edit.scroll;
            if self.edit.cursor != self.edit.anchor {
                let a = width_to(self, self.edit.cursor.min(self.edit.anchor));
                let b = width_to(self, self.edit.cursor.max(self.edit.anchor));
                self.fill(rect(inner.x + a - scroll, r.y + 4.0, b - a, r.h - 8.0), 2.0, t.select);
            }
            let baseline = r.y + r.h / 2.0 + BODY * 0.355;
            self.push(Cmd::Text(value.clone(), inner.x - scroll, baseline, BODY, Weight::Regular, t.text));
            self.fill(rect(inner.x + cx - scroll, r.y + 5.0, 1.0, r.h - 10.0), 0.0, t.ink);
        } else if !value.is_empty() {
            self.label(inner, value, BODY, Weight::Regular, t.text, Align::Left);
        }
        self.pop_clip();
        out
    }

    /// A number with a unit that can be typed or stepped. Returns true when it changed.
    pub fn number_field(&mut self, id: Id, r: Rect, value: &mut u32, min: u32, max: u32, step: u32, unit: &str) -> bool {
        let before = *value;
        let stepper_w = 22.0;
        let field = rect(r.x, r.y, r.w - stepper_w * 2.0 - 4.0, r.h);
        let was_focused = self.focus == id;
        if was_focused && self.edit.owner != id {
            self.edit.buffer = value.to_string();
        }
        let mut text = if was_focused { self.edit.buffer.clone() } else if unit.is_empty() { value.to_string() } else { format!("{value} {unit}") };
        if !was_focused && self.hovering(field) && self.input.pressed {
            text = value.to_string();
        }
        let res = self.text_field(id, field, &mut text, "");
        if res.focused || was_focused {
            text.retain(|c| c.is_ascii_digit());
            self.edit.buffer = text.clone();
            if res.lost_focus || res.submitted || !res.focused {
                if let Ok(n) = text.parse::<u32>() {
                    *value = n.clamp(min, max);
                }
            }
        }
        let t = self.theme.clone();
        for (i, icon) in [Icon::Minus, Icon::Plus].iter().enumerate() {
            let b = rect(field.right() + 4.0 + stepper_w * i as f32, r.y, stepper_w - 2.0, r.h);
            let res = self.interact(id.with(10 + i as u64), b);
            self.fill(b, 5.0, if res.held { t.select } else if res.hovered { t.hover } else { Color::CLEAR });
            self.icon(*icon, b.center(), 10.0, t.text2);
            if res.clicked {
                *value = if i == 0 { value.saturating_sub(step).max(min) } else { value.saturating_add(step).min(max) };
            }
        }
        *value != before
    }

    // ---- popups --------------------------------------------------------------------------

    pub fn open_popup(&mut self, id: Id, r: Rect) {
        // Keep the popup inside the window.
        let mut r = r;
        r.w = r.w.min(self.width - 12.0);
        r.h = r.h.min(self.height - 12.0);
        r.x = r.x.clamp(6.0, (self.width - r.w - 6.0).max(6.0));
        r.y = r.y.clamp(6.0, (self.height - r.h - 6.0).max(6.0));
        self.popup = Some(Popup { id, rect: r, opened: self.frame });
        self.again = true;
    }
    pub fn close_popup(&mut self) {
        self.popup = None;
        self.again = true;
    }
    pub fn popup_is_open(&self, id: Id) -> bool {
        self.popup.is_some_and(|p| p.id == id)
    }
    /// Where the open popup is, if one is open.
    pub fn popup_rect(&self) -> Option<Rect> {
        self.popup.map(|p| p.rect)
    }
    pub fn any_popup(&self) -> bool {
        self.popup.is_some()
    }
    /// If the popup is open, switches drawing to the popup layer, draws its panel and
    /// returns its rectangle. Call `end_popup` after drawing the contents.
    pub fn begin_popup(&mut self, id: Id) -> Option<Rect> {
        let p = self.popup.filter(|p| p.id == id)?;
        self.clips.push(self.clip);
        self.layer = 1;
        self.clip = self.full();
        self.push(Cmd::Clip(self.clip));
        let t = self.theme.clone();
        // A hairline and a plain darker rim stand in for a shadow.
        self.fill(p.rect.inset(-1.0), 9.0, t.text.alpha(if t.dark { 120 } else { 46 }));
        self.fill(p.rect, 8.0, t.surface);
        Some(p.rect)
    }
    pub fn end_popup(&mut self) {
        self.layer = 0;
        self.clip = self.clips.pop().unwrap_or(self.full());
    }

    /// A menu of choices that opens under a button. Returns true when the choice changed.
    pub fn dropdown(&mut self, id: Id, r: Rect, labels: &[String], value: &mut usize) -> bool {
        let res = self.interact(id, r);
        let t = self.theme.clone();
        self.fill(r, 6.0, if res.hovered || self.popup_is_open(id) { t.hover } else { t.surface });
        self.border(r, 6.0, self.px(), t.line);
        let current = labels.get(*value).map(String::as_str).unwrap_or("");
        self.label(rect(r.x + 10.0, r.y, r.w - 34.0, r.h), current, BODY, Weight::Regular, t.text, Align::Left);
        self.icon(Icon::ChevronDown, pt(r.right() - 14.0, r.y + r.h / 2.0), 10.0, t.text2);
        if res.clicked {
            let row = 26.0;
            let widest = labels.iter().map(|l| self.text.measure(l, BODY, Weight::Regular)).fold(0.0, f32::max);
            let h = (labels.len() as f32 * row + 8.0).min(self.height - 24.0);
            // Under the button if it fits there, else above it.
            let y = if r.bottom() + 4.0 + h > self.height - 6.0 && r.y - 4.0 - h >= 6.0 { r.y - 4.0 - h } else { r.bottom() + 4.0 };
            self.open_popup(id, rect(r.x, y, (widest + 44.0).max(r.w), h));
        }
        let mut changed = false;
        if let Some(p) = self.begin_popup(id) {
            let row = 26.0;
            let content = labels.len() as f32 * row + 8.0;
            let off = self.scroll_begin(id.with(77), p, content);
            for (i, label) in labels.iter().enumerate() {
                let item = rect(p.x + 4.0, p.y + 4.0 + row * i as f32 - off, p.w - 8.0, row);
                let ir = self.interact(id.with(100 + i as u64), item);
                if ir.hovered {
                    self.fill(item, 5.0, t.hover);
                }
                if i == *value {
                    self.icon(Icon::Check, pt(item.x + 12.0, item.y + row / 2.0), 10.0, t.text2);
                }
                self.label(rect(item.x + 24.0, item.y, item.w - 30.0, row), label, BODY, Weight::Regular, t.text, Align::Left);
                if ir.clicked {
                    if *value != i {
                        *value = i;
                        changed = true;
                    }
                    self.close_popup();
                }
            }
            self.scroll_end();
            self.end_popup();
        }
        changed
    }

    // ---- scrolling -----------------------------------------------------------------------

    /// Starts a scrolling region and returns how far its content is scrolled. Draw the
    /// content at `r.y - offset`, then call `scroll_end`.
    pub fn scroll_begin(&mut self, id: Id, r: Rect, content_h: f32) -> f32 {
        let max = (content_h - r.h).max(0.0);
        let mut off = self.scroll.get(&id).copied().unwrap_or(0.0);
        if self.hovering(r) && self.input.scroll.y != 0.0 {
            off -= self.input.scroll.y;
        }
        off = off.clamp(0.0, max);
        self.scroll.insert(id, off);
        self.scroll_stack.push((id, r, content_h, off));
        self.push_clip(r);
        off.round()
    }
    pub fn scroll_end(&mut self) {
        self.pop_clip();
        let Some((id, r, content_h, off)) = self.scroll_stack.pop() else { return };
        if content_h <= r.h + 0.5 {
            return;
        }
        let track = r.h - 8.0;
        let thumb_h = (track * r.h / content_h).max(28.0);
        let max = content_h - r.h;
        let y = r.y + 4.0 + (track - thumb_h) * (off / max);
        let thumb = rect(r.right() - 9.0, y, 5.0, thumb_h);
        let res = self.interact(id.with(4242), rect(r.right() - 14.0, r.y, 14.0, r.h));
        if res.held {
            let rel = ((self.input.mouse.y - r.y - 4.0 - thumb_h / 2.0) / (track - thumb_h).max(1.0)).clamp(0.0, 1.0);
            self.scroll.insert(id, rel * max);
            self.again = true;
        }
        let t = self.theme.clone();
        self.fill(thumb, 2.5, t.text3.fade(if res.hovered || res.held { 0.9 } else { 0.45 }));
    }
    pub fn scroll_to(&mut self, id: Id, offset: f32) {
        self.scroll.insert(id, offset.max(0.0));
    }
}

/// A text system that draws nothing, for tests of interface logic.
pub struct NoText;
impl TextSystem for NoText {
    fn measure(&self, text: &str, size: f32, _: Weight) -> f32 {
        text.chars().count() as f32 * size * 0.55
    }
    fn begin(&self, _: &mut Pixmap, _: f32) {}
    fn draw(&self, _: &str, _: f32, _: f32, _: f32, _: Weight, _: Color, _: Rect) {}
    fn end(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Ui {
        Ui::new(Rc::new(NoText))
    }

    fn frame(ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)) {
        ui.begin_frame(400.0, 300.0, 2.0, false, ui.time + 0.016);
        f(ui);
        ui.end_frame();
        ui.input.settle();
    }

    fn click(ui: &mut Ui, x: f32, y: f32, f: &mut dyn FnMut(&mut Ui)) {
        ui.input.mouse = pt(x, y);
        ui.input.mouse_in = true;
        ui.input.pressed = true;
        ui.input.down = true;
        ui.input.clicks = 1;
        frame(ui, f);
        ui.input.released = true;
        ui.input.down = false;
        frame(ui, f);
    }

    #[test]
    fn button_and_toggle() {
        let mut ui = ui();
        let mut count = 0;
        let mut on = false;
        let mut body = |ui: &mut Ui| {
            if ui.button(Id::new("b"), rect(10.0, 10.0, 80.0, 28.0), "Go", false) {
                count += 1;
            }
            ui.toggle(Id::new("t"), rect(10.0, 60.0, 40.0, 20.0), &mut on);
        };
        click(&mut ui, 30.0, 20.0, &mut body);
        click(&mut ui, 200.0, 200.0, &mut body);
        click(&mut ui, 20.0, 70.0, &mut body);
        assert_eq!(count, 1);
        assert!(on);
    }

    #[test]
    fn typing_in_a_field() {
        let mut ui = ui();
        let mut value = String::from("abc");
        let mut body = |ui: &mut Ui| {
            ui.text_field(Id::new("f"), rect(10.0, 10.0, 200.0, 28.0), &mut value, "");
        };
        click(&mut ui, 180.0, 20.0, &mut body);
        ui.input.text = "dé".into();
        frame(&mut ui, &mut body);
        ui.input.keys.push(KeyPress { key: Key::from_name("backspace"), down: true, repeat: false, mods: 0 });
        frame(&mut ui, &mut body);
        ui.input.commands.push(EditCommand::SelectAll);
        frame(&mut ui, &mut body);
        ui.input.commands.push(EditCommand::Copy);
        frame(&mut ui, &mut body);
        assert_eq!(ui.clipboard_out.as_deref(), Some("abcd"));
        ui.input.commands.push(EditCommand::Paste("xy\n".into()));
        frame(&mut ui, &mut body);
        drop(body);
        assert_eq!(value, "xy");
    }

    #[test]
    fn popup_blocks_what_is_under_it() {
        let mut ui = ui();
        let labels: Vec<String> = ["One", "Two", "Three"].iter().map(|s| s.to_string()).collect();
        let mut choice = 0;
        let mut under = 0;
        let mut body = |ui: &mut Ui| {
            ui.dropdown(Id::new("d"), rect(10.0, 10.0, 120.0, 26.0), &labels, &mut choice);
            if ui.button(Id::new("under"), rect(10.0, 40.0, 120.0, 80.0), "Under", false) {
                under += 1;
            }
        };
        click(&mut ui, 30.0, 20.0, &mut body);
        click(&mut ui, 40.0, 40.0 + 4.0 + 26.0 * 1.5, &mut body);
        drop(body);
        assert_eq!(choice, 1);
        assert_eq!(under, 0);
    }

    #[test]
    fn ids_differ() {
        assert_ne!(Id::new("a"), Id::new("b"));
        assert_ne!(Id::new("a").with(1), Id::new("a").with(2));
        assert_ne!(Id::new("a"), Id::NONE);
    }
}
