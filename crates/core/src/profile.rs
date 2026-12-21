//! Profiles: what every key does, stored as JSON.
//!
//! A profile is data only. It can press keys, type text and move the pointer; it cannot run
//! programs, open files or reach the network.

use crate::json::Value;
use crate::key::{Chord, Flavor, Key, Mods};
use std::collections::BTreeMap;

pub const FORMAT_VERSION: u32 = 1;

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    /// Fall through to the layer below.
    Transparent,
    /// The key does nothing.
    None,
    Key(Key),
    Chord(Chord),
    TapHold { tap: Box<Action>, hold: Box<Action>, ms: Option<u32> },
    /// One action per number of taps: first for a single tap, second for a double tap…
    TapDance(Vec<Action>),
    /// One action as typed, another with Shift held (a dead key on one level only, say).
    ByShift { plain: Box<Action>, shift: Box<Action> },
    LayerHold(String),
    LayerToggle(String),
    LayerOneShot(String),
    LayerSwitch(String),
    /// A modifier that stays down for the next key press.
    Sticky(Key),
    Text { plain: String, shift: Option<String> },
    Macro(Vec<Step>),
    CapsWord,
    /// Swallow every key until this action is pressed again (for cleaning the keyboard).
    LockKeyboard,
    /// Press once to hold the key down, again to let go.
    Toggle(Key),
    /// Press the key again and again while held.
    Turbo { key: Key, ms: u32 },
    Profile(String),
    NextProfile,
    Pause,
    OnScreen,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    Tap(Chord),
    Down(Key),
    Up(Key),
    Text(String),
    Wait(u32),
}

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Scope {
    #[default]
    All,
    Only(Vec<String>),
    Except(Vec<String>),
}

impl Scope {
    pub fn allows(&self, app: &str) -> bool {
        match self {
            Scope::All => true,
            Scope::Only(list) => list.iter().any(|p| app_matches(p, app)),
            Scope::Except(list) => !list.iter().any(|p| app_matches(p, app)),
        }
    }
}

