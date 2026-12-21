//! Keys.
//!
//! A key is identified by its USB HID usage number (keyboard page), so a profile names the
//! same physical key on every platform. Keys that are not on that page (the Apple fn key,
//! media keys, mouse buttons) use numbers from 0x100 up.

use std::fmt;

#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Key(pub u16);

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Group {
    Letter,
    Digit,
    Symbol,
    Edit,
    Modifier,
    Nav,
    Function,
    Numpad,
    Media,
    Mouse,
    Intl,
    System,
}

impl Group {
    pub const ALL: [Group; 12] = [
        Group::Letter,
        Group::Digit,
        Group::Symbol,
        Group::Edit,
        Group::Modifier,
        Group::Nav,
        Group::Function,
        Group::Numpad,
        Group::Media,
        Group::Mouse,
        Group::Intl,
        Group::System,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Group::Letter => "Letters",
            Group::Digit => "Digits",
            Group::Symbol => "Punctuation",
            Group::Edit => "Editing",
            Group::Modifier => "Modifiers",
            Group::Nav => "Navigation",
            Group::Function => "Function keys",
            Group::Numpad => "Number pad",
            Group::Media => "Media and display",
            Group::Mouse => "Mouse",
            Group::Intl => "International",
            Group::System => "System",
        }
    }
}

/// Which names and legends to show: Apple keyboards say "option" and "command",
/// PC keyboards say "Alt" and "Win".
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Flavor {
    Mac,
    Pc,
}

pub struct KeyInfo {
    pub key: Key,
    /// Name used in profile files.
    pub name: &'static str,
    pub mac_label: &'static str,
    pub pc_label: &'static str,
    /// Symbol legend (⌘, ⇧ …), empty when the key has none.
    pub symbol: &'static str,
    /// macOS virtual key code; 1000 + n is the system-defined (media) key type n; -1 is none.
    pub mac: i16,
    /// Windows set-1 scan code, 0xE0xx for extended keys; 0 is none.
    pub win: u16,
    pub group: Group,
}

const fn k(
    code: u16,
    name: &'static str,
    mac_label: &'static str,
    pc_label: &'static str,
    symbol: &'static str,
    mac: i16,
    win: u16,
    group: Group,
) -> KeyInfo {
    KeyInfo { key: Key(code), name, mac_label, pc_label, symbol, mac, win, group }
}

use Group::*;

