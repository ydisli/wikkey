use super::*;
use crate::profile::Profile;

struct T {
    e: Engine,
    now: u64,
    log: Vec<Output>,
}

fn key(name: &str) -> Key {
    Key::from_name(name).unwrap_or_else(|| panic!("no key {name}"))
}

fn t(json: &str) -> T {
    let text = format!("{{\"wikkey\":1,{json}}}");
    let p = Profile::parse(&text).unwrap_or_else(|e| panic!("{e}"));
    assert!(p.problems().is_empty(), "{:?}", p.problems());
    T { e: Engine::new(p), now: 1000, log: Vec::new() }
}

fn base(keys: &str) -> T {
    t(&format!("\"layers\":[{{\"name\":\"Base\",\"keys\":{{{keys}}}}}]"))
}

impl T {
    fn down(&mut self, name: &str) -> &mut Self {
        self.e.handle(KeyEvent::down(key(name)), self.now, &mut self.log);
        self
    }
    fn up(&mut self, name: &str) -> &mut Self {
        self.e.handle(KeyEvent::up(key(name)), self.now, &mut self.log);
        self
    }
    fn rep(&mut self, name: &str) -> &mut Self {
        self.e.handle(KeyEvent { key: key(name), down: true, repeat: true }, self.now, &mut self.log);
        self
    }
    fn tap(&mut self, name: &str) -> &mut Self {
        self.down(name).wait(10).up(name).wait(10)
    }
    /// Lets time pass, ticking at every deadline on the way as the hook's timer does.
    fn wait(&mut self, ms: u64) -> &mut Self {
        let target = self.now + ms;
        for _ in 0..10_000 {
            match self.e.next_deadline() {
                Some(d) if d <= target => {
                    self.now = self.now.max(d);
                    self.e.tick(self.now, &mut self.log);
                    if self.e.next_deadline() == Some(d) {
                        self.now += 1;
                    }
                }
                _ => break,
            }
        }
        self.now = target;
        self.e.tick(self.now, &mut self.log);
        self
    }
    /// What came out since the last call, as "+key" for down and "-key" for up.
    fn got(&mut self) -> String {
        let parts: Vec<String> = self
            .log
            .drain(..)
            .map(|o| match o {
                Output::Key { key, down } => format!("{}{}", if down { '+' } else { '-' }, key.name()),
                Output::Text(s) => format!("text:{s}"),
                Output::Wait(ms) => format!("wait:{ms}"),
                Output::Command(c) => format!("cmd:{c:?}"),
            })
            .collect();
        parts.join(" ")
    }
}

#[test]
fn untouched_keys_pass_through() {
    let mut t = base("");
    assert_eq!(t.down("a").up("a").got(), "+a -a");
    assert_eq!(t.down("left_shift").down("a").up("a").up("left_shift").got(), "+left_shift +a -a -left_shift");
    assert_eq!(t.e.next_deadline(), None);
}

