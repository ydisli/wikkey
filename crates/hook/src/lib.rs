//! Between the keyboard and the system: reads physical key events, runs them through the
//! remapping engine and sends the result on.
//!
//! `Core` holds everything that is the same on every system and never touches the
//! operating system. The platform modules (`mac`, `win`) only translate events to and from
//! the system's own form and post what `Core` tells them to.
//!
//! Nothing here records what is typed. `Core` knows which keys are down right now, and
//! forgets them when they come up.

use std::collections::{BTreeSet, HashMap, HashSet};
use wikkey_core::{Command, Engine, Key, KeyEvent, Mods, Output, Profile};

#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
mod mac;
#[cfg(all(target_os = "macos", not(wikkey_check_windows)))]
pub use mac::{hardware_form, layout_fill, layout_name, layouts, legend, probe, Hook};

#[cfg(any(windows, wikkey_check_windows))]
mod win;
#[cfg(any(windows, wikkey_check_windows))]
pub use win::{hardware_form, layout_fill, layout_name, layouts, legend, probe, Hook};

/// What a key of a keyboard layout types at one level (as it is, or with Shift).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Typed {
    Text(String),
    /// A dead key: it types nothing itself and changes the next key. The number is the
    /// accent's place in [`LayoutFill::accents`].
    Accent(usize),
}

/// What a dead key does to the key typed after it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Accent {
    /// The accent alone, as the dead key followed by Space types it.
    pub mark: String,
    /// Each key with what it types after the dead key, and with Shift held.
    pub keys: Vec<(Key, String, Option<String>)>,
}

/// What every key of a keyboard layout types, read from the system's own description.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LayoutFill {
    /// Each key that types something: as it is, and with Shift held when that differs.
    pub keys: Vec<(Key, Typed, Option<Typed>)>,
    pub accents: Vec<Accent>,
}

impl LayoutFill {
    /// Adds the accent of dead key state `state`, once; `read` gives its mark and keys.
    fn accent(&mut self, states: &mut Vec<u32>, state: u32, read: impl FnOnce() -> Accent) -> usize {
        if let Some(i) = states.iter().position(|s| *s == state) {
            return i;
        }
        states.push(state);
        self.accents.push(read());
        self.accents.len() - 1
    }
}

/// What to do with the event that came in.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Let it through as it is (the platform still corrects its modifier flags).
    Pass,
    /// Let it through as this key instead.
    Rewrite(Key),
    /// Drop it. Anything to send instead is in the list of emits.
    Swallow,
}

/// Something for the platform to send to the system.
#[derive(Clone, PartialEq, Debug)]
pub enum Emit {
    /// A key or mouse button. `mods` are the modifier keys held once this is sent.
    Key { key: Key, down: bool, mods: u16 },
    Text(String),
    /// Pause before the next one, in milliseconds.
    Wait(u32),
}

/// Pointer and wheel movement for one timer step.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Motion {
    pub dx: i32,
    pub dy: i32,
    /// In 120ths of a line, positive is up and right.
    pub wheel_x: i32,
    pub wheel_y: i32,
}

/// What the interface shows about the running hook.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub running: bool,
    pub paused: bool,
    pub locked: bool,
    pub caps_word: bool,
    pub layers: Vec<bool>,
    /// Keys physically held right now, and keys held for the system.
    pub physical: Vec<Key>,
    pub outputs: Vec<Key>,
    /// How many key events have been handled since the start. A count, nothing else.
    pub handled: u64,
    /// The system is keeping key presses from every app (a password field has the keyboard).
    pub secure_input: bool,
    pub caps_routed: bool,
    pub error: String,
}

pub struct Core {
    engine: Engine,
    app: String,
    paused: bool,
    phys: BTreeSet<Key>,
    out_mods: u16,
    swallow_up: HashSet<Key>,
    commands: Vec<Command>,
    pointer: HashMap<Key, u64>,
    carry: [f32; 4],
    handled: u64,
    /// Set whenever something the interface shows has changed.
    pub changed: bool,
}

const POINTER_KEYS: std::ops::RangeInclusive<u16> = 0x125..=0x12C;

