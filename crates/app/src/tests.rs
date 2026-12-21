//! The app driven without a screen: clicks go in, the profile is looked at afterwards.

use crate::app::{Wikkey, MAIN, ONSCREEN};
use wikkey_core::{Action, Key};
use wikkey_ui::headless::{Screen, Step};
use wikkey_ui::shell::App;
use wikkey_ui::ui::KeyPress;

fn fresh(name: &str) -> (Wikkey, Screen) {
    let home = std::env::temp_dir().join(format!("wikkey-test-{name}-{}", std::process::id()));
    let mut app = Wikkey::new(home, false, false);
    let mut screen = Screen::new(wikkey_ui::platform::text_system(), 1280.0, 800.0, 1.0, false);
    app.start(&mut screen.host);
    screen.step(&mut app, MAIN, Step::Wait(0.1));
    (app, screen)
}

fn click(app: &mut Wikkey, screen: &mut Screen, x: f32, y: f32) {
    screen.step(app, MAIN, Step::Click(x, y));
    screen.step(app, MAIN, Step::Wait(0.4));
}

#[test]
fn a_key_can_be_switched_off_and_put_back_with_undo() {
    let (mut app, mut screen) = fresh("disable");
    let a = Key::from_name("a").unwrap();
    // Asks the drawing where the A cap is, rather than guessing.
    let at = app.board_at.expect("the Keys view placed its keyboard");
    let cap = crate::board::key_rect(at, &app.form(), a).expect("the drawing has an A key").center();
    click(&mut app, &mut screen, cap.x, cap.y);
    assert_eq!(app.key, Some(a), "clicking the A cap selects it");
    // The menu of what the key does, then its second line, "Does nothing".
    let menu = app.what_it_does.expect("the key panel shows what the key does");
    click(&mut app, &mut screen, menu.x + 20.0, menu.y + menu.h / 2.0);
    let list = screen.ui.popup_rect().expect("the menu opened");
    click(&mut app, &mut screen, list.x + 40.0, list.y + 4.0 + 26.0 * 1.5);
    assert_eq!(app.profile().layers[0].keys.get(&a), Some(&Action::None));
    assert!(app.profile().problems().is_empty());
    app.menu(20, &mut screen.host);
    assert_eq!(app.profile().layers[0].keys.get(&a), None, "undo brings the key back");
    app.menu(21, &mut screen.host);
    assert_eq!(app.profile().layers[0].keys.get(&a), Some(&Action::None), "redo switches it off again");
}

#[test]
fn every_ready_made_profile_draws_in_every_view() {
    let (mut app, mut screen) = fresh("views");
    for preset in 0..wikkey_core::presets::PRESETS.len() {
        app.add_preset(preset);
        assert!(app.profile().problems().is_empty(), "{} has problems: {:?}", app.profile().name, app.profile().problems());
        for view in 0..5 {
            app.store.prefs.view = view;
            app.row = Some(0);
            app.layer = app.profile().layers.len() - 1;
            screen.step(&mut app, MAIN, Step::Wait(0.3));
            let picture = screen.picture(&mut app, MAIN);
            assert!(picture.w > 0);
        }
        screen.picture(&mut app, ONSCREEN);
    }
}

#[test]
fn every_keycap_set_draws_and_is_remembered_by_name() {
    let (mut app, mut screen) = fresh("caps");
    for set in crate::board::SETS.iter() {
        app.store.prefs.caps = set.id.to_string();
        screen.step(&mut app, MAIN, Step::Wait(0.1));
        assert_eq!(crate::board::set().id, set.id);
        assert!(screen.picture(&mut app, ONSCREEN).w > 0);
    }
    assert_eq!(crate::board::set_index("Umber and paper"), crate::board::set_index("umber"));
    assert_eq!(crate::board::set_index("no such set"), 0, "an unknown name means the default");
}

#[test]
fn the_try_view_shows_what_a_profile_does() {
    let (mut app, mut screen) = fresh("try");
    let caps = wikkey_core::presets::PRESETS.iter().position(|p| p.file.contains("caps-lock-escape")).unwrap();
    app.add_preset(caps);
    app.store.prefs.view = crate::app::V_TRY;
    screen.step(&mut app, MAIN, Step::Wait(0.1));
    let x = Key::from_name("x").unwrap();
    screen.step(&mut app, MAIN, Step::Key(KeyPress { key: Some(x), down: true, repeat: false, mods: Default::default() }));
    screen.step(&mut app, MAIN, Step::Key(KeyPress { key: Some(x), down: false, repeat: false, mods: Default::default() }));
    assert!(!app.tester.log.is_empty(), "a key press in the Try view is listed");
    assert!(app.tester.outputs().is_empty(), "nothing is left held");
}