#[test]
fn remap_and_disable() {
    let mut t = base(r#""a":"b","right_command":"none","caps_lock":"left_control","f5":"cmd+shift+4""#);
    assert_eq!(t.tap("a").got(), "+b -b");
    assert_eq!(t.tap("right_command").got(), "");
    assert_eq!(t.down("caps_lock").down("c").up("c").up("caps_lock").got(), "+left_control +c -c -left_control");
    assert_eq!(t.tap("f5").got(), "+left_shift +left_command +4 -4 -left_command -left_shift");
}

const CAPS: &str = r#""caps_lock":{"tap":"escape","hold":"left_control"}"#;

#[test]
fn tap_and_hold() {
    let mut t = base(CAPS);
    assert_eq!(t.down("caps_lock").wait(50).got(), "");
    assert_eq!(t.up("caps_lock").got(), "+escape -escape");
    assert_eq!(t.down("caps_lock").wait(199).got(), "");
    assert_eq!(t.wait(1).got(), "+left_control");
    assert_eq!(t.down("c").up("c").got(), "+c -c");
    assert_eq!(t.up("caps_lock").got(), "-left_control");
}

#[test]
fn tap_and_hold_keeps_typing_order() {
    let mut t = base(CAPS);
    t.down("caps_lock").wait(20).down("a").wait(20);
    assert_eq!(t.got(), "", "nothing is decided yet");
    assert_eq!(t.up("caps_lock").wait(5).up("a").got(), "+escape -escape +a -a");
}

#[test]
fn hold_on_other_key_press() {
    let mut t = t(&format!(
        "\"settings\":{{\"hold_mode\":\"on_other_press\"}},\"layers\":[{{\"name\":\"Base\",\"keys\":{{{CAPS}}}}}]"
    ));
    assert_eq!(t.down("caps_lock").wait(20).down("a").got(), "+left_control +a");
    assert_eq!(t.up("a").up("caps_lock").got(), "-a -left_control");
}

#[test]
fn hold_on_other_key_release() {
    let mut t = t(&format!(
        "\"settings\":{{\"hold_mode\":\"on_other_release\"}},\"layers\":[{{\"name\":\"Base\",\"keys\":{{{CAPS}}}}}]"
    ));
    assert_eq!(t.down("caps_lock").wait(20).down("a").wait(20).got(), "");
    assert_eq!(t.up("a").got(), "+left_control +a -a");
    assert_eq!(t.up("caps_lock").got(), "-left_control");
    // Rolling over (the other key is still down at release) stays a tap.
    assert_eq!(t.down("caps_lock").wait(20).down("a").wait(20).up("caps_lock").up("a").got(), "+escape -escape +a -a");
}

#[test]
fn retro_and_quick_tap() {
    let mut t = t(&format!(
        "\"settings\":{{\"retro_tap\":true,\"quick_tap_ms\":150}},\"layers\":[{{\"name\":\"Base\",\"keys\":{{{CAPS}}}}}]"
    ));
    assert_eq!(t.down("caps_lock").wait(300).up("caps_lock").got(), "+left_control -left_control +escape -escape");
    t.wait(1000);
    assert_eq!(t.down("caps_lock").wait(300).tap("a").up("caps_lock").got(), "+left_control +a -a -left_control");
    t.wait(1000);
    // Tap, then press again at once and hold: the tap key is held, so it can repeat.
    assert_eq!(t.tap("caps_lock").got(), "+escape -escape");
    assert_eq!(t.down("caps_lock").wait(400).got(), "+escape +escape +escape");
    assert_eq!(t.up("caps_lock").got(), "-escape");
}

const WIN: &str = r#""shortcuts":[
    {"from":"ctrl+c","to":"cmd+c","except":["com.apple.Terminal"]},
    {"from":"ctrl+z","to":"cmd+z"},
    {"from":"alt+tab","to":"cmd+tab"},
    {"from":"ctrl+left","to":"alt+left"},
    {"from":"ctrl+shift+left","to":"f1"},
    {"from":"alt+f4","to":"cmd+q","exact":true},
    {"from":"home","to":"cmd+left"},
    {"from":"ctrl+tab","to":"ctrl+shift+tab"},
    {"from":"ctrl+m","to":{"macro":["a",{"wait":5},"shift+b"]}},
    {"from":"ctrl+d","to":"none"}
]"#;

#[test]
fn shortcut_translation() {
    let mut t = t(WIN);
    assert_eq!(t.down("left_control").got(), "+left_control");
    assert_eq!(t.down("c").got(), "-left_control +left_command +c");
    assert_eq!(t.up("c").got(), "-c");
    assert_eq!(t.up("left_control").got(), "-left_command");
    // An unrelated key puts the real modifier back.
    assert_eq!(t.down("left_control").down("c").up("c").got(), "+left_control -left_control +left_command +c -c");
    assert_eq!(t.down("x").got(), "-left_command +left_control +x");
    assert_eq!(t.up("x").up("left_control").got(), "-x -left_control");
    assert!(t.e.held_outputs().is_empty());
}

#[test]
fn shortcut_keeps_modifier_between_presses() {
    // Alt+Tab must hold Command down across several Tab presses, or the app switcher closes.
    let mut t = t(WIN);
    assert_eq!(t.down("left_alt").down("tab").up("tab").got(), "+left_alt -left_alt +left_command +tab -tab");
    assert_eq!(t.down("tab").up("tab").got(), "+tab -tab");
    assert_eq!(t.up("left_alt").got(), "-left_command");
}

#[test]
fn shortcut_carries_other_modifiers() {
    let mut t = t(WIN);
    t.down("right_control").down("left_shift");
    assert_eq!(t.got(), "+right_control +left_shift");
    assert_eq!(t.down("z").got(), "-right_control +left_command +z");
    assert_eq!(t.up("z").up("left_shift").up("right_control").got(), "-z -left_shift -left_command");
}