pub static KEYS: &[KeyInfo] = &[
    k(0x04, "a", "A", "A", "", 0, 0x1E, Letter),
    k(0x05, "b", "B", "B", "", 11, 0x30, Letter),
    k(0x06, "c", "C", "C", "", 8, 0x2E, Letter),
    k(0x07, "d", "D", "D", "", 2, 0x20, Letter),
    k(0x08, "e", "E", "E", "", 14, 0x12, Letter),
    k(0x09, "f", "F", "F", "", 3, 0x21, Letter),
    k(0x0A, "g", "G", "G", "", 5, 0x22, Letter),
    k(0x0B, "h", "H", "H", "", 4, 0x23, Letter),
    k(0x0C, "i", "I", "I", "", 34, 0x17, Letter),
    k(0x0D, "j", "J", "J", "", 38, 0x24, Letter),
    k(0x0E, "k", "K", "K", "", 40, 0x25, Letter),
    k(0x0F, "l", "L", "L", "", 37, 0x26, Letter),
    k(0x10, "m", "M", "M", "", 46, 0x32, Letter),
    k(0x11, "n", "N", "N", "", 45, 0x31, Letter),
    k(0x12, "o", "O", "O", "", 31, 0x18, Letter),
    k(0x13, "p", "P", "P", "", 35, 0x19, Letter),
    k(0x14, "q", "Q", "Q", "", 12, 0x10, Letter),
    k(0x15, "r", "R", "R", "", 15, 0x13, Letter),
    k(0x16, "s", "S", "S", "", 1, 0x1F, Letter),
    k(0x17, "t", "T", "T", "", 17, 0x14, Letter),
    k(0x18, "u", "U", "U", "", 32, 0x16, Letter),
    k(0x19, "v", "V", "V", "", 9, 0x2F, Letter),
    k(0x1A, "w", "W", "W", "", 13, 0x11, Letter),
    k(0x1B, "x", "X", "X", "", 7, 0x2D, Letter),
    k(0x1C, "y", "Y", "Y", "", 16, 0x15, Letter),
    k(0x1D, "z", "Z", "Z", "", 6, 0x2C, Letter),
    k(0x1E, "1", "1", "1", "", 18, 0x02, Digit),
    k(0x1F, "2", "2", "2", "", 19, 0x03, Digit),
    k(0x20, "3", "3", "3", "", 20, 0x04, Digit),
    k(0x21, "4", "4", "4", "", 21, 0x05, Digit),
    k(0x22, "5", "5", "5", "", 23, 0x06, Digit),
    k(0x23, "6", "6", "6", "", 22, 0x07, Digit),
    k(0x24, "7", "7", "7", "", 26, 0x08, Digit),
    k(0x25, "8", "8", "8", "", 28, 0x09, Digit),
    k(0x26, "9", "9", "9", "", 25, 0x0A, Digit),
    k(0x27, "0", "0", "0", "", 29, 0x0B, Digit),
    k(0x28, "enter", "return", "Enter", "\u{21A9}", 36, 0x1C, Edit),
    k(0x29, "escape", "esc", "Esc", "", 53, 0x01, Edit),
    k(0x2A, "backspace", "delete", "Bksp", "\u{232B}", 51, 0x0E, Edit),
    k(0x2B, "tab", "tab", "Tab", "\u{21E5}", 48, 0x0F, Edit),
    k(0x2C, "space", "space", "Space", "\u{2423}", 49, 0x39, Edit),
    k(0x2D, "minus", "-", "-", "", 27, 0x0C, Symbol),
    k(0x2E, "equal", "=", "=", "", 24, 0x0D, Symbol),
    k(0x2F, "left_bracket", "[", "[", "", 33, 0x1A, Symbol),
    k(0x30, "right_bracket", "]", "]", "", 30, 0x1B, Symbol),
    k(0x31, "backslash", "\\", "\\", "", 42, 0x2B, Symbol),
    k(0x32, "non_us_hash", "#", "#", "", -1, 0, Intl),
    k(0x33, "semicolon", ";", ";", "", 41, 0x27, Symbol),
    k(0x34, "quote", "'", "'", "", 39, 0x28, Symbol),
    k(0x35, "grave", "`", "`", "", 50, 0x29, Symbol),
    k(0x36, "comma", ",", ",", "", 43, 0x33, Symbol),
    k(0x37, "period", ".", ".", "", 47, 0x34, Symbol),
    k(0x38, "slash", "/", "/", "", 44, 0x35, Symbol),
    k(0x39, "caps_lock", "caps lock", "Caps", "\u{21EA}", 57, 0x3A, Modifier),
    k(0x3A, "f1", "F1", "F1", "", 122, 0x3B, Function),
    k(0x3B, "f2", "F2", "F2", "", 120, 0x3C, Function),
    k(0x3C, "f3", "F3", "F3", "", 99, 0x3D, Function),
    k(0x3D, "f4", "F4", "F4", "", 118, 0x3E, Function),
    k(0x3E, "f5", "F5", "F5", "", 96, 0x3F, Function),
    k(0x3F, "f6", "F6", "F6", "", 97, 0x40, Function),
    k(0x40, "f7", "F7", "F7", "", 98, 0x41, Function),
    k(0x41, "f8", "F8", "F8", "", 100, 0x42, Function),
    k(0x42, "f9", "F9", "F9", "", 101, 0x43, Function),
    k(0x43, "f10", "F10", "F10", "", 109, 0x44, Function),
    k(0x44, "f11", "F11", "F11", "", 103, 0x57, Function),
    k(0x45, "f12", "F12", "F12", "", 111, 0x58, Function),
    k(0x46, "print_screen", "F13", "PrtSc", "", 105, 0xE037, System),
    k(0x47, "scroll_lock", "F14", "ScrLk", "", 107, 0x46, System),
    k(0x48, "pause", "F15", "Pause", "", 113, 0x45, System),
    k(0x49, "insert", "help", "Ins", "", 114, 0xE052, Nav),
    k(0x4A, "home", "home", "Home", "\u{2196}", 115, 0xE047, Nav),
    k(0x4B, "page_up", "page up", "PgUp", "\u{21DE}", 116, 0xE049, Nav),
    k(0x4C, "delete", "del", "Del", "\u{2326}", 117, 0xE053, Edit),
    k(0x4D, "end", "end", "End", "\u{2198}", 119, 0xE04F, Nav),
    k(0x4E, "page_down", "page down", "PgDn", "\u{21DF}", 121, 0xE051, Nav),
    k(0x4F, "right", "\u{2192}", "\u{2192}", "\u{2192}", 124, 0xE04D, Nav),
    k(0x50, "left", "\u{2190}", "\u{2190}", "\u{2190}", 123, 0xE04B, Nav),
    k(0x51, "down", "\u{2193}", "\u{2193}", "\u{2193}", 125, 0xE050, Nav),
    k(0x52, "up", "\u{2191}", "\u{2191}", "\u{2191}", 126, 0xE048, Nav),
    k(0x53, "num_lock", "clear", "Num", "", 71, 0xE045, Numpad),
    k(0x54, "kp_slash", "/", "/", "", 75, 0xE035, Numpad),
    k(0x55, "kp_asterisk", "*", "*", "", 67, 0x37, Numpad),
    k(0x56, "kp_minus", "-", "-", "", 78, 0x4A, Numpad),
    k(0x57, "kp_plus", "+", "+", "", 69, 0x4E, Numpad),
    k(0x58, "kp_enter", "enter", "Enter", "\u{2324}", 76, 0xE01C, Numpad),
    k(0x59, "kp_1", "1", "1", "", 83, 0x4F, Numpad),
    k(0x5A, "kp_2", "2", "2", "", 84, 0x50, Numpad),
    k(0x5B, "kp_3", "3", "3", "", 85, 0x51, Numpad),
    k(0x5C, "kp_4", "4", "4", "", 86, 0x4B, Numpad),
    k(0x5D, "kp_5", "5", "5", "", 87, 0x4C, Numpad),
    k(0x5E, "kp_6", "6", "6", "", 88, 0x4D, Numpad),
    k(0x5F, "kp_7", "7", "7", "", 89, 0x47, Numpad),
    k(0x60, "kp_8", "8", "8", "", 91, 0x48, Numpad),
    k(0x61, "kp_9", "9", "9", "", 92, 0x49, Numpad),
    k(0x62, "kp_0", "0", "0", "", 82, 0x52, Numpad),
    k(0x63, "kp_period", ".", ".", "", 65, 0x53, Numpad),
    k(0x64, "non_us_backslash", "\u{00A7}", "<", "", 10, 0x56, Intl),
    k(0x65, "menu", "menu", "Menu", "\u{2630}", 110, 0xE05D, System),
    k(0x67, "kp_equal", "=", "=", "", 81, 0x59, Numpad),
    k(0x68, "f13", "F13", "F13", "", 105, 0x64, Function),
    k(0x69, "f14", "F14", "F14", "", 107, 0x65, Function),
    k(0x6A, "f15", "F15", "F15", "", 113, 0x66, Function),
    k(0x6B, "f16", "F16", "F16", "", 106, 0x67, Function),
    k(0x6C, "f17", "F17", "F17", "", 64, 0x68, Function),
    k(0x6D, "f18", "F18", "F18", "", 79, 0x69, Function),
    k(0x6E, "f19", "F19", "F19", "", 80, 0x6A, Function),
    k(0x6F, "f20", "F20", "F20", "", 90, 0x6B, Function),
    k(0x70, "f21", "F21", "F21", "", -1, 0x6C, Function),
    k(0x71, "f22", "F22", "F22", "", -1, 0x6D, Function),
    k(0x72, "f23", "F23", "F23", "", -1, 0x6E, Function),
    k(0x73, "f24", "F24", "F24", "", -1, 0x76, Function),
    k(0x87, "intl_ro", "_", "_", "", 94, 0x73, Intl),
    k(0x88, "intl_kana", "kana", "Kana", "", -1, 0x70, Intl),
    k(0x89, "intl_yen", "\u{00A5}", "\u{00A5}", "", 93, 0x7D, Intl),
    k(0x8A, "intl_henkan", "henkan", "Henkan", "", -1, 0x79, Intl),
    k(0x8B, "intl_muhenkan", "muhenkan", "Muhenkan", "", -1, 0x7B, Intl),
    k(0x90, "lang_1", "\u{304B}\u{306A}", "\u{304B}\u{306A}", "", 104, 0x72, Intl),
    k(0x91, "lang_2", "\u{82F1}\u{6570}", "\u{82F1}\u{6570}", "", 102, 0x71, Intl),
    k(0xE0, "left_control", "control", "Ctrl", "\u{2303}", 59, 0x1D, Modifier),
    k(0xE1, "left_shift", "shift", "Shift", "\u{21E7}", 56, 0x2A, Modifier),
    k(0xE2, "left_alt", "option", "Alt", "\u{2325}", 58, 0x38, Modifier),
    k(0xE3, "left_command", "command", "Win", "\u{2318}", 55, 0xE05B, Modifier),
    k(0xE4, "right_control", "control", "Ctrl", "\u{2303}", 62, 0xE01D, Modifier),
    k(0xE5, "right_shift", "shift", "Shift", "\u{21E7}", 60, 0x36, Modifier),
    k(0xE6, "right_alt", "option", "Alt", "\u{2325}", 61, 0xE038, Modifier),
    k(0xE7, "right_command", "command", "Win", "\u{2318}", 54, 0xE05C, Modifier),
    k(0x100, "fn", "fn", "Fn", "\u{1F310}", 63, 0, Modifier),
    k(0x101, "brightness_down", "dim", "Dim", "\u{1F505}", 1003, 0, Media),
    k(0x102, "brightness_up", "bright", "Bright", "\u{1F506}", 1002, 0, Media),
    k(0x103, "mission_control", "mission", "Tasks", "", 160, 0, Media),
    k(0x104, "launchpad", "launch", "Apps", "", 131, 0, Media),
    k(0x105, "keyboard_light_down", "light -", "Light -", "", 1022, 0, Media),
    k(0x106, "keyboard_light_up", "light +", "Light +", "", 1021, 0, Media),
    k(0x107, "media_previous", "prev", "Prev", "\u{23EE}", 1018, 0xE010, Media),
    k(0x108, "media_play", "play", "Play", "\u{23EF}", 1016, 0xE022, Media),
    k(0x109, "media_next", "next", "Next", "\u{23ED}", 1017, 0xE019, Media),
    k(0x10A, "mute", "mute", "Mute", "\u{1F507}", 1007, 0xE020, Media),
    k(0x10B, "volume_down", "vol -", "Vol -", "\u{1F509}", 1001, 0xE02E, Media),
    k(0x10C, "volume_up", "vol +", "Vol +", "\u{1F50A}", 1000, 0xE030, Media),
    k(0x10D, "eject", "eject", "Eject", "\u{23CF}", 1014, 0, Media),
    k(0x10E, "spotlight", "search", "Search", "", 177, 0xE065, Media),
    k(0x10F, "dictation", "dictate", "Dictate", "", 176, 0, Media),
    k(0x110, "do_not_disturb", "focus", "Focus", "", 178, 0, Media),
    k(0x120, "mouse_left", "click", "Click", "", -1, 0, Mouse),
    k(0x121, "mouse_right", "right click", "R click", "", -1, 0, Mouse),
    k(0x122, "mouse_middle", "mid click", "M click", "", -1, 0, Mouse),
    k(0x123, "mouse_back", "back", "Back", "", -1, 0, Mouse),
    k(0x124, "mouse_forward", "forward", "Fwd", "", -1, 0, Mouse),
    k(0x125, "wheel_up", "scroll \u{2191}", "Scroll \u{2191}", "", -1, 0, Mouse),
    k(0x126, "wheel_down", "scroll \u{2193}", "Scroll \u{2193}", "", -1, 0, Mouse),
    k(0x127, "wheel_left", "scroll \u{2190}", "Scroll \u{2190}", "", -1, 0, Mouse),
    k(0x128, "wheel_right", "scroll \u{2192}", "Scroll \u{2192}", "", -1, 0, Mouse),
    k(0x129, "pointer_up", "ptr \u{2191}", "Ptr \u{2191}", "", -1, 0, Mouse),
    k(0x12A, "pointer_down", "ptr \u{2193}", "Ptr \u{2193}", "", -1, 0, Mouse),
    k(0x12B, "pointer_left", "ptr \u{2190}", "Ptr \u{2190}", "", -1, 0, Mouse),
    k(0x12C, "pointer_right", "ptr \u{2192}", "Ptr \u{2192}", "", -1, 0, Mouse),
];

