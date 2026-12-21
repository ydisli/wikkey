# The profile format

A profile is one JSON file. It holds data only: nothing in it can run a program. The same
file works on macOS and on Windows.

```json
{
  "wikkey": 1,
  "name": "Arrows under the right hand",
  "description": "Hold Caps Lock and I, J, K, L become the arrow keys.",
  "settings": { "hold_mode": "on_other_press" },
  "layers": [
    {
      "name": "Base",
      "keys": {
        "caps_lock": { "tap": "escape", "hold": { "layer": "Arrows" } }
      }
    },
    {
      "name": "Arrows",
      "keys": { "i": "up", "j": "left", "k": "down", "l": "right" }
    }
  ],
  "shortcuts": [
    { "from": "ctrl+c", "to": "cmd+c", "note": "Copy" }
  ],
  "combos": [
    { "keys": ["j", "k"], "to": "escape" }
  ]
}
```

`"wikkey": 1` is the version of the format and must be there. Everything else can be left
out. Settings a newer version adds are skipped by an older one, so files keep loading.

Check a file without opening the app:

```sh
wikkey --check my-profile.json
```

## Keys

Keys go by name. `wikkey --keys` prints every name with a description.

| Group | Names |
| --- | --- |
| Letters and digits | `a` to `z`, `0` to `9` |
| Punctuation | `minus` `equal` `left_bracket` `right_bracket` `backslash` `semicolon` `quote` `grave` `comma` `period` `slash` |
| Editing | `enter` `escape` `backspace` `tab` `space` `delete` |
| Modifiers | `left_control` `left_shift` `left_alt` `left_command` `right_control` `right_shift` `right_alt` `right_command` `caps_lock` `fn` |
| Navigation | `insert` `home` `end` `page_up` `page_down` `left` `right` `up` `down` |
| Function keys | `f1` to `f24` |
| Number pad | `num_lock` `kp_0` to `kp_9` `kp_period` `kp_enter` `kp_plus` `kp_minus` `kp_asterisk` `kp_slash` `kp_equal` |
| Media and display | `brightness_down` `brightness_up` `mission_control` `launchpad` `keyboard_light_down` `keyboard_light_up` `media_previous` `media_play` `media_next` `mute` `volume_down` `volume_up` `eject` `spotlight` `dictation` `do_not_disturb` |
| Mouse | `mouse_left` `mouse_right` `mouse_middle` `mouse_back` `mouse_forward` `wheel_up` `wheel_down` `wheel_left` `wheel_right` `pointer_up` `pointer_down` `pointer_left` `pointer_right` |
| International | `non_us_hash` `non_us_backslash` `intl_ro` `intl_kana` `intl_yen` `intl_henkan` `intl_muhenkan` `lang_1` `lang_2` |
| System | `print_screen` `scroll_lock` `pause` `menu` |

A key name means the key in that position on a US keyboard. `semicolon` is the key to the
right of L, whatever letter the layout of the system puts on it. `left_alt` is Option on an
Apple keyboard, `left_command` is the Windows key on a PC keyboard.

A shortcut is modifiers and a key joined with `+`: `ctrl+c`, `cmd+shift+4`, `alt+left`.
The modifiers are `ctrl`, `shift`, `alt` and `cmd` for either side, or a side by name:
`left_shift+a`.

## Layers

`layers` is a list. The first is the base layer and is always on. Each layer has:

| Field | Meaning |
| --- | --- |
| `name` | The name other keys refer to |
| `keys` | An object: key name to action |
| `block` | `true`: keys not set on this layer do nothing while it is on. Otherwise they fall through to the layer below |
| `apps` | The layer switches itself on while one of these apps is in front |

## Actions

An action is what a key does. Simple ones are text, the rest are objects.

| Written as | Does |
| --- | --- |
| `"escape"` | Acts as another key |
| `"cmd+shift+4"` | Sends a shortcut |
| `"none"` | Does nothing |
| `"transparent"` | Falls through to the layer below |
| `{ "tap": A, "hold": B }` | A when tapped, B when held. `"ms": 180` gives this key its own hold time |
| `{ "taps": [A, B, C] }` | By number of taps, one to five |
| `{ "layer": "Name" }` | The layer is on while the key is held |
| `{ "toggle_layer": "Name" }` | Switches the layer on and off |
| `{ "oneshot_layer": "Name" }` | The layer is on for the next key only |
| `{ "to_layer": "Name" }` | Makes the layer the base until another one is chosen |
| `{ "sticky": "left_shift" }` | The modifier waits for the next key |
| `{ "text": "ğ", "shift": "Ğ" }` | Types text; `shift` is typed when Shift is down |
| `{ "macro": [ ... ] }` | Steps in a row, see below |
| `{ "toggle": "w" }` | Holds a key down until pressed again |
| `{ "turbo": "space", "ms": 60 }` | Presses the key again and again while held |
| `"caps_word"` | Capitals until the word ends |
| `"lock_keyboard"` | Switches every key off; the same key unlocks |
| `{ "profile": "Name" }` | Switches to another profile |
| `"next_profile"` | Switches to the next profile |
| `"pause"` | Pauses and resumes Wikkey |
| `"onscreen"` | Shows and hides the on-screen keyboard |