#[test]
fn shortcut_most_specific_rule_and_exact() {
    let mut t = t(WIN);
    t.down("left_control").down("left_shift").got();
    assert_eq!(t.down("left").got(), "-left_control -left_shift +f1");
    assert_eq!(t.up("left").up("left_shift").up("left_control").got(), "-f1");
    assert_eq!(t.down("left_control").down("left").up("left").up("left_control").got(),
        "+left_control -left_control +left_alt +left -left -left_alt");
    // exact: Alt+F4 matches, Alt+Shift+F4 does not.
    assert_eq!(t.down("left_alt").down("f4").up("f4").up("left_alt").got(),
        "+left_alt -left_alt +left_command +q -q -left_command");
    assert_eq!(t.down("left_alt").down("left_shift").down("f4").up("f4").up("left_shift").up("left_alt").got(),
        "+left_alt +left_shift +f4 -f4 -left_shift -left_alt");
}

#[test]
fn shortcut_without_modifiers_and_with_kept_modifier() {
    let mut t = t(WIN);
    assert_eq!(t.tap("home").got(), "+left_command +left -left -left_command");
    assert_eq!(t.down("left_control").down("tab").up("tab").up("left_control").got(),
        "+left_control +left_shift +tab -tab -left_control -left_shift");
}

#[test]
fn shortcut_scope_macro_and_disable() {
    let mut t = t(WIN);
    t.e.set_app("com.apple.Terminal", &mut t.log);
    assert_eq!(t.down("left_control").down("c").up("c").up("left_control").got(), "+left_control +c -c -left_control");
    t.e.set_app("com.example.Editor", &mut t.log);
    assert_eq!(t.down("left_control").down("c").up("c").up("left_control").got(),
        "+left_control -left_control +left_command +c -c -left_command");
    // A macro runs with the triggering modifier lifted, then puts it back.
    assert_eq!(t.down("left_control").down("m").got(),
        "+left_control -left_control +a -a wait:5 +left_shift +b -b -left_shift +left_control");
    assert_eq!(t.up("m").down("d").up("d").up("left_control").got(), "-left_control +left_control -left_control");
    assert!(t.e.held_outputs().is_empty());
}

const LAYERS: &str = r#""layers":[
    {"name":"Base","keys":{
        "space":{"tap":"space","hold":{"layer":"Nav"}},
        "f1":{"toggle_layer":"Nav"}, "f2":{"oneshot_layer":"Nav"}, "f3":{"to_layer":"Game"}, "f4":{"to_layer":"Base"},
        "q":"w"}},
    {"name":"Nav","keys":{"h":"left","l":"right","q":"transparent","x":"none"}},
    {"name":"Game","block":true,"keys":{"w":"up","escape":{"to_layer":"Base"}}},
    {"name":"Term","apps":["com.apple.Terminal"],"keys":{"a":"b"}}
]"#;

#[test]
fn layers() {
    let mut t = t(LAYERS);
    assert_eq!(t.tap("space").got(), "+space -space");
    assert_eq!(t.down("space").wait(250).tap("h").tap("q").tap("x").tap("z").got(), "+left -left +w -w +z -z");
    // A key pressed on a layer is released as what it was, even after the layer is gone.
    assert_eq!(t.down("l").up("space").up("l").got(), "+right -right");
    assert_eq!(t.tap("h").got(), "+h -h");
    assert_eq!(t.tap("f1").tap("h").tap("f1").tap("h").got(), "+left -left +h -h");
    assert_eq!(t.tap("f2").tap("h").tap("h").got(), "+left -left +h -h");
    assert_eq!(t.tap("f3").tap("w").tap("a").tap("left_shift").got(), "+up -up");
    assert!(t.e.layer_is_on(2));
    assert_eq!(t.tap("escape").tap("a").got(), "+a -a");
    t.e.set_app("com.apple.Terminal", &mut t.log);
    assert_eq!(t.tap("a").got(), "+b -b");
    assert_eq!(t.e.effective(key("a")), Action::Key(key("b")));
}

#[test]
fn oneshot_layer_times_out() {
    let mut t = t(LAYERS);
    assert_eq!(t.tap("f2").wait(4000).tap("h").got(), "+h -h");
}