/// Other spellings accepted in profile files.
static ALIASES: &[(&str, &str)] = &[
    ("esc", "escape"),
    ("return", "enter"),
    ("del", "delete"),
    ("forward_delete", "delete"),
    ("bksp", "backspace"),
    ("spacebar", "space"),
    ("caps", "caps_lock"),
    ("capslock", "caps_lock"),
    ("dash", "minus"),
    ("hyphen", "minus"),
    ("equals", "equal"),
    ("plus", "equal"),
    ("backtick", "grave"),
    ("apostrophe", "quote"),
    ("dot", "period"),
    ("pgup", "page_up"),
    ("pgdn", "page_down"),
    ("left_arrow", "left"),
    ("right_arrow", "right"),
    ("up_arrow", "up"),
    ("down_arrow", "down"),
    ("iso", "non_us_backslash"),
    ("section", "non_us_backslash"),
    ("application", "menu"),
    ("globe", "fn"),
    ("play_pause", "media_play"),
    ("control", "left_control"),
    ("ctrl", "left_control"),
    ("lctrl", "left_control"),
    ("rctrl", "right_control"),
    ("left_ctrl", "left_control"),
    ("right_ctrl", "right_control"),
    ("shift", "left_shift"),
    ("lshift", "left_shift"),
    ("rshift", "right_shift"),
    ("alt", "left_alt"),
    ("lalt", "left_alt"),
    ("ralt", "right_alt"),
    ("altgr", "right_alt"),
    ("option", "left_alt"),
    ("opt", "left_alt"),
    ("left_option", "left_alt"),
    ("right_option", "right_alt"),
    ("command", "left_command"),
    ("cmd", "left_command"),
    ("lcmd", "left_command"),
    ("rcmd", "right_command"),
    ("win", "left_command"),
    ("lwin", "left_command"),
    ("rwin", "right_command"),
    ("meta", "left_command"),
    ("super", "left_command"),
    ("gui", "left_command"),
    ("left_cmd", "left_command"),
    ("right_cmd", "right_command"),
    ("left_win", "left_command"),
    ("right_win", "right_command"),
    ("left_meta", "left_command"),
    ("right_meta", "right_command"),
    ("left_gui", "left_command"),
    ("right_gui", "right_command"),
];