/// Legends must be easy to read on their caps: the main legend at 7:1 or better, the
/// small second legend at 4.5:1 or better, in every keycap set.
#[test]
fn legends_stand_out_on_their_caps() {
    fn light(c: wikkey_ui::canvas::Color) -> f32 {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }
    fn ratio(a: wikkey_ui::canvas::Color, b: wikkey_ui::canvas::Color) -> f32 {
        let (x, y) = (light(a), light(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    for set in crate::board::SETS.iter() {
        for (which, ink) in [("letter", set.alpha), ("modifier", set.modifier)] {
            let main = ratio(ink.top, ink.text);
            let second = ratio(ink.top, ink.text2);
            assert!(main >= 7.0, "{}: {which} legend is only {main:.1}:1", set.name);
            assert!(second >= 4.5, "{}: {which} second legend is only {second:.1}:1", set.name);
        }
    }
}

#[test]
fn layers_are_copied_and_deleted_with_the_keys_that_switch_them_on() {
    use crate::app::{delete_layer, duplicate_layer};
    use wikkey_core::{Layer, Profile};
    let mut p = Profile::new("layers");
    p.layers.push(Layer { name: "Arrows".into(), ..Layer::default() });
    p.layers[0].keys.insert(Key::RIGHT_ALT, Action::LayerHold("Arrows".into()));
    p.layers[0].keys.insert(Key::CAPS_LOCK, Action::TapHold { tap: Box::new(Action::Key(Key::ESCAPE)), hold: Box::new(Action::LayerToggle("arrows".into())), ms: None });
    let copy = duplicate_layer(&mut p, 1);
    assert_eq!(p.layers[copy].name, "Arrows copy");
    let second = duplicate_layer(&mut p, 1);
    assert_eq!(p.layers[second].name, "Arrows copy 2");
    delete_layer(&mut p, 1);
    assert!(p.layer_index("Arrows").is_none());
    assert!(p.layers[0].keys.is_empty(), "keys that switched the deleted layer on are gone too");
    assert!(p.problems().is_empty(), "{:?}", p.problems());
}

#[cfg(target_os = "macos")]
#[test]
fn a_layer_can_be_filled_with_a_language() {
    use wikkey_core::{Layer, Profile};
    let mut p = Profile::new("greek");
    p.layers.push(Layer { name: "Layer 1".into(), ..Layer::default() });
    let (n, _) = crate::app::fill_layer(&mut p, 1, "com.apple.keylayout.Greek", "Greek", false);
    assert!(n >= 40, "only {n} keys were filled");
    assert_eq!(p.layers[1].name, "Greek", "a made-up layer name gives way to the language");
    assert_eq!(p.layers[1].keys.get(&Key::A), Some(&Action::Text { plain: "\u{3B1}".into(), shift: Some("\u{391}".into()) }));
    // The Option level goes on a layer of its own, named for it.
    let at = p.layers.len();
    p.layers.push(Layer { name: "Layer 2".into(), ..Layer::default() });
    let (_, accents) = crate::app::fill_layer(&mut p, at, "com.apple.keylayout.US", "U.S.", true);
    assert_eq!(p.layers[at].name, "U.S. with Option");
    assert_eq!(p.layers[at].keys.get(&Key::A), Some(&Action::Text { plain: "\u{E5}".into(), shift: Some("\u{C5}".into()) }));
    // Its dead keys: Option-E switches on a layer of acute letters for the next key.
    assert!(accents.contains(&"\u{B4}".to_string()), "{accents:?}");
    let e = Key::from_name("e").unwrap();
    let acute = "U.S. with Option \u{B4}";
    // (Option-Shift-E types the accent itself.)
    let on_e = Action::ByShift { plain: Box::new(Action::LayerOneShot(acute.into())), shift: Box::new(Action::Text { plain: "\u{B4}".into(), shift: None }) };
    assert_eq!(p.layers[at].keys.get(&e), Some(&on_e));
    let i = p.layer_index(acute).expect("the accent has a layer");
    assert!(i > at);
    assert_eq!(p.layers[i].keys.get(&e), Some(&Action::Text { plain: "\u{E9}".into(), shift: Some("\u{C9}".into()) }));
    assert!(p.problems().is_empty(), "{:?}", p.problems());
    // Filled again, the old accent layers give way to new ones.
    let before = p.layers.len();
    crate::app::fill_layer(&mut p, at, "com.apple.keylayout.US", "U.S.", true);
    assert_eq!(p.layers.len(), before);
    // French: the circumflex key, and the diaeresis with Shift.
    let at = p.layers.len();
    p.layers.push(Layer { name: "Layer 3".into(), ..Layer::default() });
    crate::app::fill_layer(&mut p, at, "com.apple.keylayout.French", "French", false);
    let bracket = Key::from_name("left_bracket").unwrap();
    assert!(matches!(p.layers[at].keys.get(&bracket), Some(Action::ByShift { .. })), "{:?}", p.layers[at].keys.get(&bracket));
    assert!(p.problems().is_empty(), "{:?}", p.problems());
}