#[test]
fn combinations() {
    let mut t = t(r#""combos":[{"keys":["j","k"],"to":"escape"},{"keys":["left_shift","right_shift"],"to":"caps_word"}]"#);
    assert_eq!(t.down("j").wait(10).down("k").got(), "+escape");
    assert_eq!(t.up("j").got(), "-escape");
    assert_eq!(t.up("k").got(), "");
    assert_eq!(t.down("j").wait(39).got(), "");
    assert_eq!(t.wait(1).got(), "+j");
    assert_eq!(t.up("j").got(), "-j");
    assert_eq!(t.down("j").wait(5).down("l").got(), "+j +l");
    assert_eq!(t.up("j").up("l").got(), "-j -l");
    assert_eq!(t.down("j").wait(5).up("j").got(), "+j -j");
    assert_eq!(t.down("a").up("a").got(), "+a -a");
    t.down("left_shift").down("right_shift").up("left_shift").up("right_shift");
    assert_eq!(t.got(), "");
    assert!(t.e.caps_word_on());
}

#[test]
fn caps_word() {
    let mut t = base(r#""f1":"caps_word""#);
    t.tap("f1");
    assert_eq!(t.tap("a").got(), "+left_shift +a -left_shift -a");
    assert_eq!(t.tap("minus").tap("1").got(), "+left_shift +minus -left_shift -minus +1 -1");
    assert_eq!(t.tap("space").tap("a").got(), "+space -space +a -a");
    t.tap("f1").wait(6000);
    assert_eq!(t.tap("a").got(), "+a -a");
}

#[test]
fn sticky_modifiers() {
    let mut t = base(r#""f1":{"sticky":"left_shift"},"f2":{"sticky":"left_control"}"#);
    assert_eq!(t.tap("f1").got(), "+left_shift");
    assert_eq!(t.down("a").got(), "+a -left_shift");
    assert_eq!(t.up("a").tap("a").got(), "-a +a -a");
    // Held with another key it is an ordinary modifier.
    assert_eq!(t.down("f1").tap("a").up("f1").tap("a").got(), "+left_shift +a -a -left_shift +a -a");
    // Two stickies stack; a double tap locks; a third tap unlocks.
    assert_eq!(t.tap("f1").tap("f2").tap("a").got(), "+left_shift +left_control +a -left_control -left_shift -a");
    assert_eq!(t.tap("f1").tap("f1").tap("a").tap("b").got(), "+left_shift +a -a +b -b");
    assert_eq!(t.tap("f1").tap("a").got(), "-left_shift +a -a");
    // It lets go by itself.
    assert_eq!(t.tap("f1").wait(3100).got(), "+left_shift -left_shift");
    assert!(t.e.held_outputs().is_empty());
}

#[test]
fn every_modifier_sticky() {
    let mut t = t(r#""settings":{"sticky_modifiers":true},"shortcuts":[{"from":"ctrl+c","to":"cmd+c"}]"#);
    assert_eq!(t.tap("left_control").got(), "+left_control");
    assert_eq!(t.tap("c").got(), "-left_control +left_command +c -left_command -c");
    assert!(t.e.held_outputs().is_empty());
}

#[test]
fn text_and_macros() {
    let mut t = base(r#""f1":{"text":"ğ","shift":"Ğ"},"f2":{"macro":["cmd+c",{"wait":50},{"text":"hi"},{"down":"a"},{"up":"a"}]}"#);
    assert_eq!(t.tap("f1").got(), "text:ğ");
    assert_eq!(t.down("right_shift").tap("f1").up("right_shift").got(), "+right_shift text:Ğ -right_shift");
    assert_eq!(t.tap("f2").got(), "+left_command +c -c -left_command wait:50 text:hi +a -a");
    assert_eq!(t.down("left_alt").tap("f2").up("left_alt").got(),
        "+left_alt -left_alt +left_command +c -c -left_command wait:50 text:hi +a -a +left_alt -left_alt");
}

#[test]
fn tap_counts() {
    let mut t = base(r#""f1":{"taps":["a","b","c"]}"#);
    assert_eq!(t.tap("f1").got(), "");
    assert_eq!(t.wait(250).got(), "+a -a");
    assert_eq!(t.tap("f1").tap("f1").wait(250).got(), "+b -b");
    assert_eq!(t.tap("f1").tap("f1").down("f1").got(), "+c");
    assert_eq!(t.up("f1").got(), "-c");
    // Another key settles it at once.
    assert_eq!(t.tap("f1").tap("x").got(), "+a -a +x -x");
    // Held on the second press.
    assert_eq!(t.tap("f1").down("f1").wait(210).got(), "+b");
    assert_eq!(t.up("f1").got(), "-b");
}

#[test]
fn lock_keyboard() {
    let mut t = base(r#""f1":"lock_keyboard""#);
    t.down("a");
    assert_eq!(t.tap("f1").got(), "+a -a cmd:Locked(true)");
    assert!(t.e.is_locked());
    assert_eq!(t.up("a").tap("b").tap("left_shift").got(), "");
    assert_eq!(t.tap("f1").tap("b").got(), "cmd:Locked(false) +b -b");
}

#[test]
fn toggle_and_turbo() {
    let mut t = base(r#""f1":{"toggle":"w"},"f2":{"turbo":"space","ms":50}"#);
    assert_eq!(t.tap("f1").got(), "+w");
    assert_eq!(t.tap("f1").got(), "-w");
    assert_eq!(t.down("f2").wait(120).got(), "+space -space +space -space +space -space");
    assert_eq!(t.up("f2").wait(200).got(), "");
}

#[test]
fn repeat_modes() {
    let mut t = base(r#""a":"b""#);
    assert_eq!(t.down("a").rep("a").rep("a").up("a").got(), "+b +b +b -b");
    let mut t = t_settings(r#""repeat":"off""#, r#""a":"b""#);
    assert_eq!(t.down("a").rep("a").wait(1000).up("a").got(), "+b -b");
    let mut t = t_settings(r#""repeat":"custom","repeat_delay_ms":100,"repeat_rate_ms":20,"no_repeat":["escape"]"#, "");
    assert_eq!(t.down("a").rep("a").wait(99).got(), "+a");
    assert_eq!(t.wait(41).got(), "+a +a +a");
    assert_eq!(t.up("a").wait(100).got(), "-a");
    assert_eq!(t.down("escape").wait(500).up("escape").got(), "+escape -escape");
    // A modifier key given an ordinary key's job has no system repeat, so the engine repeats it.
    let mut t = base(r#""right_command":"backspace""#);
    assert_eq!(t.down("right_command").wait(349).got(), "+backspace");
    assert_eq!(t.wait(1).got(), "+backspace");
    assert_eq!(t.up("right_command").wait(100).got(), "-backspace");
}

fn t_settings(settings: &str, keys: &str) -> T {
    t(&format!("\"settings\":{{{settings}}},\"layers\":[{{\"name\":\"Base\",\"keys\":{{{keys}}}}}]"))
}

#[test]
fn debounce() {
    let mut t = t_settings(r#""debounce_ms":30"#, "");
    assert_eq!(t.down("a").wait(50).up("a").wait(5).down("a").wait(5).up("a").got(), "+a -a");
    assert_eq!(t.wait(40).down("a").up("a").got(), "+a -a");
}

#[test]
fn opposing_keys() {
    let mut t = t_settings(r#""opposing":[["a","d"]]"#, "");
    assert_eq!(t.down("a").down("d").got(), "+a -a +d");
    assert_eq!(t.up("d").got(), "-d +a");
    assert_eq!(t.down("d").up("a").up("d").got(), "-a +d -d");
    assert!(t.e.held_outputs().is_empty());
}

#[test]
fn profile_scope() {
    let mut t = t_settings(r#""only_apps":["com.example.game"]"#, r#""a":"b""#);
    t.e.set_app("com.example.editor", &mut t.log);
    assert_eq!(t.tap("a").got(), "+a -a");
    t.e.set_app("com.example.game", &mut t.log);
    assert_eq!(t.down("a").got(), "+b");
    t.e.set_app("com.example.editor", &mut t.log);
    assert_eq!(t.got(), "-b", "leaving the app lets go of what was held");
}

#[test]
fn commands() {
    let mut t = base(r#""f1":{"profile":"Work"},"f2":"next_profile","f3":"pause","f4":"onscreen""#);
    assert_eq!(t.tap("f1").tap("f2").tap("f3").tap("f4").got(),
        "cmd:Profile(\"Work\") cmd:NextProfile cmd:Pause cmd:OnScreen");
}

#[test]
fn release_all_lets_go_of_everything() {
    let mut t = t(WIN);
    t.down("left_control").down("c").down("left_shift").got();
    t.e.release_all(&mut t.log);
    // Pressing Shift put the real Control back in place of the translated Command.
    assert_eq!(t.got(), "-c -left_control -left_shift");
    assert!(t.e.held_outputs().is_empty());
    assert_eq!(t.up("c").got(), "-c", "a stray release is harmless");
}

/// Presses and releases keys at random through a profile that uses most features, then
/// checks the one property that matters most: when every physical key is up and time has
/// passed, the system sees no key held down.
#[test]
fn nothing_stays_held() {
    let json = format!(
        r#""settings":{{"hold_mode":"on_other_release","retro_tap":true,"quick_tap_ms":120,"opposing":[["a","d"]],"debounce_ms":3}},
        "layers":[
          {{"name":"Base","keys":{{ {CAPS}, "space":{{"tap":"space","hold":{{"layer":"Nav"}}}},
             "f1":{{"sticky":"left_shift"}}, "f2":{{"oneshot_layer":"Nav"}}, "f3":{{"taps":["a","b"]}},
             "f4":{{"turbo":"x","ms":30}}, "f5":"cmd+shift+4", "f6":{{"macro":["cmd+c","a"]}}, "f7":"caps_word",
             "right_alt":"ctrl+alt+cmd+shift", "q":"none" }} }},
          {{"name":"Nav","keys":{{"h":"left","j":"down","a":{{"tap":"a","hold":"left_shift"}}}}}}
        ],
        "combos":[{{"keys":["j","k"],"to":"escape"}},{{"keys":["d","f"],"to":"left_control"}}],
        {}"#,
        &WIN
    );
    let names = [
        "a", "d", "f", "j", "k", "h", "c", "z", "q", "tab", "left", "space", "caps_lock", "left_control",
        "left_shift", "left_alt", "right_alt", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "home", "m",
    ];
    let mut seed = 0x2545F4914F6CDD1Du64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for round in 0..300 {
        let mut t = t(&json);
        let mut down: Vec<&str> = Vec::new();
        for _ in 0..80 {
            let name = names[next(names.len() as u64) as usize];
            if let Some(i) = down.iter().position(|n| *n == name) {
                down.remove(i);
                t.up(name);
            } else {
                down.push(name);
                t.down(name);
            }
            t.wait([0, 1, 5, 20, 45, 120, 260][next(7) as usize]);
        }
        for name in down.drain(..) {
            t.up(name);
            t.wait(next(30));
        }
        t.wait(5000);
        // Replay the output as the system would see it.
        let mut system: Vec<Key> = Vec::new();
        for o in t.log.drain(..) {
            if let Output::Key { key, down } = o {
                if down {
                    if !system.contains(&key) {
                        system.push(key);
                    }
                } else {
                    system.retain(|k| *k != key);
                }
            }
        }
        // A sticky modifier locked by a double tap is meant to stay down.
        system.retain(|k| *k != Key::LEFT_SHIFT || !t.e.sticky.contains_key(k));
        assert!(system.is_empty(), "round {round}: still down: {system:?}");
        let held = t.e.held_outputs();
        assert!(held.iter().all(|k| t.e.sticky.contains_key(k)), "round {round}: engine holds {held:?}");
    }
}

#[test]
fn accents_typed_with_a_one_shot_layer_and_shift() {
    // As a language layer fills a dead key: the accent key switches on a layer of accented
    // letters for one key; with Shift it is another accent.
    let mut t = t(r#""layers":[
        {"name":"Base","keys":{"f1":{"without_shift":{"oneshot_layer":"Acute"},"with_shift":{"oneshot_layer":"Grave"}}}},
        {"name":"Acute","keys":{"e":{"text":"é","shift":"É"},"space":{"text":"´"}}},
        {"name":"Grave","keys":{"e":{"text":"è","shift":"È"}}}]"#);
    assert_eq!(t.tap("f1").tap("e").tap("e").got(), "text:é +e -e");
    // Shift after the accent goes with the letter.
    assert_eq!(t.tap("f1").down("left_shift").tap("e").up("left_shift").got(), "+left_shift text:É -left_shift");
    assert_eq!(t.down("left_shift").tap("f1").up("left_shift").tap("e").got(), "+left_shift -left_shift text:è");
    assert_eq!(t.tap("f1").tap("space").got(), "text:´");
}
