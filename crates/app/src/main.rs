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
         [--preset N] [--caps night|bone|graphite|porcelain|olive|indigo]
         [--click X,Y]... [--home FOLDER]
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
    if let Some(caps) = value("--caps") {
        app.store.prefs.caps = board::SETS[board::set_index(&caps)].id.to_string();
    }
    let (w, h) = value("--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or(if window == MAIN { (1320.0, 840.0) } else { (760.0, 270.0) });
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

/// The app icon: one bone keycap on a graphite plate, drawn by the same code that draws
/// the keyboards in the app.
fn icon(out: &str, size: usize) -> i32 {
    use std::rc::Rc;
    use wikkey_ui::ui::{NoText, Ui};
    use wikkey_ui::{legend, rect, Pixmap};
    let mut p = Pixmap::new(size, size);
    let s = size as f32 / 1024.0;
    let mut ui = Ui::new(Rc::new(NoText));
    ui.begin_frame(1024.0, 1024.0, s, false, 0.0);
    board::use_set("bone");
    let set = board::set();
    // The plate: a rounded square of the case, its rim lit along the top.
    let body = rect(100.0, 100.0, 824.0, 824.0);
    let black = wikkey_ui::rgb(0x000000);
    let white = wikkey_ui::rgb(0xFFFFFF);
    ui.shadow(body.offset(0.0, 14.0).inset_xy(10.0, 0.0), 186.0, 28.0, black.alpha(70), Some(body.inset(186.0)));
    ui.fill(body, 186.0, set.case.mix(black, 0.4));
    ui.fill(rect(body.x, body.y, body.w, body.h - 22.0), 186.0, set.case.mix(white, 0.22));
    let face = rect(body.x, body.y + 3.0, body.w, body.h - 25.0);
    ui.fill_blend(face, 184.0, set.case.mix(white, 0.07), set.case.mix(black, 0.08), face.y, face.bottom());
    let well = rect(176.0, 168.0, 672.0, 672.0);
    ui.fill(well, 110.0, set.case.mix(white, 0.1));
    ui.fill(rect(well.x, well.y, well.w, well.h - 4.0), 110.0, set.plate.mix(black, 0.4));
    ui.fill(rect(well.x, well.y + 8.0, well.w, well.h - 12.0), 108.0, set.plate);
    // The cap, a little smaller than its well, with the app's letter.
    let cap = rect(212.0, 200.0, 600.0, 600.0);
    let look = board::Look { main: String::new(), ..board::Look::default() };
    board::draw_cap(&mut ui, cap, None, 600.0, &look);
    let letter = 300.0;
    let w = legend::width("W", letter);
    let face_mid = cap.y + 600.0 * 0.035 + (600.0 * (1.0 - 0.035 - 0.13)) / 2.0;
    ui.legend(rect((1024.0 - w) / 2.0, face_mid - letter / 2.0, w, letter), "W", letter, set.alpha.text, wikkey_ui::ui::Align::Left);
    ui.render(&mut p);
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
