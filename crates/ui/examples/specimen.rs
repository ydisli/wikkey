//! Renders a specimen sheet of the keycap lettering to a PNG: `cargo run --example specimen -- out.png`.
use wikkey_ui::canvas::{rect, rgb, Pixmap, Rect};
use wikkey_ui::legend::{self, Icon};

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "specimen.png".into());
    let mut p = Pixmap::new(1800, 1500);
    p.clear(rgb(0xF1EEE7));
    let ink = rgb(0x2A2927);
    let all = Rect::EVERYTHING;
    let mut y = 80.0;
    for (text, size) in [
        ("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 44.0),
        ("abcdefghijklmnopqrstuvwxyz", 44.0),
        ("0123456789 .,:;!?-_=+/\\|()[]{}<>'\"`~^*#$%&@", 36.0),
        ("esc tab caps lock shift control option command return delete space fn", 22.0),
        ("Esc Tab Caps Shift Ctrl Alt Win Enter Bksp PgUp PgDn Home End Ins Del PrtSc", 22.0),
        ("\u{2318} \u{2325} \u{21E7} \u{2303} \u{21A9} \u{232B} \u{2326} \u{21E5} \u{21EA} \u{2423} \u{2190} \u{2192} \u{2191} \u{2193} \u{2196} \u{2198} \u{21DE} \u{21DF} \u{2324} \u{2630} \u{23EE} \u{23EF} \u{23ED} \u{23CF} \u{1F310} \u{1F507} \u{1F509} \u{1F50A} \u{229E}", 36.0),
        ("ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝ ĞİŞ ŁØ ČŘŠŽ ŐŰ ĄĘ", 36.0),
        ("àáâãäåçèéêëìíîïñòóôõöùúûüýÿ ğış łø ß čřšž őű ąę ¿¡ € ¥", 36.0),
        ("The quick brown fox jumps over the lazy dog. Sphinx of black quartz, judge my vow.", 20.0),
        ("Pack my box with five dozen liquor jugs. F1 F2 F3 F10 F12 100% 3.14159 a/b {x} [y]", 13.0),
        ("Tap: esc. Hold: control. Q W E R T Y A S D F G H J K L Z X C V B N M 1 2 3 4 5 6 7 8 9 0", 9.0),
    ] {
        legend::draw(&mut p, text, 60.0, y, size, legend::REGULAR, ink, all);
        y += size * 1.9 + 28.0;
    }
    let icons = [
        Icon::Plus, Icon::Minus, Icon::Close, Icon::Check, Icon::ChevronDown, Icon::ChevronUp, Icon::ChevronRight,
        Icon::ChevronLeft, Icon::Sidebar, Icon::Inspector, Icon::BottomPanel, Icon::Import, Icon::Export, Icon::Trash,
        Icon::Duplicate, Icon::Search, Icon::Keyboard, Icon::Pause, Icon::Play, Icon::Lock, Icon::Sliders, Icon::Layers,
        Icon::Warning, Icon::Record, Icon::Arrow, Icon::Shortcut, Icon::Combo, Icon::Pencil, Icon::Brightness, Icon::Dim,
    ];
    for (i, icon) in icons.iter().enumerate() {
        legend::draw_icon(&mut p, *icon, 60.0 + i as f32 * 56.0, y, 36.0, 0.075, ink, all);
        legend::draw_icon(&mut p, *icon, 60.0 + i as f32 * 56.0, y + 60.0, 16.0, 0.09, ink, all);
    }
    // A few keycaps to judge the lettering where it will be used.
    y += 130.0;
    let caps = [("Q", 1.0), ("W", 1.0), ("Ğ", 1.0), ("Ü", 1.0), ("tab", 1.5), ("caps lock", 1.75), ("shift", 2.25), ("\u{2318}", 1.25), ("return", 1.75), ("F12", 1.0), ("7", 1.0), ("{", 1.0)];
    let mut x = 60.0;
    for (label, w) in caps {
        let r = rect(x, y, 108.0 * w - 8.0, 100.0);
        p.fill_rect(r, 12.0, rgb(0xCFCBC1), all);
        p.fill_rect(rect(r.x + 7.0, r.y + 4.0, r.w - 14.0, r.h - 16.0), 9.0, rgb(0xF6F3EC), all);
        let size = if label.chars().count() > 1 { 17.0 } else { 30.0 };
        legend::draw(&mut p, label, r.x + 20.0, r.y + 22.0 + size, size, legend::REGULAR, ink, all);
        x += 108.0 * w;
    }
    std::fs::write(&path, p.to_png()).expect("write the specimen");
    println!("{path}");
}
