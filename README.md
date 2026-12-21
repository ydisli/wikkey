# Wikkey

Wikkey changes what the keys of a keyboard do. Give any key another job, switch a key off,
make one key do two things, build layers, and carry the whole setup between a Mac and a
Windows PC in one small text file.

![The Keys view: Caps Lock set to Escape when tapped and Control when held](docs/images/keys.png)

It is free and open source (MIT), written in Rust with no third-party code, and has no
network code at all.

## What it does

- **Any key, another job.** Click a key in the drawing and choose what it does: another key,
  a shortcut, typed text, a macro, a mouse button, pointer movement, or nothing.
- **Switch keys off.** A disabled key gives no reaction at all. Useful for Caps Lock, a
  Windows key that ends a game, or a key that is in the way.
- **One key, two jobs.** Escape when tapped and Control when held. Letters on the home row
  that are modifiers while held. A different job on the second or third tap.
- **Layers.** Hold a key and the keyboard under your fingers becomes arrows, a number pad,
  the mirrored half for one-handed typing, or letters of another language.
- **Shortcut rules.** Control+C sends Command+C. Rules apply everywhere, only in some apps,
  or everywhere except some apps.
- **Combinations.** Two keys pressed at the same moment do something else: J and K for
  Escape, both Shift keys for capitals for one word.
- **Letters of any language.** Keys follow the keyboard layout the system is set to, and a
  key can type any text, so letters that are not on the keyboard can be put on it.