/// App identifiers are bundle identifiers on macOS and executable names on Windows.
/// A pattern may end in `*`. Comparison ignores case.
pub fn app_matches(pattern: &str, app: &str) -> bool {
    let p = pattern.trim().to_ascii_lowercase();
    let a = app.to_ascii_lowercase();
    match p.strip_suffix('*') {
        Some(prefix) => a.starts_with(prefix),
        None => a == p,
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Shortcut {
    pub from: Chord,
    pub to: Action,
    pub scope: Scope,
    /// Match only when no other modifier is held.
    pub exact: bool,
    pub note: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Combo {
    pub keys: Vec<Key>,
    pub to: Action,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Layer {
    pub name: String,
    pub keys: BTreeMap<Key, Action>,
    /// Keys this layer does not define do nothing, instead of falling through.
    pub block: bool,
    /// The layer is on whenever one of these apps is in front.
    pub apps: Vec<String>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum HoldMode {
    /// A tap-and-hold key becomes "hold" when the time runs out.
    Timeout,
    /// …or as soon as another key is pressed.
    OnOtherPress,
    /// …or when another key is pressed and released while it is down.
    OnOtherRelease,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Repeat {
    System,
    Off,
    Custom,
}

macro_rules! settings {
    ($( $(#[$doc:meta])* $name:ident : $ty:ty = $default:expr ),* $(,)?) => {
        #[derive(Clone, PartialEq, Debug)]
        pub struct Settings { $( $(#[$doc])* pub $name: $ty, )* }
        impl Default for Settings {
            fn default() -> Self { Settings { $( $name: $default, )* } }
        }
        impl Settings {
            fn to_json(&self) -> Value {
                let d = Settings::default();
                let mut m = Vec::new();
                $( if self.$name != d.$name { m.push((stringify!($name).to_string(), self.$name.to_setting())); } )*
                Value::Obj(m)
            }
            fn from_json(v: &Value) -> Result<Settings, String> {
                let mut s = Settings::default();
                let Some(members) = v.as_obj() else { return Err("\"settings\" must be an object".into()) };
                for (k, val) in members {
                    match k.as_str() {
                        $( stringify!($name) => s.$name = <$ty as Setting>::from_setting(val)
                            .ok_or_else(|| format!("settings.{k} has the wrong kind of value"))?, )*
                        // Unknown settings are kept out rather than refused, so newer files still load.
                        _ => {}
                    }
                }
                Ok(s)
            }
            pub const NAMES: &'static [&'static str] = &[$( stringify!($name) ),*];
        }
    };
}

settings! {
    /// How long a tap-and-hold key must be down to count as held.
    tap_ms: u32 = 200,
    /// Longest pause between the taps of a double tap.
    double_tap_ms: u32 = 250,
    /// How close together the keys of a combination must be pressed.
    combo_ms: u32 = 40,
    /// How long a sticky modifier or one-shot layer waits for the next key. 0 waits forever.
    oneshot_ms: u32 = 3000,
    /// Tap, then press again within this time and hold, to repeat the tap key. 0 turns it off.
    quick_tap_ms: u32 = 0,
    hold_mode: HoldMode = HoldMode::Timeout,
    /// A tap-and-hold key held past the limit and released alone still sends its tap.
    retro_tap: bool = false,
    repeat: Repeat = Repeat::System,
    repeat_delay_ms: u32 = 350,
    repeat_rate_ms: u32 = 35,
    /// Keys that never repeat when held.
    no_repeat: Vec<Key> = Vec::new(),
    /// Ignore a key that is pressed again this soon after its release (worn switches). 0 is off.
    debounce_ms: u32 = 0,
    /// Pairs of opposing keys where the later press wins while both are down.
    opposing: Vec<Vec<Key>> = Vec::new(),
    /// Every modifier waits for the next key, so shortcuts can be typed one key at a time.
    sticky_modifiers: bool = false,
    /// Tapping a sticky modifier twice locks it until it is tapped again.
    sticky_lock: bool = true,
    /// Caps Word switches itself off after this long without a key. 0 never does.
    caps_word_idle_ms: u32 = 5000,
    /// Fastest pointer movement of the pointer keys, in points per second.
    pointer_speed: u32 = 900,
    /// How long the pointer keys take to reach full speed.
    pointer_accel_ms: u32 = 500,
    /// Lines per second scrolled by the wheel keys.
    wheel_speed: u32 = 12,
    /// Pause between the characters of typed text, for apps that drop fast input.
    type_delay_ms: u32 = 0,
    /// macOS: take Caps Lock away from the system when the profile gives it another job.
    capture_caps_lock: bool = true,
    /// macOS: see and remap the media keys.
    capture_media_keys: bool = true,
    /// The profile works only in, or everywhere except, these apps.
    only_apps: Vec<String> = Vec::new(),
    except_apps: Vec<String> = Vec::new(),
    /// Physical keyboard drawn in the editor; "auto" picks one for this computer.
    form: String = "auto".to_string(),
    /// "mac", "pc" or "auto": which names the keys go by.
    flavor: String = "auto".to_string(),
    /// Show ⌘ ⌥ ⇧ instead of words on modifier keys.
    symbol_legends: bool = false,
}

trait Setting: Sized {
    fn to_setting(&self) -> Value;
    fn from_setting(v: &Value) -> Option<Self>;
}
impl Setting for u32 {
    fn to_setting(&self) -> Value {
        Value::Num(*self as f64)
    }
    fn from_setting(v: &Value) -> Option<Self> {
        v.as_u32()
    }
}
impl Setting for bool {
    fn to_setting(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_setting(v: &Value) -> Option<Self> {
        v.as_bool()
    }
}
impl Setting for String {
    fn to_setting(&self) -> Value {
        Value::Str(self.clone())
    }
    fn from_setting(v: &Value) -> Option<Self> {
        v.as_str().map(str::to_string)
    }
}
impl Setting for Vec<String> {
    fn to_setting(&self) -> Value {
        Value::Arr(self.iter().map(|s| Value::Str(s.clone())).collect())
    }
    fn from_setting(v: &Value) -> Option<Self> {
        v.as_arr()?.iter().map(|s| s.as_str().map(str::to_string)).collect()
    }
}
impl Setting for Vec<Key> {
    fn to_setting(&self) -> Value {
        Value::Arr(self.iter().map(|k| Value::str(k.name())).collect())
    }
    fn from_setting(v: &Value) -> Option<Self> {
        v.as_arr()?.iter().map(|s| Key::from_name(s.as_str()?)).collect()
    }
}
impl Setting for Vec<Vec<Key>> {
    fn to_setting(&self) -> Value {
        Value::Arr(self.iter().map(|p| p.to_setting()).collect())
    }
    fn from_setting(v: &Value) -> Option<Self> {
        v.as_arr()?.iter().map(<Vec<Key>>::from_setting).collect()
    }
}
impl Setting for HoldMode {
    fn to_setting(&self) -> Value {
        Value::str(match self {
            HoldMode::Timeout => "timeout",
            HoldMode::OnOtherPress => "on_other_press",
            HoldMode::OnOtherRelease => "on_other_release",
        })
    }
    fn from_setting(v: &Value) -> Option<Self> {
        Some(match v.as_str()? {
            "timeout" => HoldMode::Timeout,
            "on_other_press" => HoldMode::OnOtherPress,
            "on_other_release" => HoldMode::OnOtherRelease,
            _ => return None,
        })
    }
}
impl Setting for Repeat {
    fn to_setting(&self) -> Value {
        Value::str(match self {
            Repeat::System => "system",
            Repeat::Off => "off",
            Repeat::Custom => "custom",
        })
    }
    fn from_setting(v: &Value) -> Option<Self> {
        Some(match v.as_str()? {
            "system" => Repeat::System,
            "off" => Repeat::Off,
            "custom" => Repeat::Custom,
            _ => return None,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub settings: Settings,
    /// Layer 0 is the base layer and is always on.
    pub layers: Vec<Layer>,
    pub shortcuts: Vec<Shortcut>,
    pub combos: Vec<Combo>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile::new("Untitled")
    }
}

impl Profile {
    pub fn new(name: &str) -> Profile {
        Profile {
            name: name.to_string(),
            description: String::new(),
            settings: Settings::default(),
            layers: vec![Layer { name: "Base".into(), ..Layer::default() }],
            shortcuts: Vec::new(),
            combos: Vec::new(),
        }
    }

    pub fn layer_index(&self, name: &str) -> Option<usize> {
        self.layers.iter().position(|l| l.name.eq_ignore_ascii_case(name))
    }

    pub fn scope(&self) -> Scope {
        if !self.settings.only_apps.is_empty() {
            Scope::Only(self.settings.only_apps.clone())
        } else if !self.settings.except_apps.is_empty() {
            Scope::Except(self.settings.except_apps.clone())
        } else {
            Scope::All
        }
    }

    /// True when any binding reads the given physical key.
    pub fn uses_key(&self, key: Key) -> bool {
        self.layers.iter().any(|l| l.keys.contains_key(&key))
            || self.shortcuts.iter().any(|s| s.from.key == key)
            || self.combos.iter().any(|c| c.keys.contains(&key))
    }

    /// Problems worth showing before the profile is used. An empty list means none.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let check = |a: &Action, at: &str, out: &mut Vec<String>| {
            a.visit(&mut |a| match a {
                Action::LayerHold(n) | Action::LayerToggle(n) | Action::LayerOneShot(n) | Action::LayerSwitch(n) => {
                    if self.layer_index(n).is_none() {
                        out.push(format!("{at} refers to a layer named \"{n}\", which does not exist."));
                    }
                }
                _ => {}
            });
        };
        for layer in &self.layers {
            for (key, action) in &layer.keys {
                check(action, &format!("{} on layer {}", key.name(), layer.name), &mut out);
            }
        }
        for s in &self.shortcuts {
            check(&s.to, &format!("Shortcut {}", s.from.to_text()), &mut out);
        }
        for c in &self.combos {
            check(&c.to, "A combination", &mut out);
            if c.keys.len() < 2 {
                out.push("A combination needs at least two keys.".into());
            }
        }
        let names: Vec<&str> = self.layers.iter().map(|l| l.name.as_str()).collect();
        for (i, n) in names.iter().enumerate() {
            if names[..i].iter().any(|m| m.eq_ignore_ascii_case(n)) {
                out.push(format!("Two layers are named \"{n}\"."));
            }
        }
        out
    }

    pub fn parse(text: &str) -> Result<Profile, String> {
        let v = Value::parse(text).map_err(|e| e.to_string())?;
        Profile::from_json(&v)
    }

    pub fn from_json(v: &Value) -> Result<Profile, String> {
        if v.as_obj().is_none() {
            return Err("A profile must be a JSON object".into());
        }
        match v.get("wikkey").and_then(Value::as_u32) {
            Some(n) if n <= FORMAT_VERSION => {}
            Some(n) => return Err(format!("This profile was made for a newer Wikkey (format {n}).")),
            None => return Err("This is not a Wikkey profile: the \"wikkey\" version number is missing.".into()),
        }
        let mut p = Profile::new(v.get("name").and_then(Value::as_str).unwrap_or("Untitled"));
        p.description = v.get("description").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(s) = v.get("settings") {
            p.settings = Settings::from_json(s)?;
        }
        if let Some(layers) = v.get("layers") {
            let list = layers.as_arr().ok_or("\"layers\" must be a list")?;
            p.layers.clear();
            for (i, l) in list.iter().enumerate() {
                let mut layer = Layer {
                    name: l.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or(format!("Layer {i}")),
                    block: l.get("block").and_then(Value::as_bool).unwrap_or(false),
                    apps: l.get("apps").and_then(<Vec<String>>::from_setting).unwrap_or_default(),
                    keys: BTreeMap::new(),
                };
                if let Some(keys) = l.get("keys") {
                    for (name, a) in keys.as_obj().ok_or("\"keys\" must be an object")? {
                        let key = Key::from_name(name)
                            .ok_or_else(|| format!("Layer {}: \"{name}\" is not a key name", layer.name))?;
                        let action =
                            Action::from_json(a).map_err(|e| format!("Layer {}, key {name}: {e}", layer.name))?;
                        layer.keys.insert(key, action);
                    }
                }
                p.layers.push(layer);
            }
            if p.layers.is_empty() {
                p.layers.push(Layer { name: "Base".into(), ..Layer::default() });
            }
        }
        if let Some(list) = v.get("shortcuts") {
            for (i, s) in list.as_arr().ok_or("\"shortcuts\" must be a list")?.iter().enumerate() {
                let at = format!("Shortcut {}", i + 1);
                let from = s.get("from").and_then(Value::as_str).ok_or(format!("{at}: \"from\" is missing"))?;
                let from = Chord::parse(from).ok_or(format!("{at}: \"{from}\" is not a shortcut"))?;
                let to = Action::from_json(s.get("to").ok_or(format!("{at}: \"to\" is missing"))?)
                    .map_err(|e| format!("{at}: {e}"))?;
                let only = s.get("only").and_then(<Vec<String>>::from_setting).unwrap_or_default();
                let except = s.get("except").and_then(<Vec<String>>::from_setting).unwrap_or_default();
                let scope = if !only.is_empty() {
                    Scope::Only(only)
                } else if !except.is_empty() {
                    Scope::Except(except)
                } else {
                    Scope::All
                };
                p.shortcuts.push(Shortcut {
                    from,
                    to,
                    scope,
                    exact: s.get("exact").and_then(Value::as_bool).unwrap_or(false),
                    note: s.get("note").and_then(Value::as_str).unwrap_or("").to_string(),
                });
            }
        }
        if let Some(list) = v.get("combos") {
            for (i, c) in list.as_arr().ok_or("\"combos\" must be a list")?.iter().enumerate() {
                let at = format!("Combination {}", i + 1);
                let keys = c.get("keys").and_then(<Vec<Key>>::from_setting).ok_or(format!("{at}: bad \"keys\""))?;
                let to = Action::from_json(c.get("to").ok_or(format!("{at}: \"to\" is missing"))?)
                    .map_err(|e| format!("{at}: {e}"))?;
                p.combos.push(Combo { keys, to });
            }
        }
        Ok(p)
    }

    pub fn to_json(&self) -> Value {
        let mut m: Vec<(String, Value)> = vec![
            ("wikkey".into(), Value::Num(FORMAT_VERSION as f64)),
            ("name".into(), Value::str(&self.name)),
        ];
        if !self.description.is_empty() {
            m.push(("description".into(), Value::str(&self.description)));
        }
        let settings = self.settings.to_json();
        if settings.as_obj().is_some_and(|o| !o.is_empty()) {
            m.push(("settings".into(), settings));
        }
        let layers = self
            .layers
            .iter()
            .map(|l| {
                let mut lm = vec![("name".to_string(), Value::str(&l.name))];
                if l.block {
                    lm.push(("block".into(), Value::Bool(true)));
                }
                if !l.apps.is_empty() {
                    lm.push(("apps".into(), l.apps.to_setting()));
                }
                let keys = l.keys.iter().map(|(k, a)| (k.name().to_string(), a.to_json())).collect();
                lm.push(("keys".into(), Value::Obj(keys)));
                Value::Obj(lm)
            })
            .collect();
        m.push(("layers".into(), Value::Arr(layers)));
        if !self.shortcuts.is_empty() {
            let list = self
                .shortcuts
                .iter()
                .map(|s| {
                    let mut sm = vec![
                        ("from".to_string(), Value::str(s.from.to_text())),
                        ("to".to_string(), s.to.to_json()),
                    ];
                    match &s.scope {
                        Scope::All => {}
                        Scope::Only(l) => sm.push(("only".into(), l.to_setting())),
                        Scope::Except(l) => sm.push(("except".into(), l.to_setting())),
                    }
                    if s.exact {
                        sm.push(("exact".into(), Value::Bool(true)));
                    }
                    if !s.note.is_empty() {
                        sm.push(("note".into(), Value::str(&s.note)));
                    }
                    Value::Obj(sm)
                })
                .collect();
            m.push(("shortcuts".into(), Value::Arr(list)));
        }
        if !self.combos.is_empty() {
            let list = self
                .combos
                .iter()
                .map(|c| Value::Obj(vec![("keys".into(), c.keys.to_setting()), ("to".into(), c.to.to_json())]))
                .collect();
            m.push(("combos".into(), Value::Arr(list)));
        }
        Value::Obj(m)
    }

    pub fn to_text(&self) -> String {
        self.to_json().pretty()
    }
}

impl Action {
    /// Calls `f` on this action and every action inside it.
    pub fn visit(&self, f: &mut dyn FnMut(&Action)) {
        f(self);
        match self {
            Action::TapHold { tap, hold, .. } => {
                tap.visit(f);
                hold.visit(f);
            }
            Action::TapDance(list) => list.iter().for_each(|a| a.visit(f)),
            Action::ByShift { plain, shift } => {
                plain.visit(f);
                shift.visit(f);
            }
            _ => {}
        }
    }

    pub fn key(key: Key) -> Action {
        Action::Key(key)
    }

    pub fn from_text(text: &str) -> Result<Action, String> {
        let t = text.trim();
        Ok(match t.to_ascii_lowercase().as_str() {
            "none" | "disabled" | "off" => Action::None,
            "transparent" | "pass" | "" => Action::Transparent,
            "caps_word" => Action::CapsWord,
            "lock_keyboard" => Action::LockKeyboard,
            "next_profile" => Action::NextProfile,
            "pause" => Action::Pause,
            "onscreen" | "on_screen" => Action::OnScreen,
            _ => {
                let chord = Chord::parse(t).ok_or_else(|| format!("\"{t}\" is not a key or shortcut"))?;
                if chord.mods.is_empty() {
                    Action::Key(chord.key)
                } else {
                    Action::Chord(chord)
                }
            }
        })
    }

    pub fn from_json(v: &Value) -> Result<Action, String> {
        if let Some(s) = v.as_str() {
            return Action::from_text(s);
        }
        if matches!(v, Value::Null) {
            return Ok(Action::None);
        }
        if v.as_obj().is_none() {
            return Err("An action must be text or an object".into());
        }
        let text = |name: &str| v.get(name).and_then(Value::as_str);
        let key = |name: &str| -> Result<Key, String> {
            let s = text(name).ok_or(format!("\"{name}\" must be a key name"))?;
            Key::from_name(s).ok_or(format!("\"{s}\" is not a key name"))
        };
        if v.get("tap").is_some() || v.get("hold").is_some() {
            let tap = match v.get("tap") {
                Some(t) => Action::from_json(t)?,
                None => Action::None,
            };
            let hold = match v.get("hold") {
                Some(h) => Action::from_json(h)?,
                None => Action::None,
            };
            return Ok(Action::TapHold {
                tap: Box::new(tap),
                hold: Box::new(hold),
                ms: v.get("ms").and_then(Value::as_u32),
            });
        }
        if let Some(list) = v.get("taps") {
            let list = list.as_arr().ok_or("\"taps\" must be a list")?;
            if list.is_empty() || list.len() > 5 {
                return Err("\"taps\" takes one to five actions".into());
            }
            return Ok(Action::TapDance(list.iter().map(Action::from_json).collect::<Result<_, _>>()?));
        }
        if let (Some(a), Some(b)) = (v.get("without_shift"), v.get("with_shift")) {
            return Ok(Action::ByShift { plain: Box::new(Action::from_json(a)?), shift: Box::new(Action::from_json(b)?) });
        }
        if let Some(n) = text("layer") {
            return Ok(Action::LayerHold(n.to_string()));
        }
        if let Some(n) = text("toggle_layer") {
            return Ok(Action::LayerToggle(n.to_string()));
        }
        if let Some(n) = text("oneshot_layer") {
            return Ok(Action::LayerOneShot(n.to_string()));
        }
        if let Some(n) = text("to_layer") {
            return Ok(Action::LayerSwitch(n.to_string()));
        }
        if v.get("sticky").is_some() {
            let k = key("sticky")?;
            if !k.is_modifier() {
                return Err("\"sticky\" takes a modifier key".into());
            }
            return Ok(Action::Sticky(k));
        }
        if let Some(t) = text("text") {
            return Ok(Action::Text { plain: t.to_string(), shift: text("shift").map(str::to_string) });
        }
        if let Some(list) = v.get("macro") {
            let list = list.as_arr().ok_or("\"macro\" must be a list")?;
            let mut steps = Vec::new();
            for s in list {
                steps.push(if let Some(t) = s.as_str() {
                    Step::Tap(Chord::parse(t).ok_or(format!("Macro step \"{t}\" is not a key or shortcut"))?)
                } else if let Some(t) = s.get("text").and_then(Value::as_str) {
                    Step::Text(t.to_string())
                } else if let Some(n) = s.get("wait").and_then(Value::as_u32) {
                    Step::Wait(n.min(10_000))
                } else if let Some(k) = s.get("down").and_then(Value::as_str) {
                    Step::Down(Key::from_name(k).ok_or(format!("\"{k}\" is not a key name"))?)
                } else if let Some(k) = s.get("up").and_then(Value::as_str) {
                    Step::Up(Key::from_name(k).ok_or(format!("\"{k}\" is not a key name"))?)
                } else {
                    return Err("A macro step must be a key, or text, wait, down or up".into());
                });
            }
            return Ok(Action::Macro(steps));
        }
        if v.get("toggle").is_some() {
            return Ok(Action::Toggle(key("toggle")?));
        }
        if v.get("turbo").is_some() {
            return Ok(Action::Turbo {
                key: key("turbo")?,
                ms: v.get("ms").and_then(Value::as_u32).unwrap_or(60).clamp(10, 5000),
            });
        }
        if let Some(n) = text("profile") {
            return Ok(Action::Profile(n.to_string()));
        }
        Err("This action is not one Wikkey knows".into())
    }

    pub fn to_json(&self) -> Value {
        let obj = |k: &str, v: Value| Value::Obj(vec![(k.to_string(), v)]);
        match self {
            Action::Transparent => Value::str("transparent"),
            Action::None => Value::str("none"),
            Action::Key(k) => Value::str(k.name()),
            Action::Chord(c) => Value::str(c.to_text()),
            Action::TapHold { tap, hold, ms } => {
                let mut m = vec![("tap".to_string(), tap.to_json()), ("hold".to_string(), hold.to_json())];
                if let Some(ms) = ms {
                    m.push(("ms".into(), Value::Num(*ms as f64)));
                }
                Value::Obj(m)
            }
            Action::TapDance(list) => obj("taps", Value::Arr(list.iter().map(Action::to_json).collect())),
            Action::ByShift { plain, shift } => Value::Obj(vec![("without_shift".into(), plain.to_json()), ("with_shift".into(), shift.to_json())]),
            Action::LayerHold(n) => obj("layer", Value::str(n)),
            Action::LayerToggle(n) => obj("toggle_layer", Value::str(n)),
            Action::LayerOneShot(n) => obj("oneshot_layer", Value::str(n)),
            Action::LayerSwitch(n) => obj("to_layer", Value::str(n)),
            Action::Sticky(k) => obj("sticky", Value::str(k.name())),
            Action::Text { plain, shift } => {
                let mut m = vec![("text".to_string(), Value::str(plain))];
                if let Some(s) = shift {
                    m.push(("shift".into(), Value::str(s)));
                }
                Value::Obj(m)
            }
            Action::Macro(steps) => obj(
                "macro",
                Value::Arr(
                    steps
                        .iter()
                        .map(|s| match s {
                            Step::Tap(c) => Value::str(c.to_text()),
                            Step::Down(k) => obj("down", Value::str(k.name())),
                            Step::Up(k) => obj("up", Value::str(k.name())),
                            Step::Text(t) => obj("text", Value::str(t)),
                            Step::Wait(n) => obj("wait", Value::Num(*n as f64)),
                        })
                        .collect(),
                ),
            ),
            Action::CapsWord => Value::str("caps_word"),
            Action::LockKeyboard => Value::str("lock_keyboard"),
            Action::Toggle(k) => obj("toggle", Value::str(k.name())),
            Action::Turbo { key, ms } => {
                Value::Obj(vec![("turbo".into(), Value::str(key.name())), ("ms".into(), Value::Num(*ms as f64))])
            }
            Action::Profile(n) => obj("profile", Value::str(n)),
            Action::NextProfile => Value::str("next_profile"),
            Action::Pause => Value::str("pause"),
            Action::OnScreen => Value::str("onscreen"),
        }
    }

    /// One line for lists: what the action does, in words.
    pub fn describe(&self, flavor: Flavor) -> String {
        match self {
            Action::Transparent => "Unchanged".into(),
            Action::None => "Does nothing".into(),
            Action::Key(k) => k.title(flavor),
            Action::Chord(c) => c.display(flavor),
            Action::TapHold { tap, hold, .. } => {
                format!("Tap: {}. Hold: {}", tap.describe(flavor), hold.describe(flavor))
            }
            Action::TapDance(list) => {
                let parts: Vec<String> = list.iter().map(|a| a.describe(flavor)).collect();
                format!("By number of taps: {}", parts.join(", "))
            }
            Action::ByShift { plain, shift } => format!("{}. With Shift: {}", plain.describe(flavor), shift.describe(flavor)),
            Action::LayerHold(n) => format!("Layer {n} while held"),
            Action::LayerToggle(n) => format!("Layer {n} on or off"),
            Action::LayerOneShot(n) => format!("Layer {n} for one key"),
            Action::LayerSwitch(n) => format!("Switch to layer {n}"),
            Action::Sticky(k) => format!("{} for the next key", k.title(flavor)),
            Action::Text { plain, .. } => format!("Types \u{201C}{}\u{201D}", shorten(plain, 24)),
            Action::Macro(steps) => {
                format!("Macro, {} step{}", steps.len(), if steps.len() == 1 { "" } else { "s" })
            }
            Action::CapsWord => "Capitals for one word".into(),
            Action::LockKeyboard => "Lock the keyboard".into(),
            Action::Toggle(k) => format!("Hold {} until pressed again", k.title(flavor)),
            Action::Turbo { key, ms } => format!("{} every {ms} ms", key.title(flavor)),
            Action::Profile(n) => format!("Switch to profile {n}"),
            Action::NextProfile => "Next profile".into(),
            Action::Pause => "Pause Wikkey".into(),
            Action::OnScreen => "Show or hide the on-screen keyboard".into(),
        }
    }
}

pub fn shorten(s: &str, max: usize) -> String {
    let flat: String = s.chars().map(|c| if c == '\n' { '\u{21B5}' } else { c }).collect();
    if flat.chars().count() <= max {
        flat
    } else {
        let mut out: String = flat.chars().take(max.saturating_sub(1)).collect();
        out.push('\u{2026}');
        out
    }
}

/// Shorthand for building combined modifier sets in presets and tests.
pub fn mods(text: &str) -> Mods {
    Mods(text.split('+').filter_map(Mods::parse_one).fold(0, |a, b| a | b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "wikkey": 1,
      "name": "Sample",
      "settings": { "tap_ms": 180, "hold_mode": "on_other_press", "no_repeat": ["escape"], "future_thing": 1 },
      "layers": [
        { "name": "Base", "keys": {
            "caps_lock": { "tap": "escape", "hold": "left_control" },
            "right_command": "none",
            "f5": "cmd+shift+4",
            "space": { "tap": "space", "hold": { "layer": "Nav" }, "ms": 150 },
            "f1": { "text": "ğ", "shift": "Ğ" },
            "f2": { "macro": ["cmd+c", { "wait": 50 }, { "text": "hi" }, { "down": "shift" }, { "up": "shift" }] },
            "f3": { "taps": ["a", "b"] },
            "f4": { "sticky": "left_shift" },
            "f6": { "turbo": "space", "ms": 40 },
            "f7": { "toggle": "w" },
            "f8": "caps_word"
        } },
        { "name": "Nav", "block": true, "apps": ["com.example.*"], "keys": { "h": "left", "l": "right" } }
      ],
      "shortcuts": [
        { "from": "ctrl+c", "to": "cmd+c", "except": ["com.apple.Terminal"] },
        { "from": "alt+f4", "to": "cmd+q", "exact": true, "note": "Quit" }
      ],
      "combos": [ { "keys": ["j", "k"], "to": "escape" } ]
    }"#;

    #[test]
    fn parse_and_round_trip() {
        let p = Profile::parse(SAMPLE).unwrap();
        assert_eq!(p.settings.tap_ms, 180);
        assert_eq!(p.settings.hold_mode, HoldMode::OnOtherPress);
        assert_eq!(p.layers.len(), 2);
        assert_eq!(p.layers[0].keys[&Key::from_name("right_command").unwrap()], Action::None);
        assert!(p.layers[1].block);
        assert_eq!(p.shortcuts.len(), 2);
        assert!(p.problems().is_empty(), "{:?}", p.problems());
        let again = Profile::parse(&p.to_text()).unwrap();
        assert_eq!(p, again);
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        assert!(Profile::parse("{}").is_err());
        assert!(Profile::parse(r#"{"wikkey": 99}"#).is_err());
        assert!(Profile::parse(r#"{"wikkey":1,"layers":[{"keys":{"nokey":"a"}}]}"#).is_err());
        assert!(Profile::parse(r#"{"wikkey":1,"layers":[{"keys":{"a":{"run":"rm -rf"}}}]}"#).is_err());
        let p = Profile::parse(r#"{"wikkey":1,"layers":[{"keys":{"a":{"layer":"Gone"}}}]}"#).unwrap();
        assert_eq!(p.problems().len(), 1);
    }

    #[test]
    fn scopes() {
        assert!(app_matches("com.jetbrains.*", "com.jetbrains.intellij"));
        assert!(app_matches("Code.exe", "code.exe"));
        assert!(!Scope::Except(vec!["a".into()]).allows("A"));
        assert!(Scope::Only(vec!["a".into()]).allows("a"));
    }
}
