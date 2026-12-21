//! The app driven without a screen: clicks go in, the profile is looked at afterwards.

use crate::app::{Wikkey, MAIN, ONSCREEN};
use wikkey_core::{Action, Key};
use wikkey_ui::headless::{Screen, Step};
use wikkey_ui::shell::App;
use wikkey_ui::ui::KeyPress;

fn fresh(name: &str) -> (Wikkey, Screen) {
    let home = std::env::temp_dir().join(format!("wikkey-test-{name}-{}", std::process::id()));
    let mut app = Wikkey::new(home, false, false);
    let mut screen = Screen::new(wikkey_ui::platform::text_system(), 1280.0, 820.0, 1.0, false);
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
    // The "What it does" menu, then its second line, "Does nothing".
    let menu = app.what_it_does.expect("the inspector shows what the key does");
    click(&mut app, &mut screen, menu.x + 20.0, menu.y + menu.h / 2.0);
    click(&mut app, &mut screen, menu.x + 40.0, menu.bottom() + 4.0 + 4.0 + 26.0 * 1.5);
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
    assert_eq!(crate::board::set_index("Olive and clay"), crate::board::set_index("olive"));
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