impl Core {
    pub fn new(profile: Profile) -> Core {
        Core {
            engine: Engine::new(profile),
            app: String::new(),
            paused: false,
            phys: BTreeSet::new(),
            out_mods: 0,
            swallow_up: HashSet::new(),
            commands: Vec::new(),
            pointer: HashMap::new(),
            carry: [0.0; 4],
            handled: 0,
            changed: true,
        }
    }

    pub fn profile(&self) -> &Profile {
        self.engine.profile()
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    /// Modifier keys held for the system, as `Mods` key bits (plus `Mods::FN`).
    pub fn out_mods(&self) -> u16 {
        self.out_mods
    }
    /// Modifier keys physically held.
    pub fn phys_mods(&self) -> u16 {
        self.phys.iter().fold(0, |m, k| m | k.mod_bit())
    }
    /// True when events that pass through need their modifier flags corrected.
    pub fn mods_differ(&self) -> bool {
        !self.paused && self.out_mods != self.phys_mods()
    }

    /// A physical key event. `can_rewrite(from, to)` says whether the platform can turn the
    /// event for one key into the event for another in place.
    pub fn event(&mut self, ev: KeyEvent, now: u64, can_rewrite: &dyn Fn(Key, Key) -> bool, out: &mut Vec<Emit>) -> Verdict {
        if ev.down {
            self.phys.insert(ev.key);
        } else {
            self.phys.remove(&ev.key);
        }
        self.changed = true;

        // The way out that no profile can take away: both Shift keys and Escape.
        let both_shifts = self.phys.contains(&Key::LEFT_SHIFT) && self.phys.contains(&Key::RIGHT_SHIFT);
        if ev.key == Key::ESCAPE && ev.down && !ev.repeat && both_shifts {
            self.set_paused(!self.paused, out);
            self.swallow_up.insert(Key::ESCAPE);
            return Verdict::Swallow;
        }
        if self.swallow_up.contains(&ev.key) {
            if !ev.down {
                self.swallow_up.remove(&ev.key);
            }
            return Verdict::Swallow;
        }
        if self.paused {
            return Verdict::Pass;
        }

        self.handled += 1;
        let mut o = Vec::new();
        self.engine.handle(ev, now, &mut o);
        let start = out.len();
        self.finish(o, out);
        if out.len() == start + 1 {
            if let Emit::Key { key, down, .. } = out[start] {
                if down == ev.down && !key.is_mouse() && !ev.key.is_mouse() {
                    if key == ev.key {
                        out.pop();
                        return Verdict::Pass;
                    }
                    if can_rewrite(ev.key, key) {
                        out.pop();
                        return Verdict::Rewrite(key);
                    }
                }
            }
        }
        Verdict::Swallow
    }

    /// A key pressed on the on-screen keyboard: treated like a physical key, and everything
    /// it leads to is emitted.
    pub fn press(&mut self, ev: KeyEvent, now: u64, out: &mut Vec<Emit>) {
        self.changed = true;
        if self.paused {
            if ev.key.is_modifier() {
                if ev.down {
                    self.out_mods |= ev.key.mod_bit();
                } else {
                    self.out_mods &= !ev.key.mod_bit();
                }
            }
            out.push(Emit::Key { key: ev.key, down: ev.down, mods: self.out_mods });
            return;
        }
        let mut o = Vec::new();
        self.engine.handle(ev, now, &mut o);
        self.finish(o, out);
    }

    pub fn tick(&mut self, now: u64, out: &mut Vec<Emit>) {
        if self.paused {
            return;
        }
        let mut o = Vec::new();
        self.engine.tick(now, &mut o);
        if !o.is_empty() {
            self.changed = true;
        }
        self.finish(o, out);
    }

    /// When `tick` is next needed.
    pub fn deadline(&self) -> Option<u64> {
        if self.paused {
            None
        } else {
            self.engine.next_deadline()
        }
    }

    fn finish(&mut self, outputs: Vec<Output>, out: &mut Vec<Emit>) {
        let delay = self.engine.profile().settings.type_delay_ms;
        let mut pause = false;
        for o in outputs {
            match o {
                Output::Key { key, down } => {
                    if POINTER_KEYS.contains(&key.0) {
                        if down {
                            self.pointer.entry(key).or_insert(u64::MAX);
                        } else {
                            self.pointer.remove(&key);
                        }
                        continue;
                    }
                    if key.is_modifier() {
                        if down {
                            self.out_mods |= key.mod_bit();
                        } else {
                            self.out_mods &= !key.mod_bit();
                        }
                    }
                    out.push(Emit::Key { key, down, mods: self.out_mods });
                }
                Output::Text(text) => {
                    if delay == 0 {
                        out.push(Emit::Text(text));
                    } else {
                        for c in text.chars() {
                            out.push(Emit::Text(c.to_string()));
                            out.push(Emit::Wait(delay));
                        }
                    }
                }
                Output::Wait(ms) => out.push(Emit::Wait(ms)),
                Output::Command(Command::Pause) => pause = true,
                Output::Command(Command::Locked(_)) => {}
                Output::Command(c) => self.commands.push(c),
            }
        }
        if pause {
            self.set_paused(true, out);
        }
    }

    pub fn set_profile(&mut self, profile: Profile, out: &mut Vec<Emit>) {
        self.release(out);
        self.engine = Engine::new(profile);
        let app = self.app.clone();
        let mut o = Vec::new();
        self.engine.set_app(&app, &mut o);
        self.finish(o, out);
        self.changed = true;
    }

    pub fn set_app(&mut self, app: &str, out: &mut Vec<Emit>) {
        self.app = app.to_string();
        let mut o = Vec::new();
        self.engine.set_app(app, &mut o);
        self.finish(o, out);
        self.changed = true;
    }

    pub fn set_paused(&mut self, on: bool, out: &mut Vec<Emit>) {
        if on == self.paused {
            return;
        }
        if on {
            self.release(out);
            self.paused = true;
        } else {
            self.paused = false;
            // Whatever is physically down now is what the system believes too.
            self.out_mods = self.phys_mods();
        }
        self.changed = true;
    }

    /// Swallow every key, for cleaning the keyboard. The panic chord still gets out.
    pub fn set_locked(&mut self, on: bool, out: &mut Vec<Emit>) {
        if self.paused {
            return;
        }
        let mut o = Vec::new();
        self.engine.set_locked(on, &mut o);
        self.finish(o, out);
        self.changed = true;
    }

    /// Let go of everything held for the system.
    pub fn release(&mut self, out: &mut Vec<Emit>) {
        let mut o = Vec::new();
        self.engine.release_all(&mut o);
        self.finish(o, out);
        self.pointer.clear();
        // Keys still physically down keep their meaning for the system.
        self.out_mods = 0;
    }

    pub fn has_commands(&self) -> bool {
        !self.commands.is_empty()
    }
    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    pub fn pointer_active(&self) -> bool {
        !self.pointer.is_empty()
    }

    /// Movement since the last step. Call about sixty times a second while
    /// `pointer_active`; `dt` is the time since the last call in milliseconds.
    pub fn pointer_step(&mut self, now: u64, dt: u32) -> Motion {
        let s = &self.engine.profile().settings;
        let (speed, accel, wheel) = (s.pointer_speed as f32, s.pointer_accel_ms as f32, s.wheel_speed as f32);
        let mut v = [0.0f32; 4];
        for (key, since) in self.pointer.iter_mut() {
            if *since == u64::MAX {
                *since = now;
            }
            let held = now.saturating_sub(*since) as f32;
            let ramp = if accel <= 0.0 { 1.0 } else { 0.25 + 0.75 * (held / accel).min(1.0) };
            let seconds = dt as f32 / 1000.0;
            match key.0 {
                0x125 => v[3] += wheel * 120.0 * seconds,
                0x126 => v[3] -= wheel * 120.0 * seconds,
                0x127 => v[2] -= wheel * 120.0 * seconds,
                0x128 => v[2] += wheel * 120.0 * seconds,
                0x129 => v[1] -= speed * ramp * seconds,
                0x12A => v[1] += speed * ramp * seconds,
                0x12B => v[0] -= speed * ramp * seconds,
                _ => v[0] += speed * ramp * seconds,
            }
        }
        let mut whole = [0i32; 4];
        for i in 0..4 {
            self.carry[i] += v[i];
            whole[i] = self.carry[i].trunc() as i32;
            self.carry[i] -= whole[i] as f32;
        }
        if self.pointer.is_empty() {
            self.carry = [0.0; 4];
        }
        Motion { dx: whole[0], dy: whole[1], wheel_x: whole[2], wheel_y: whole[3] }
    }

    pub fn snapshot(&self) -> Snapshot {
        let n = self.engine.profile().layers.len();
        Snapshot {
            running: false,
            paused: self.paused,
            locked: self.engine.is_locked(),
            caps_word: self.engine.caps_word_on(),
            layers: (0..n).map(|i| self.engine.layer_is_on(i)).collect(),
            physical: self.phys.iter().copied().collect(),
            outputs: self.engine.held_outputs(),
            handled: self.handled,
            secure_input: false,
            caps_routed: false,
            error: String::new(),
        }
    }
}

/// The modifier keys in a `Mods` key mask that are of one kind, either side.
pub fn has_kind(mods: u16, kind: u16) -> bool {
    let (l, r) = match kind {
        Mods::CTRL => (0x01, 0x10),
        Mods::SHIFT => (0x02, 0x20),
        Mods::ALT => (0x04, 0x40),
        _ => (0x08, 0x80),
    };
    mods & (l | r) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(text: &str) -> Profile {
        Profile::parse(text).expect("profile")
    }
    fn any(_: Key, _: Key) -> bool {
        true
    }
    fn key(name: &str) -> Key {
        Key::from_name(name).expect("key")
    }

    #[test]
    fn plain_keys_pass_and_remaps_rewrite() {
        let mut c = Core::new(profile(r#"{"wikkey":1,"name":"t","layers":[{"name":"base","keys":{"a":"b","f17":"none"}}]}"#));
        let mut out = Vec::new();
        assert_eq!(c.event(KeyEvent::down(key("q")), 0, &any, &mut out), Verdict::Pass);
        assert_eq!(c.event(KeyEvent::up(key("q")), 5, &any, &mut out), Verdict::Pass);
        assert_eq!(c.event(KeyEvent::down(key("a")), 10, &any, &mut out), Verdict::Rewrite(key("b")));
        assert_eq!(c.event(KeyEvent::up(key("a")), 15, &any, &mut out), Verdict::Rewrite(key("b")));
        assert_eq!(c.event(KeyEvent::down(key("f17")), 20, &any, &mut out), Verdict::Swallow);
        assert_eq!(c.event(KeyEvent::up(key("f17")), 25, &any, &mut out), Verdict::Swallow);
        assert!(out.is_empty());
    }

    #[test]
    fn a_platform_that_cannot_rewrite_gets_an_emit() {
        let mut c = Core::new(profile(r#"{"wikkey":1,"name":"t","layers":[{"name":"base","keys":{"a":"b"}}]}"#));
        let mut out = Vec::new();
        let never = |_: Key, _: Key| false;
        assert_eq!(c.event(KeyEvent::down(key("a")), 0, &never, &mut out), Verdict::Swallow);
        assert_eq!(out, vec![Emit::Key { key: key("b"), down: true, mods: 0 }]);
    }

    #[test]
    fn modifiers_are_tracked_for_the_flags() {
        let mut c = Core::new(profile(r#"{"wikkey":1,"name":"t","layers":[{"name":"base","keys":{"left_control":"left_command"}}]}"#));
        let mut out = Vec::new();
        let v = c.event(KeyEvent::down(Key::LEFT_CONTROL), 0, &any, &mut out);
        assert_eq!(v, Verdict::Rewrite(Key::LEFT_COMMAND));
        assert_eq!(c.out_mods(), Key::LEFT_COMMAND.mod_bit());
        assert_eq!(c.phys_mods(), Key::LEFT_CONTROL.mod_bit());
        assert!(c.mods_differ());
        c.event(KeyEvent::up(Key::LEFT_CONTROL), 5, &any, &mut out);
        assert_eq!(c.out_mods(), 0);
        assert!(!c.mods_differ());
    }

    #[test]
    fn both_shifts_and_escape_pause_and_resume() {
        let mut c = Core::new(profile(r#"{"wikkey":1,"name":"t","layers":[{"name":"base","keys":{"a":"none"}}]}"#));
        let mut out = Vec::new();
        c.event(KeyEvent::down(Key::LEFT_SHIFT), 0, &any, &mut out);
        c.event(KeyEvent::down(Key::RIGHT_SHIFT), 1, &any, &mut out);
        assert_eq!(c.event(KeyEvent::down(Key::ESCAPE), 2, &any, &mut out), Verdict::Swallow);
        assert!(c.paused());
        assert_eq!(c.event(KeyEvent::up(Key::ESCAPE), 3, &any, &mut out), Verdict::Swallow);
        c.event(KeyEvent::up(Key::LEFT_SHIFT), 4, &any, &mut out);
        c.event(KeyEvent::up(Key::RIGHT_SHIFT), 5, &any, &mut out);
        // Paused: the disabled key works again.
        assert_eq!(c.event(KeyEvent::down(key("a")), 6, &any, &mut out), Verdict::Pass);
        assert_eq!(c.event(KeyEvent::up(key("a")), 7, &any, &mut out), Verdict::Pass);
        c.event(KeyEvent::down(Key::LEFT_SHIFT), 8, &any, &mut out);
        c.event(KeyEvent::down(Key::RIGHT_SHIFT), 9, &any, &mut out);
        c.event(KeyEvent::down(Key::ESCAPE), 10, &any, &mut out);
        assert!(!c.paused());
    }

    #[test]
    fn locked_keyboard_swallows_until_the_chord() {
        let mut c = Core::new(profile(r#"{"wikkey":1,"name":"t","layers":[{"name":"base","keys":{}}]}"#));
        let mut out = Vec::new();
        c.set_locked(true, &mut out);
        assert!(c.snapshot().locked);
        assert_eq!(c.event(KeyEvent::down(key("a")), 0, &any, &mut out), Verdict::Swallow);
        assert_eq!(c.event(KeyEvent::up(key("a")), 1, &any, &mut out), Verdict::Swallow);
        c.event(KeyEvent::down(Key::LEFT_SHIFT), 2, &any, &mut out);
        c.event(KeyEvent::down(Key::RIGHT_SHIFT), 3, &any, &mut out);
        c.event(KeyEvent::down(Key::ESCAPE), 4, &any, &mut out);
        assert!(c.paused());
        assert!(!c.snapshot().locked);
    }

    #[test]
    fn pointer_keys_move_with_a_ramp() {
        let mut c = Core::new(profile(
            r#"{"wikkey":1,"name":"t","settings":{"pointer_speed":1000,"pointer_accel_ms":0},"layers":[{"name":"base","keys":{"l":"pointer_right","k":"wheel_up"}}]}"#,
        ));
        let mut out = Vec::new();
        assert_eq!(c.event(KeyEvent::down(key("l")), 0, &any, &mut out), Verdict::Swallow);
        assert!(out.is_empty());
        assert!(c.pointer_active());
        let m = c.pointer_step(0, 16);
        assert_eq!((m.dx, m.dy), (16, 0));
        c.event(KeyEvent::up(key("l")), 20, &any, &mut out);
        assert!(!c.pointer_active());
        c.event(KeyEvent::down(key("k")), 30, &any, &mut out);
        let m = c.pointer_step(30, 1000);
        assert_eq!(m.wheel_y, 12 * 120);
    }

    #[test]
    fn typed_text_can_be_slowed_down() {
        let mut c = Core::new(profile(
            r#"{"wikkey":1,"name":"t","settings":{"type_delay_ms":7},"layers":[{"name":"base","keys":{"f17":{"text":"ab"}}}]}"#,
        ));
        let mut out = Vec::new();
        c.event(KeyEvent::down(key("f17")), 0, &any, &mut out);
        assert_eq!(out, vec![Emit::Text("a".into()), Emit::Wait(7), Emit::Text("b".into()), Emit::Wait(7)]);
    }
}
