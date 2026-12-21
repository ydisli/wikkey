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
#[cfg(test)]
mod tests;
mod views;

use app::{Wikkey, MAIN, ONSCREEN};
use std::path::PathBuf;
use wikkey_core::{Key, Profile};

const HELP: &str = "Wikkey changes what the keys of a keyboard do.

  wikkey                   open the app
  wikkey --hidden          start in the background
  wikkey --check FILE      read a profile file and report problems
  wikkey --keys            list the key names profile files use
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

/// The app icon: one keycap of the app's own keyboard, drawn with its own rasteriser.
fn icon(out: &str, size: usize) -> i32 {
    use wikkey_ui::{legend, rect, rgb, Pixmap, Rect};
    let mut p = Pixmap::new(size, size);
    let s = size as f32 / 1024.0;
    let all = Rect::EVERYTHING;
    // The plate the switch sits in, then the skirt of the cap, then its dished top.
    p.fill_rect(rect(100.0 * s, 100.0 * s, 824.0 * s, 824.0 * s), 186.0 * s, rgb(0x2F2D2A), all);
    p.fill_rect(rect(172.0 * s, 160.0 * s, 680.0 * s, 704.0 * s), 96.0 * s, rgb(0xCFC8B8), all);
    p.fill_rect(rect(212.0 * s, 182.0 * s, 600.0 * s, 580.0 * s), 72.0 * s, rgb(0xF0EBDE), all);
    let letter = 360.0 * s;
    let w = legend::width("W", letter);
    legend::draw(&mut p, "W", (1024.0 * s - w) / 2.0, 472.0 * s + letter / 2.0, letter, legend::REGULAR * 1.05, rgb(0x262522), all);
    // The mark the app puts on a key that has been changed.
    let d = 26.0 * s;
    p.fill_rect(rect(756.0 * s - d, 238.0 * s - d, d * 2.0, d * 2.0), d, rgb(0xC0432B), all);
    match std::fs::write(out, p.to_png()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{out}: {e}");
            2
        }
    }
}

/// On Windows the app is built without a console of its own. Started from one and asked
/// for text, it writes to that one.
#[cfg(any(windows, wikkey_check_windows))]
fn use_the_callers_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    // The caller's console; nothing happens if there is none.
    unsafe { AttachConsole(u32::MAX) };
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(any(windows, wikkey_check_windows))]
    if args.iter().any(|a| a != "--hidden") {
        use_the_callers_console();
    }
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return;
    }
    if args.iter().any(|a| a == "--version") {
        println!("Wikkey {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--keys") {
        let flavor = if cfg!(target_os = "macos") { wikkey_core::Flavor::Mac } else { wikkey_core::Flavor::Pc };
        for group in wikkey_core::Group::ALL {
            println!("{}", group.title());
            for info in wikkey_core::key::KEYS.iter().filter(|i| i.group == group) {
                println!("  {:<22} {}", info.name, info.key.title(flavor));
            }
        }
        return;
    }
    if let Some(file) = after("--check") {
        std::process::exit(check(file));
    }
    if let Some(out) = after("--icon") {
        let size = after("--size").and_then(|v| v.parse().ok()).unwrap_or(1024);
        std::process::exit(icon(out, size));
    }
    if let Some(out) = after("--render") {
        std::process::exit(render(&args, out));
    }
    let hidden = args.iter().any(|a| a == "--hidden");
    let app = Wikkey::new(store::default_dir(), true, hidden);
    wikkey_ui::platform::run(Box::new(app));
}