impl Key {
    pub const A: Key = Key(0x04);
    pub const Z: Key = Key(0x1D);
    pub const ENTER: Key = Key(0x28);
    pub const ESCAPE: Key = Key(0x29);
    pub const BACKSPACE: Key = Key(0x2A);
    pub const TAB: Key = Key(0x2B);
    pub const SPACE: Key = Key(0x2C);
    pub const MINUS: Key = Key(0x2D);
    pub const CAPS_LOCK: Key = Key(0x39);
    pub const F18: Key = Key(0x6D);
    pub const F20: Key = Key(0x6F);
    pub const DELETE: Key = Key(0x4C);
    pub const LEFT_CONTROL: Key = Key(0xE0);
    pub const LEFT_SHIFT: Key = Key(0xE1);
    pub const LEFT_ALT: Key = Key(0xE2);
    pub const LEFT_COMMAND: Key = Key(0xE3);
    pub const RIGHT_CONTROL: Key = Key(0xE4);
    pub const RIGHT_SHIFT: Key = Key(0xE5);
    pub const RIGHT_ALT: Key = Key(0xE6);
    pub const RIGHT_COMMAND: Key = Key(0xE7);
    pub const FN: Key = Key(0x100);
    pub const POINTER_UP: Key = Key(0x129);
    pub const POINTER_RIGHT: Key = Key(0x12C);
    pub const MOUSE_LEFT: Key = Key(0x120);
    pub const WHEEL_UP: Key = Key(0x125);
    pub const WHEEL_RIGHT: Key = Key(0x128);