- **An on-screen keyboard.** A floating keyboard that follows the profile and types into
  the app in front. On iPad the same idea ships as a system keyboard that replaces the
  built-in one (see [iPad](#ipad)).
- **A place to try.** The Try view shows what a profile would do with each key press
  before it is switched on.
- **A way out, always.** Both Shift keys and Escape pressed together pause Wikkey, whatever
  the profile says.

![A layer that puts the arrow keys under the right hand](docs/images/layer.png)

## Moving between a Mac and a Windows PC

Profiles for people who switch are built in and can be added with one click:

| Profile | For |
| --- | --- |
| Windows habits on a Mac | Control+C, Control+V, Alt+Tab, Home, End, F2 and F5 work on a Mac the way they do on Windows |
| PC keyboard on a Mac | Puts Alt and Win on a PC keyboard where Option and Command are on an Apple one |
| Mac habits on Windows | The key beside the space bar acts as Command: copy, paste, quit, line start and end |
| Mac habits on Windows, Apple keyboard | The same for an Apple keyboard plugged into a PC |
| Apple keyboard on Windows | Puts Command and Option where Alt and Win are expected |

A profile is one JSON file. The same file works on both systems: keys are stored by what
they are, not by how one system numbers them. The format is described in
[docs/profile-format.md](docs/profile-format.md).

Other ready-made profiles: Caps Lock as Escape and Control, Hyper key, arrows under the
right hand, home row modifiers, one-handed typing, a number pad on the letters, European
letters, Turkish letters, and a profile for games.

![Shortcut rules, in the dark appearance](docs/images/shortcuts.png)

## Everything a key can do

| Job | What happens |
| --- | --- |
| Unchanged | The key does what it always did |
| Does nothing | No reaction |
| Another key | Acts as a different key, including media keys and mouse buttons |
| Key with modifiers | Sends a shortcut such as Command+Shift+4 |
| Tap and hold | One job when tapped, another when held |
| By number of taps | Up to five jobs, by how many times the key is tapped |
| Layer | While held, switched on and off, for the next key only, or as the new base |
| Sticky modifier | Press Shift, release it, then press the letter |
| Type text | Types any text; a second text with Shift |
| Macro | A row of key presses, texts and pauses |
| Hold until pressed again | Keeps a key down, for walking in a game or a push-to-talk key |
| Rapid fire | Presses a key again and again while held |
| Capitals for one word | Capitals until the word ends |
| Lock the keyboard | Every key off, for cleaning; the same key unlocks |
| Switch profile, next profile | Changes the profile from the keyboard |
| Pause, on-screen keyboard | Controls Wikkey itself |

Options per profile include the hold time and how a held key is decided, late taps,
double-tap speed, sticky modifiers for typing shortcuts one key at a time, key repeat at a
speed of your own or off, keys that never repeat, a filter for worn switches that type
twice, opposing keys for games (the last one pressed wins), pointer and scroll speed, a
pause between typed characters, and the apps a profile applies in.

## Privacy and security

- No network code. Wikkey cannot send anything anywhere, and it does not check for updates.
- Key presses are changed and passed on. They are never stored, logged or counted per key.
- Profiles and settings stay in one folder on the computer.
- A profile is data. It cannot run programs or scripts.
- No third-party libraries: the code in this repository is everything that runs.
- Password fields: on macOS the system keeps key presses from every app while one has the
  keyboard, Wikkey included. Keys are unchanged there.

More in [docs/privacy-and-security.md](docs/privacy-and-security.md).

## Install

### macOS

Requires macOS 11 or later.

```sh
scripts/install-mac.sh
open /Applications/Wikkey.app
```

`scripts/install-mac.sh` builds Wikkey and puts it in Applications, where Launchpad,
Spotlight and the Accessibility list find it. `scripts/bundle-mac.sh` only builds
`build/Wikkey.app`.

Wikkey needs the Accessibility permission to read and change key presses. It shows where
to allow it under System Settings, Privacy & Security, Accessibility. Until then profiles
can be edited and tried, but keys are not changed.

### Windows

Requires Windows 10 or later and Rust.

```sh
cargo build --release -p wikkey-app
```

The program is `target\release\wikkey.exe`. No installer and no administrator rights are
needed. See the note on Windows under [Limits](#limits).

### iPad

iPadOS does not let any app change what the keys of a hardware keyboard do. What Wikkey
brings to the iPad and the iPhone is its own on-screen keyboard, which replaces the built-in
one in every app: ten boards (English, Turkish Q and F, German, French, Spanish, Dvorak,
Colemak, a number pad and a board of symbols for code), and every key on a copy of a board
can be changed or switched off. It asks for no "Full Access" and has no network code.
Build it with Xcode from [ipad/](ipad/); see [ipad/README.md](ipad/README.md).

## Limits

- **macOS, the fn key.** fn can be given another job, but the top row keeps reacting to it;
  that happens inside the keyboard.
- **macOS, password fields.** Keys are unchanged while a password field has the keyboard.
- **macOS, per keyboard.** A profile applies to every keyboard that is connected, not to
  one of them.
- **macOS, VoiceOver.** The interface is drawn by Wikkey itself and does not yet describe
  itself to VoiceOver. The menus do.
- **Windows.** The Windows code is written and passes the compiler's type check, but it was
  written without a Windows machine at hand: it has never been built into a program or run
  there. Treat it as untested. Keys are unchanged on the sign-in screen, the screen that
  asks for administrator approval, and in windows of programs running as administrator.
- **iPad and iPhone.** Hardware keyboards cannot be changed; see above. The on-screen
  keyboard has been run in the iPad simulator only, not yet on a device or on an iPhone;
  [ipad/README.md](ipad/README.md) says what that leaves open.

## How it is built

| Part | What it is |
| --- | --- |
| `crates/core` | Keys, the profile format, and the engine that decides what each key press becomes. Pure logic, tested without a keyboard. |
| `crates/ui` | A small window toolkit written for Wikkey: a software rasteriser, the lettering on the keycaps, controls, and the macOS and Windows window code. |
| `crates/hook` | Reading and sending key presses on macOS and Windows. |
| `crates/app` | The app. |
| `profiles/` | The ready-made profiles. |
| `ipad/` | The iPad keyboard, in Swift. |

```sh
cargo test --workspace
```

The letters on the keycaps are a typeface drawn for Wikkey, made of strokes, so that the
keyboard looks the same on every system. Everything else uses the system's own font.

To check that keys really change on a Mac, without typing anything into a document:

```sh
cargo run -p wikkey-hook --example selftest
```

It uses the spare keys F16 to F19 only.

## Licence

MIT. See [LICENSE](LICENSE).
