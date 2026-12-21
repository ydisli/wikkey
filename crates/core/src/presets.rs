//! Profiles that ship with Wikkey. Each is an ordinary profile file from the `profiles`
//! folder of the repository, so they double as examples of the format.

use crate::profile::Profile;

pub struct Preset {
    pub file: &'static str,
    pub text: &'static str,
    /// Where the preset is meant to be used: "mac", "windows" or "any".
    pub home: &'static str,
}

macro_rules! preset {
    ($file:literal, $home:literal) => {
        Preset { file: $file, text: include_str!(concat!("../../../profiles/", $file)), home: $home }
    };
}

pub static PRESETS: &[Preset] = &[
    preset!("windows-habits-on-a-mac.json", "mac"),
    preset!("pc-keyboard-on-a-mac.json", "mac"),
    preset!("mac-habits-on-windows.json", "windows"),
    preset!("mac-habits-on-windows-apple-keyboard.json", "windows"),
    preset!("apple-keyboard-on-windows.json", "windows"),
    preset!("caps-lock-escape-and-control.json", "any"),
    preset!("hyper-key.json", "any"),
    preset!("arrows-under-the-right-hand.json", "any"),
    preset!("home-row-modifiers.json", "any"),
    preset!("one-handed-typing.json", "any"),
    preset!("number-pad-on-letters.json", "any"),
    preset!("european-letters.json", "any"),
    preset!("turkish-letters.json", "any"),
    preset!("games.json", "any"),
];

impl Preset {
    pub fn profile(&self) -> Profile {
        Profile::parse(self.text).unwrap_or_else(|e| panic!("bundled profile {} is broken: {e}", self.file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Engine, KeyEvent, Output};
    use crate::key::Key;

    #[test]
    fn every_preset_loads_cleanly() {
        for p in PRESETS {
            let profile = Profile::parse(p.text).unwrap_or_else(|e| panic!("{}: {e}", p.file));
            assert!(profile.problems().is_empty(), "{}: {:?}", p.file, profile.problems());
            assert!(!profile.name.is_empty() && !profile.description.is_empty(), "{}", p.file);
            assert_eq!(Profile::parse(&profile.to_text()).unwrap(), profile, "{}", p.file);
        }
    }

    fn run(file: &str, events: &[(&str, bool)]) -> String {
        let preset = PRESETS.iter().find(|p| p.file == file).unwrap();
        let mut e = Engine::new(preset.profile());
        let mut out = Vec::new();
        let mut now = 0;
        for (name, down) in events {
            now += 20;
            e.handle(KeyEvent { key: Key::from_name(name).unwrap(), down: *down, repeat: false }, now, &mut out);
        }
        e.tick(now + 1000, &mut out);
        out.iter()
            .map(|o| match o {
                Output::Key { key, down } => format!("{}{}", if *down { '+' } else { '-' }, key.name()),
                Output::Text(t) => format!("text:{t}"),
                other => format!("{other:?}"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn windows_habits_copy_and_switch() {
        let f = "windows-habits-on-a-mac.json";
        assert_eq!(
            run(f, &[("left_control", true), ("c", true), ("c", false), ("v", true), ("v", false), ("left_control", false)]),
            "+left_control -left_control +left_command +c -c +v -v -left_command"
        );
        assert_eq!(
            run(f, &[("left_alt", true), ("tab", true), ("tab", false), ("tab", true), ("tab", false), ("left_alt", false)]),
            "+left_alt -left_alt +left_command +tab -tab +tab -tab -left_command"
        );
        assert_eq!(run(f, &[("left_shift", true), ("end", true), ("end", false), ("left_shift", false)]),
            "+left_shift +left_command +right -right -left_command -left_shift");
    }

    #[test]
    fn mac_habits_copy_and_search() {
        let f = "mac-habits-on-windows.json";
        assert_eq!(
            run(f, &[("left_alt", true), ("c", true), ("c", false), ("left_alt", false)]),
            "+left_alt -left_alt +left_control +c -c -left_control"
        );
        assert_eq!(
            run(f, &[("left_alt", true), ("space", true), ("space", false), ("left_alt", false)]),
            "+left_alt -left_alt +left_command -left_command"
        );
    }

    #[test]
    fn letters_layer_types_text() {
        assert_eq!(
            run("turkish-letters.json", &[("right_alt", true), ("g", true), ("g", false), ("left_shift", true), ("s", true), ("s", false), ("left_shift", false), ("right_alt", false)]),
            "text:ğ +left_shift text:Ş -left_shift"
        );
    }
}