    pub fn info(self) -> Option<&'static KeyInfo> {
        KEYS.iter().find(|i| i.key == self)
    }

    pub fn name(self) -> &'static str {
        self.info().map(|i| i.name).unwrap_or("unknown")
    }

    pub fn from_name(name: &str) -> Option<Key> {
        let n = name.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        let n = if name.trim() == "-" { "minus".to_string() } else { n };
        let n = ALIASES.iter().find(|(a, _)| *a == n).map(|(_, c)| c.to_string()).unwrap_or(n);
        KEYS.iter().find(|i| i.name == n).map(|i| i.key)
    }

    pub fn label(self, flavor: Flavor) -> &'static str {
        match self.info() {
            Some(i) => match flavor {
                Flavor::Mac => i.mac_label,
                Flavor::Pc => i.pc_label,
            },
            None => "?",
        }
    }

    /// Long name for lists and the inspector, e.g. "Left Command".
    pub fn title(self, flavor: Flavor) -> String {
        let Some(i) = self.info() else { return "Unknown key".into() };
        let side = if i.name.starts_with("left_") && i.group == Modifier {
            "Left "
        } else if i.name.starts_with("right_") && i.group == Modifier {
            "Right "
        } else {
            ""
        };
        let base = match (i.group, flavor) {
            (Modifier, Flavor::Mac) => cap_first(i.mac_label),
            (Modifier, Flavor::Pc) => match i.pc_label {
                "Ctrl" => "Control".to_string(),
                "Caps" => "Caps Lock".to_string(),
                "Win" => "Windows".to_string(),
                o => o.to_string(),
            },
            (Letter, _) | (Digit, _) | (Function, _) => i.mac_label.to_string(),
            (Numpad, _) => format!("Keypad {}", i.name.trim_start_matches("kp_").replace('_', " ")),
            _ => cap_first(&i.name.replace('_', " ")),
        };
        format!("{side}{base}")
    }

    pub fn is_modifier(self) -> bool {
        (0xE0..=0xE7).contains(&self.0) || self == Key::FN
    }
    pub fn is_letter(self) -> bool {
        (0x04..=0x1D).contains(&self.0)
    }
    pub fn is_digit(self) -> bool {
        (0x1E..=0x27).contains(&self.0)
    }
    pub fn is_mouse(self) -> bool {
        (0x120..=0x12C).contains(&self.0)
    }
    /// Bit in a modifier mask: bits 0..8 are the eight modifier keys, 0x1000 is fn.
    pub fn mod_bit(self) -> u16 {
        if (0xE0..=0xE7).contains(&self.0) {
            1 << (self.0 - 0xE0)
        } else if self == Key::FN {
            Mods::FN
        } else {
            0
        }
    }

    pub fn from_mac(vk: u16) -> Option<Key> {
        // F13..F15 share virtual key codes with print screen, scroll lock and pause.
        match vk {
            105 => return Some(Key(0x68)),
            107 => return Some(Key(0x69)),
            113 => return Some(Key(0x6A)),
            _ => {}
        }
        KEYS.iter().find(|i| i.mac == vk as i16 && i.mac < 1000).map(|i| i.key)
    }
    pub fn from_mac_media(nx: u16) -> Option<Key> {
        KEYS.iter().find(|i| i.mac == 1000 + nx as i16).map(|i| i.key)
    }
    pub fn from_win(scan: u16) -> Option<Key> {
        if scan == 0 {
            return None;
        }
        KEYS.iter().find(|i| i.win == scan).map(|i| i.key)
    }
}

