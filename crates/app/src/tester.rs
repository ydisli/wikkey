//! The "Try" view: the profile run on keys pressed in the window, with nothing sent to the
//! system. It keeps a short list of what the last presses led to and forgets the rest.

use std::collections::VecDeque;
use wikkey_core::{Command, Engine, Flavor, Key, KeyEvent, Output, Profile};

pub struct Tester {
    engine: Engine,
    of: Profile,
    pub held: Vec<Key>,
    pub log: VecDeque<(String, String)>,
}

impl Tester {
    pub fn new(profile: Profile) -> Tester {
        Tester { engine: Engine::new(profile.clone()), of: profile, held: Vec::new(), log: VecDeque::new() }
    }

    /// Starts over when the profile was edited.
    pub fn set_profile(&mut self, profile: &Profile) {
        if *profile != self.of {
            *self = Tester::new(profile.clone());
        }
    }

    pub fn clear(&mut self) {
        *self = Tester::new(self.of.clone());
    }

    pub fn key(&mut self, key: Key, down: bool, repeat: bool, now: u64, flavor: Flavor) {
        if down && !repeat && !self.held.contains(&key) {
            self.held.push(key);
        }
        if !down {
            self.held.retain(|k| *k != key);
        }
        let mut out = Vec::new();
        self.engine.handle(KeyEvent { key, down, repeat }, now, &mut out);
        if repeat && out.is_empty() {
            return;
        }
        let what = format!("{} {}", key.title(flavor), if repeat { "repeats" } else if down { "down" } else { "up" });
        self.note(what, &out, flavor);
    }

    pub fn tick(&mut self, now: u64, flavor: Flavor) {
        let mut out = Vec::new();
        self.engine.tick(now, &mut out);
        if !out.is_empty() {
            self.note("A moment later".to_string(), &out, flavor);
        }
    }

    pub fn deadline(&self) -> Option<u64> {
        self.engine.next_deadline()
    }
    pub fn outputs(&self) -> Vec<Key> {
        self.engine.held_outputs()
    }
    pub fn layer_on(&self, index: usize) -> bool {
        self.engine.layer_is_on(index)
    }
    pub fn layers(&self) -> Vec<bool> {
        (0..self.of.layers.len()).map(|i| self.engine.layer_is_on(i)).collect()
    }

    fn note(&mut self, what: String, out: &[Output], flavor: Flavor) {
        let mut parts: Vec<String> = Vec::new();
        let mut i = 0;
        while i < out.len() {
            match &out[i] {
                Output::Key { key, down: true } if matches!(out.get(i + 1), Some(Output::Key { key: k, down: false }) if k == key) => {
                    parts.push(format!("{} tapped", key.title(flavor)));
                    i += 1;
                }
                Output::Key { key, down } => parts.push(format!("{} {}", key.title(flavor), if *down { "down" } else { "up" })),
                Output::Text(t) => parts.push(format!("types \u{201C}{t}\u{201D}")),
                Output::Wait(ms) => parts.push(format!("waits {ms} ms")),
                Output::Command(c) => parts.push(match c {
                    Command::Profile(n) => format!("switches to profile {n}"),
                    Command::NextProfile => "switches to the next profile".into(),
                    Command::Pause => "pauses Wikkey".into(),
                    Command::OnScreen => "shows or hides the on-screen keyboard".into(),
                    Command::Locked(true) => "locks the keyboard".into(),
                    Command::Locked(false) => "unlocks the keyboard".into(),
                }),
            }
            i += 1;
        }
        let result = if parts.is_empty() { "nothing".to_string() } else { parts.join(", ") };
        self.log.push_front((what, result));
        self.log.truncate(14);
    }
}