Actions nest: the tap and hold of a key can be any action, including a layer or a macro.

A macro step is one of:

| Step | Does |
| --- | --- |
| `"cmd+c"` | Taps a key or shortcut |
| `{ "text": "Kind regards" }` | Types text |
| `{ "wait": 200 }` | Waits, in milliseconds, at most 10 000 |
| `{ "down": "left_shift" }` | Presses a key and keeps it down |
| `{ "up": "left_shift" }` | Releases it |

## Shortcuts

Each entry of `shortcuts` turns one key press with modifiers into something else.

| Field | Meaning |
| --- | --- |
| `from` | The shortcut that is pressed, such as `"ctrl+c"`. A key without modifiers is allowed |
| `to` | Any action |
| `only` | A list of apps the rule applies in |
| `except` | A list of apps the rule does not apply in |
| `exact` | `true`: the rule applies only when no other modifier is held |
| `note` | A line to remember what the rule is for |

Apps are named by bundle identifier on macOS (`com.apple.Safari`) and by program name on
Windows (`notepad.exe`). A `*` at the end matches the rest: `com.jetbrains.*`.

## Combinations

Each entry of `combos` has `keys`, a list of two or more key names, and `to`, an action.
The keys have to go down within `combo_ms` of each other.

## Settings

All are optional. The value shown is the one used when a setting is left out.

| Setting | Default | Meaning |
| --- | --- | --- |
| `tap_ms` | 200 | How long a tap-and-hold key must be down to count as held |
| `hold_mode` | `"timeout"` | When a key becomes held: `"timeout"`, `"on_other_press"` or `"on_other_release"` |
| `retro_tap` | false | A key held past the time and released alone still sends its tap |
| `quick_tap_ms` | 0 | Tap, then press again within this time and hold, to repeat the tap key |
| `double_tap_ms` | 250 | The longest pause between the taps of a double tap |
| `combo_ms` | 40 | How close together the keys of a combination must be pressed |
| `oneshot_ms` | 3000 | How long a sticky modifier or one-key layer waits. 0 waits for ever |
| `sticky_modifiers` | false | Every modifier waits for the next key |
| `sticky_lock` | true | Two taps lock a sticky modifier until it is tapped again |
| `caps_word_idle_ms` | 5000 | Capitals for one word end after this long without a key |
| `repeat` | `"system"` | Held keys repeat as the system does it, `"off"`, or `"custom"` |
| `repeat_delay_ms` | 350 | With `"custom"`: the wait before repeating |
| `repeat_rate_ms` | 35 | With `"custom"`: the time between repeats |
| `no_repeat` | [] | Keys that never repeat |
| `debounce_ms` | 0 | A press this soon after a release of the same key is ignored |
| `opposing` | [] | Pairs of keys such as `[["a", "d"]]`: the one pressed last wins |
| `pointer_speed` | 900 | Top speed of the pointer keys, in points per second |
| `pointer_accel_ms` | 500 | Time the pointer keys take to reach top speed |
| `wheel_speed` | 12 | Lines per second of the scroll keys |
| `type_delay_ms` | 0 | Pause between typed characters |
| `only_apps` | [] | The profile applies only in these apps |
| `except_apps` | [] | The profile never applies in these apps |
| `capture_caps_lock` | true | macOS: lets Caps Lock be held and tapped like any key |
| `capture_media_keys` | true | macOS: lets the media keys be given other jobs |
| `form` | `"auto"` | The keyboard drawn in the editor |
| `flavor` | `"auto"` | Key names: `"mac"`, `"pc"` or `"auto"` |
| `symbol_legends` | false | ⌘ ⌥ ⇧ ⌃ in place of the words on modifier keys |

## Where profiles are kept

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Wikkey/profiles` |
| Windows | `%APPDATA%\Wikkey\profiles` |

Options, Privacy, "Show folder" opens it. To move a setup to another computer, copy the
files or use Export and Import.