fn cap_first(s: &str) -> String {
    let mut out = String::new();
    let mut up = true;
    for c in s.chars() {
        if up {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        up = c == ' ';
    }
    out
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A set of modifiers. Bits 0..8 name one key each (left control … right command);
/// bits 8..12 mean "either side"; 0x1000 is fn.
#[derive(Copy, Clone, PartialEq, Eq, Default, Debug, Hash)]
pub struct Mods(pub u16);

impl Mods {
    pub const CTRL: u16 = 0x100;
    pub const SHIFT: u16 = 0x200;
    pub const ALT: u16 = 0x400;
    pub const CMD: u16 = 0x800;
    pub const FN: u16 = 0x1000;
    /// Left and right key bits of each kind, in the order control, shift, alt, command.
    pub const SIDES: [(u16, u16); 4] = [(0x01, 0x10), (0x02, 0x20), (0x04, 0x40), (0x08, 0x80)];

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn count(self) -> u32 {
        self.0.count_ones()
    }

    pub fn parse_one(token: &str) -> Option<u16> {
        Some(match token.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Self::CTRL,
            "shift" => Self::SHIFT,
            "alt" | "opt" | "option" => Self::ALT,
            "cmd" | "command" | "win" | "meta" | "super" | "gui" => Self::CMD,
            "fn" | "globe" => Self::FN,
            other => {
                let key = Key::from_name(other)?;
                if !key.is_modifier() {
                    return None;
                }
                key.mod_bit()
            }
        })
    }

    /// Does the set of held modifier keys satisfy this set? Returns the held keys that
    /// take part in the match. Modifiers that are held but not named are allowed unless
    /// `exact` is set.
    pub fn matches(self, held: u16, exact: bool) -> Option<u16> {
        let mut matched = 0u16;
        let mut kinds_named = 0u16;
        for (i, (l, r)) in Self::SIDES.iter().enumerate() {
            let either = Self::CTRL << i;
            if self.0 & either != 0 {
                if held & (l | r) == 0 {
                    return None;
                }
                matched |= held & (l | r);
                kinds_named |= either;
            }
            for bit in [l, r] {
                if self.0 & bit != 0 {
                    if held & bit == 0 {
                        return None;
                    }
                    matched |= bit;
                    kinds_named |= either;
                }
            }
        }
        if self.0 & Self::FN != 0 {
            if held & Self::FN == 0 {
                return None;
            }
            matched |= Self::FN;
        }
        if exact && held & !matched != 0 {
            return None;
        }
        let _ = kinds_named;
        Some(matched)
    }

    /// The keys to press for this set; "either side" means the left key.
    pub fn keys(self) -> Vec<Key> {
        let mut out = Vec::new();
        for (i, (l, r)) in Self::SIDES.iter().enumerate() {
            let either = Self::CTRL << i;
            if self.0 & (l | either) != 0 {
                out.push(Key(0xE0 + i as u16));
            }
            if self.0 & r != 0 {
                out.push(Key(0xE4 + i as u16));
            }
        }
        if self.0 & Self::FN != 0 {
            out.push(Key::FN);
        }
        out
    }

    pub fn key_mask(self) -> u16 {
        self.keys().iter().fold(0, |m, k| m | k.mod_bit())
    }

    pub fn write(self, out: &mut String) {
        const KIND: [&str; 4] = ["ctrl", "shift", "alt", "cmd"];
        const LEFT: [&str; 4] = ["left_control", "left_shift", "left_alt", "left_command"];
        const RIGHT: [&str; 4] = ["right_control", "right_shift", "right_alt", "right_command"];
        if self.0 & Self::FN != 0 {
            out.push_str("fn+");
        }
        for i in 0..4 {
            let (l, r) = Self::SIDES[i];
            if self.0 & (Self::CTRL << i) != 0 {
                out.push_str(KIND[i]);
                out.push('+');
            }
            if self.0 & l != 0 {
                out.push_str(LEFT[i]);
                out.push('+');
            }
            if self.0 & r != 0 {
                out.push_str(RIGHT[i]);
                out.push('+');
            }
        }
    }

    /// Short symbols for display: ⌃⇧⌥⌘ on a Mac, "Ctrl+Shift+" on a PC.
    pub fn display(self, flavor: Flavor) -> String {
        let mut s = String::new();
        let any = |i: usize| {
            let (l, r) = Self::SIDES[i];
            self.0 & (l | r | (Self::CTRL << i)) != 0
        };
        match flavor {
            Flavor::Mac => {
                if self.0 & Self::FN != 0 {
                    s.push_str("fn ");
                }
                for (i, sym) in ["\u{2303}", "\u{21E7}", "\u{2325}", "\u{2318}"].iter().enumerate() {
                    // Apple order: control, option, shift, command.
                    let _ = (i, sym);
                }
                for i in [0usize, 2, 1, 3] {
                    if any(i) {
                        s.push_str(["\u{2303}", "\u{21E7}", "\u{2325}", "\u{2318}"][i]);
                    }
                }
            }
            Flavor::Pc => {
                if self.0 & Self::FN != 0 {
                    s.push_str("Fn+");
                }
                for i in [0usize, 3, 2, 1] {
                    if any(i) {
                        s.push_str(["Ctrl+", "Shift+", "Alt+", "Win+"][i]);
                    }
                }
            }
        }
        s
    }
}

/// A key with modifiers, e.g. `cmd+shift+4`.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
pub struct Chord {
    pub mods: Mods,
    pub key: Key,
}

impl Chord {
    pub fn parse(text: &str) -> Option<Chord> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        // "+" cannot be a separator and a key at once; the key for "+" is "equal".
        let parts: Vec<&str> = text.split('+').map(|p| p.trim()).collect();
        let (last, mods) = parts.split_last()?;
        let key = Key::from_name(last)?;
        let mut bits = 0u16;
        for m in mods {
            bits |= Mods::parse_one(m)?;
        }
        Some(Chord { mods: Mods(bits), key })
    }

    pub fn to_text(self) -> String {
        let mut s = String::new();
        self.mods.write(&mut s);
        s.push_str(self.key.name());
        s
    }

    pub fn display(self, flavor: Flavor) -> String {
        let mut s = self.mods.display(flavor);
        let label = self.key.label(flavor);
        if label.chars().count() == 1 {
            s.push_str(label);
        } else {
            if flavor == Flavor::Mac && !s.is_empty() {
                s.push(' ');
            }
            s.push_str(label);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_round_trip() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                assert_ne!(a.name, b.name);
                assert_ne!(a.key, b.key);
            }
            assert_eq!(Key::from_name(a.name), Some(a.key), "{}", a.name);
        }
    }

    #[test]
    fn aliases_resolve() {
        for (alias, canon) in ALIASES {
            assert!(Key::from_name(canon).is_some(), "{canon}");
            assert_eq!(Key::from_name(alias), Key::from_name(canon), "{alias}");
        }
        assert_eq!(Key::from_name("Caps Lock"), Some(Key::CAPS_LOCK));
        assert_eq!(Key::from_name("-"), Some(Key::MINUS));
    }

    #[test]
    fn platform_codes_round_trip() {
        for i in KEYS {
            if i.mac >= 0 && i.mac < 1000 && !matches!(i.name, "print_screen" | "scroll_lock" | "pause") {
                assert_eq!(Key::from_mac(i.mac as u16), Some(i.key), "{}", i.name);
            }
            if i.win != 0 {
                assert_eq!(Key::from_win(i.win), Some(i.key), "{}", i.name);
            }
        }
    }

    #[test]
    fn chords() {
        let c = Chord::parse("cmd+shift+4").unwrap();
        assert_eq!(c.key, Key(0x21));
        assert_eq!(c.mods.0, Mods::CMD | Mods::SHIFT);
        assert_eq!(c.to_text(), "shift+cmd+4");
        assert_eq!(Chord::parse(&c.to_text()), Some(c));
        let c = Chord::parse("right_alt+a").unwrap();
        assert_eq!(c.mods.0, 0x40);
        assert!(Chord::parse("cmd+nothing").is_none());
        assert!(Chord::parse("a+b").is_none());
    }

    #[test]
    fn modifier_matching() {
        let ctrl = Mods(Mods::CTRL);
        assert_eq!(ctrl.matches(0x01, false), Some(0x01));
        assert_eq!(ctrl.matches(0x10, false), Some(0x10));
        assert_eq!(ctrl.matches(0x03, false), Some(0x01));
        assert_eq!(ctrl.matches(0x03, true), None);
        assert_eq!(ctrl.matches(0x02, false), None);
        let right_alt = Mods(0x40);
        assert_eq!(right_alt.matches(0x04, false), None);
        assert_eq!(right_alt.matches(0x40, false), Some(0x40));
        assert_eq!(Mods(Mods::CMD | Mods::SHIFT).keys(), vec![Key::LEFT_SHIFT, Key::LEFT_COMMAND]);
    }
}
