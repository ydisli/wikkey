//! Physical keyboard forms: where each key sits, in key units (one unit is one letter key).

use crate::key::{Flavor, Key};

#[derive(Clone, Debug, PartialEq)]
pub struct Cap {
    pub key: Key,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// A second rectangle for the L-shaped Enter of ISO and JIS boards.
    pub extra: Option<(f32, f32, f32, f32)>,
}

#[derive(Clone, Debug)]
pub struct Form {
    pub id: &'static str,
    pub name: &'static str,
    pub flavor: Flavor,
    pub width: f32,
    pub height: f32,
    pub caps: Vec<Cap>,
}

pub const FORMS: &[(&str, &str)] = &[
    ("mac-compact-ansi", "Apple compact, ANSI"),
    ("mac-compact-iso", "Apple compact, ISO"),
    ("mac-compact-jis", "Apple compact, JIS"),
    ("mac-full-ansi", "Apple with number pad, ANSI"),
    ("mac-full-iso", "Apple with number pad, ISO"),
    ("pc-full-ansi", "PC full size, ANSI"),
    ("pc-full-iso", "PC full size, ISO"),
    ("pc-tkl-ansi", "PC without number pad, ANSI"),
    ("pc-tkl-iso", "PC without number pad, ISO"),
    ("pc-60-ansi", "PC 60 percent, ANSI"),
    ("pc-60-iso", "PC 60 percent, ISO"),
];

struct Builder {
    caps: Vec<Cap>,
}

impl Builder {
    /// Places a row of keys left to right. A token is `name`, `name:width` or
    /// `name:width:height`; `_:width` leaves a gap.
    fn row(&mut self, x: f32, y: f32, tokens: &str) -> f32 {
        let mut x = x;
        for token in tokens.split_whitespace() {
            let mut parts = token.split(':');
            let name = parts.next().unwrap_or("");
            let w: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let h: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
            if name != "_" {
                let key = Key::from_name(name).unwrap_or_else(|| panic!("layout names an unknown key: {name}"));
                self.caps.push(Cap { key, x, y, w, h, extra: None });
            }
            x += w;
        }
        x
    }

    fn enter_l(&mut self, x: f32, y: f32, top_w: f32, stem_w: f32) {
        let right = x + top_w;
        self.caps.push(Cap {
            key: Key::ENTER,
            x,
            y,
            w: top_w,
            h: 1.0,
            extra: Some((right - stem_w, y, stem_w, 2.0)),
        });
    }
}

const LETTERS_1: &str = "q w e r t y u i o p left_bracket right_bracket";
const LETTERS_2: &str = "a s d f g h j k l semicolon quote";
const LETTERS_3: &str = "z x c v b n m comma period slash";
const DIGITS: &str = "1 2 3 4 5 6 7 8 9 0 minus equal";

fn function_row(escape_w: f32, f_w: f32) -> String {
    let mut s = format!("escape:{escape_w}");
    for i in 1..=12 {
        s += &format!(" f{i}:{f_w}");
    }
    s
}

