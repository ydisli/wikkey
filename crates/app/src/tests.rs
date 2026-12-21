//! The app driven without a screen: clicks go in, the profile is looked at afterwards.

use crate::app::{Wikkey, MAIN, ONSCREEN};
use wikkey_core::{Action, Key};
use wikkey_ui::headless::{Screen, Step};
use wikkey_ui::shell::App;
use wikkey_ui::ui::KeyPress;

fn fresh(name: &str) -> (Wikkey, Screen) {
    let home = std::env::temp_dir().join(format!("wikkey-test-{name}-{}", std::process::id()));
    let mut app = Wikkey::new(home, false, false);
    let mut screen = Screen::new(wikkey_ui::platform::text_system(), 1180.0, 760.0, 1.0, false);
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
    click(&mut app, &mut screen, 346.0, 385.0);
    assert_eq!(app.key, Some(a), "clicking the A cap selects it");
    // The "What it does" menu, then its second line, "Does nothing".
    click(&mut app, &mut screen, 1026.0, 173.0);
    click(&mut app, &mut screen, 956.0, 234.0);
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
