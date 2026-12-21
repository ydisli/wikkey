//! Wikkey: change what every key on a keyboard does.
//!
//!     wikkey                 open the app
//!     wikkey --hidden        start in the background (used by "Open at login")
//!     wikkey --check FILE    read a profile file and say whether it is valid
//!     wikkey --render OUT    draw a window to a PNG without a screen (see --help)

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod autostart;
mod board;
mod editor;
mod store;
mod tester;
mod views;

use app::{Wikkey, MAIN, ONSCREEN};
use std::path::PathBuf;
use wikkey_core::{Key, Profile};

const HELP: &str = "Wikkey changes what the keys of a keyboard do.

  wikkey                   open the app
  wikkey --hidden          start in the background
  wikkey --check FILE      read a profile file and report problems
  wikkey --version

For checking the interface without a screen:
  wikkey --render OUT.png [--view keys|shortcuts|combinations|options|try|keyboard]
         [--size WxH] [--scale N] [--dark] [--key NAME] [--row N] [--layer N]
         [--preset N] [--click X,Y]... [--home FOLDER]
  Nothing is written except the picture.";

fn check(path: &str) -> i32 {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{path}: {e}");
            return 2;
        }
    };
    match Profile::parse(&text) {
        Ok(p) => {
            let problems = p.problems();
            for line in &problems {
                println!("{line}");
            }
            println!("{}: {} layers, {} shortcuts, {} combinations", p.name, p.layers.len(), p.shortcuts.len(), p.combos.len());
            i32::from(!problems.is_empty())
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            1
        }
    }
}

fn render(args: &[String], out: &str) -> i32 {
    use wikkey_ui::headless::{Screen, Step};
    use wikkey_ui::shell::App;
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let home = value("--home").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("wikkey-render-empty"));
    let mut app = Wikkey::new(home, false, false);
    if let Some(n) = value("--preset").and_then(|v| v.parse::<usize>().ok()) {
        app.add_preset(n);
    }
    let view = value("--view").unwrap_or_else(|| "keys".into());
    let window = if view == "keyboard" { ONSCREEN } else { MAIN };
    app.store.prefs.view = ["keys", "shortcuts", "combinations", "options", "try"].iter().position(|v| *v == view).unwrap_or(0);
    app.layer = value("--layer").and_then(|v| v.parse().ok()).unwrap_or(0);
    app.key = value("--key").and_then(|k| Key::from_name(&k));
    app.row = value("--row").and_then(|v| v.parse().ok());
    let (w, h) = value("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or(if window == MAIN { (1180.0, 760.0) } else { (760.0, 270.0) });
    let scale = value("--scale").and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let dark = args.iter().any(|a| a == "--dark");
    let mut screen = Screen::new(wikkey_ui::platform::text_system(), w, h, scale, dark);
    app.start(&mut screen.host);
    screen.step(&mut app, window, Step::Wait(0.1));
    for (i, a) in args.iter().enumerate() {
        if a == "--click" {
            if let Some((x, y)) = args.get(i + 1).and_then(|v| v.split_once(',')) {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    screen.step(&mut app, window, Step::Click(x, y));
                    screen.step(&mut app, window, Step::Wait(0.4));
                }
            }
        }
        if a == "--type" {
            if let Some(text) = args.get(i + 1) {
                screen.step(&mut app, window, Step::Text(text.clone()));
            }
        }
    }
    let picture = screen.picture(&mut app, window);
    match std::fs::write(out, picture.to_png()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{out}: {e}");
            2
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return;
    }
    if args.iter().any(|a| a == "--version") {
        println!("Wikkey {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Some(file) = after("--check") {
        std::process::exit(check(file));
    }
    if let Some(out) = after("--render") {
        std::process::exit(render(&args, out));
    }
    let hidden = args.iter().any(|a| a == "--hidden");
    let app = Wikkey::new(store::default_dir(), true, hidden);
    wikkey_ui::platform::run(Box::new(app));
}