pub fn form(id: &str) -> Form {
    let (id, name) = FORMS.iter().copied().find(|(i, _)| *i == id).unwrap_or(FORMS[0]);
    let iso = id.ends_with("-iso");
    let jis = id.ends_with("-jis");
    let mut b = Builder { caps: Vec::new() };
    let flavor = if id.starts_with("mac") { Flavor::Mac } else { Flavor::Pc };
    let (width, height);
    if id.starts_with("mac") {
        let full = id.starts_with("mac-full");
        b.row(0.0, 0.0, &if full { function_row(1.11538, 1.11538) } else { function_row(1.5, 1.08333) });
        if jis {
            b.row(0.0, 1.0, &format!("{DIGITS} intl_yen backspace:1.5"));
            b.row(0.0, 2.0, &format!("tab:1.5 {LETTERS_1}"));
            b.enter_l(13.5, 2.0, 1.0, 0.75);
            b.row(0.0, 3.0, &format!("left_control:1.75 {LETTERS_2} backslash"));
            b.row(0.0, 4.0, &format!("left_shift:2.25 {LETTERS_3} intl_ro right_shift:1.25"));
            b.row(0.0, 5.0, "caps_lock left_alt left_command:1.25 lang_2:1.25 space:3.5 lang_1:1.25 right_command:1.25 fn");
        } else {
            let corner = if iso { "non_us_backslash" } else { "grave" };
            b.row(0.0, 1.0, &format!("{corner} {DIGITS} backspace:1.5"));
            if iso {
                b.row(0.0, 2.0, &format!("tab:1.5 {LETTERS_1}"));
                b.enter_l(13.5, 2.0, 1.0, 0.75);
                b.row(0.0, 3.0, &format!("caps_lock:1.75 {LETTERS_2} backslash"));
                b.row(0.0, 4.0, &format!("left_shift:1.25 grave {LETTERS_3} right_shift:2.25"));
            } else {
                b.row(0.0, 2.0, &format!("tab:1.5 {LETTERS_1} backslash"));
                b.row(0.0, 3.0, &format!("caps_lock:1.75 {LETTERS_2} enter:1.75"));
                b.row(0.0, 4.0, &format!("left_shift:2.25 {LETTERS_3} right_shift:2.25"));
            }
            if full {
                b.row(0.0, 5.0, "left_control:1.5 left_alt:1.25 left_command:1.5 space:6 right_command:1.5 right_alt:1.25 right_control:1.5");
            } else {
                b.row(0.0, 5.0, "fn left_control left_alt left_command:1.25 space:5 right_command:1.25 right_alt");
            }
        }
        if full {
            b.row(15.0, 0.0, "f13 f14 f15 _:0.5 f16 f17 f18 f19");
            b.row(15.0, 1.0, "fn home page_up _:0.5 num_lock kp_equal kp_slash kp_asterisk");
            b.row(15.0, 2.0, "delete end page_down _:0.5 kp_7 kp_8 kp_9 kp_minus");
            b.row(18.5, 3.0, "kp_4 kp_5 kp_6 kp_plus");
            b.row(16.0, 4.0, "up _:1.5 kp_1 kp_2 kp_3 kp_enter:1:2");
            b.row(15.0, 5.0, "left down right _:0.5 kp_0:2 kp_period");
            width = 22.5;
        } else {
            b.row(11.5, 5.5, "left:1:0.5");
            b.row(12.5, 5.0, "up:1:0.5");
            b.row(12.5, 5.5, "down:1:0.5 right:1:0.5");
            width = 14.5;
        }
        height = 6.0;
    } else {
        let sixty = id.starts_with("pc-60");
        let tkl = id.starts_with("pc-tkl");
        let top = if sixty { 0.0 } else { 1.5 };
        if sixty {
            b.row(0.0, top, &format!("escape {DIGITS} backspace:2"));
        } else {
            b.row(0.0, 0.0, "escape _:1 f1 f2 f3 f4 _:0.5 f5 f6 f7 f8 _:0.5 f9 f10 f11 f12 _:0.25 print_screen scroll_lock pause");
            b.row(0.0, top, &format!("grave {DIGITS} backspace:2 _:0.25 insert home page_up"));
        }
        if iso {
            b.row(0.0, top + 1.0, &format!("tab:1.5 {LETTERS_1}"));
            b.enter_l(13.5, top + 1.0, 1.5, 1.25);
            b.row(0.0, top + 2.0, &format!("caps_lock:1.75 {LETTERS_2} non_us_hash"));
            b.row(0.0, top + 3.0, &format!("left_shift:1.25 non_us_backslash {LETTERS_3} right_shift:2.75"));
        } else {
            b.row(0.0, top + 1.0, &format!("tab:1.5 {LETTERS_1} backslash:1.5"));
            b.row(0.0, top + 2.0, &format!("caps_lock:1.75 {LETTERS_2} enter:2.25"));
            b.row(0.0, top + 3.0, &format!("left_shift:2.25 {LETTERS_3} right_shift:2.75"));
        }
        b.row(0.0, top + 4.0, "left_control:1.25 left_command:1.25 left_alt:1.25 space:6.25 right_alt:1.25 right_command:1.25 menu:1.25 right_control:1.25");
        if sixty {
            width = 15.0;
            height = 5.0;
        } else {
            b.row(15.25, top + 1.0, "delete end page_down");
            b.row(16.25, top + 3.0, "up");
            b.row(15.25, top + 4.0, "left down right");
            if tkl {
                width = 18.25;
            } else {
                b.row(18.5, top, "num_lock kp_slash kp_asterisk kp_minus");
                b.row(18.5, top + 1.0, "kp_7 kp_8 kp_9 kp_plus:1:2");
                b.row(18.5, top + 2.0, "kp_4 kp_5 kp_6");
                b.row(18.5, top + 3.0, "kp_1 kp_2 kp_3 kp_enter:1:2");
                b.row(18.5, top + 4.0, "kp_0:2 kp_period");
                width = 22.5;
            }
            height = 6.5;
        }
    }
    Form { id, name, flavor, width, height, caps: b.caps }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_are_sound() {
        for (id, _) in FORMS {
            let f = form(id);
            assert!(f.caps.len() >= 60, "{id} has {} keys", f.caps.len());
            for (i, a) in f.caps.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.w <= f.width + 0.01, "{id}: {} sticks out ({} + {})", a.key, a.x, a.w);
                assert!(a.y >= 0.0 && a.y + a.h <= f.height + 0.01, "{id}: {} sticks out below", a.key);
                for b in &f.caps[i + 1..] {
                    // fn appears twice on the Apple board with a number pad; nothing else repeats.
                    assert!(a.key != b.key || a.key == Key::FN, "{id}: {} appears twice", a.key);
                    let overlap = a.x < b.x + b.w - 0.01 && b.x < a.x + a.w - 0.01 && a.y < b.y + b.h - 0.01 && b.y < a.y + a.h - 0.01;
                    assert!(!overlap, "{id}: {} overlaps {}", a.key, b.key);
                }
            }
        }
        assert_eq!(form("pc-full-ansi").caps.len(), 104);
        assert_eq!(form("pc-full-iso").caps.len(), 105);
        assert_eq!(form("pc-tkl-ansi").caps.len(), 87);
        assert_eq!(form("pc-60-ansi").caps.len(), 61);
        assert_eq!(form("nonsense").id, "mac-compact-ansi");
    }
}
