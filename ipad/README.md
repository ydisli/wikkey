# Wikkey for iPad and iPhone

An on-screen keyboard you lay out yourself. This folder holds the iPadOS and
iOS part of Wikkey: an app, and the keyboard it installs.

iPadOS does not let an app change what the keys of a hardware keyboard do, so
this part of Wikkey does not try. It replaces the on-screen keyboard instead.
For a hardware keyboard, the system's own setting is at Settings > General >
Keyboard > Hardware Keyboard > Modifier Keys; it swaps Caps Lock, Control,
Option, Command and Globe, and nothing else.

## What it does

The keyboard

- Boards: English QWERTY, Turkish Q, Turkish F, German QWERTZ, French AZERTY,
  Spanish, Dvorak, Colemak, a numeric pad and a board of symbols for code. Any
  number of them can be in the keyboard at once, with a key to step through
  them.
- Hold a key for its alternates, then slide to one and let go.
- Swipe down on a key for its second symbol.
- Backspace and the arrow keys repeat while held, with an adjustable wait and
  rate. A swipe left on backspace deletes a word.
- A drag along the space bar moves the cursor.
- Shift once for one capital, twice for caps lock. Capitals after the end of a
  sentence. Two spaces make a full stop.
- An optional number row and an optional row of arrow keys.
- A split layout on iPad, and a one-handed layout on iPhone that can sit at
  either side.
- Adjustable height, gap between keys and legend size.
- The pressed key shown above the finger, and the system's key click.
- Keys drawn as sculpted keycaps on a dark plate, in one of five keycap sets
  shared with the desktop app: Bone and slate (the default), Graphite,
  Porcelain and aluminium, Olive and clay, and Indigo and paper. The keyboard
  looks the same in light and dark; the app's own screens follow the system.

Each behaviour can be switched off in the app, and the keycap set is chosen there.

The app

- Shows each board as a drawing of itself and chooses which are in the keyboard.
- Edits a copy of any board: what each key types on each layer, what it offers
  when held, its swipe, its width and its role. A key can be disabled; it keeps
  its place and is drawn as a pulled cap: the switch and its stem, no cap.
- Duplicates, renames and deletes boards of your own.
- Saves a board as a file, shares it, and imports one. The format is plain
  JSON and is described in [BOARDS.md](BOARDS.md).
- Has a field for trying the keyboard, and a page on turning it on.

## Privacy

- The keyboard never asks for Full Access. `RequestsOpenAccess` is `false` in
  its Info.plist, so the system keeps it away from the network.
- There is no network code in the app or the keyboard, no analytics and no
  crash reporting.
- Nothing typed is stored or logged. The keyboard reads the text beside the
  cursor only to decide on a capital letter, a full stop or how far a word
  reaches, and keeps none of it.
- The app saves boards and options in an App Group folder on the device. The
  keyboard only reads that folder. The one thing the keyboard saves itself is
  which board was last shown.
- A board file leaves the device only when it is saved or shared by hand.

## Limits worth knowing

- Not yet run on a device. In the simulator the keyboard reads the boards and
  options the app saved. Apple's documentation says a keyboard without Full
  Access shares no folder with its app, while reading such a folder is widely
  reported to work on devices; which of the two holds has to be seen on a real
  iPad. If it cannot read them, the keyboard shows the built-in board for the
  device's language with the default options, and boards of your own do not
  reach it.
- Looked at on an iPad in portrait only. The iPhone layout, the one-handed
  layout and landscape are covered by the command-line checks but have not
  been looked at on a screen.
- No haptics: the system allows a keyboard to use them only with Full Access.
- The key click is the system's and sounds only when keyboard sound is on in
  the device's Settings.
- The up and down arrows follow lines that end in a line break. The system does
  not tell a keyboard where text wraps.
- The system does not show a third-party keyboard in password fields or where
  an app forbids it.
- No autocorrection, suggestions or dictation.
- The alternates and the key preview are drawn inside the keyboard's own area,
  so on the top row they sit over the row rather than above the keyboard.

## Building

Needed: a Mac with Xcode 16 or later. The project is written by hand and uses
no packages; nothing is downloaded. The app and the keyboard run on iPadOS and
iOS 17 or later.

### In the simulator

Open `Wikkey.xcodeproj`, choose the `Wikkey` scheme and a simulator, and run.
Or, from the repository's top folder:

```sh
xcodebuild -project ipad/Wikkey.xcodeproj -scheme Wikkey \
  -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
  CODE_SIGN_IDENTITY=- build
```

Then turn the keyboard on in the simulator as on a device (below). The
simulator shows its on-screen keyboard only when I/O > Keyboard > Connect
Hardware Keyboard is off.

### On a device

The project carries no signing team. Before the first build:

1. In Xcode, select the project, and for both targets (`Wikkey` and
   `WikkeyKeyboard`) choose your team under Signing & Capabilities.
2. Bundle identifiers and the App Group belong to one developer account, so
   change the two build settings at the project level to names of your own:
   - `WIKKEY_BUNDLE_ID`, for example `org.example.wikkey` (the keyboard becomes
     `org.example.wikkey.keyboard`);
   - `WIKKEY_APP_GROUP`, for example `group.org.example.wikkey`.

   Both targets, both entitlements files and both Info.plist files take their
   values from these two settings; nothing else needs editing.
3. Run the `Wikkey` scheme on the device.

### Turning the keyboard on

1. Open Settings > General > Keyboard > Keyboards > Add New Keyboard and choose
   Wikkey.
2. In any text field, hold the globe key and choose Wikkey.

There is no Full Access switch to turn on.

If the keyboard cannot read what the app saved, it still works: it shows the
built-in board for the device's language with the default options.

## Tests

The layout, the board format and the typing rules are plain Swift without
UIKit, in `Shared/Core`. They are checked from the command line:

```sh
ipad/Tests/run.sh
```

This compiles those files with the checks in `Tests/main.swift` and runs them
on the Mac. It needs only the Swift compiler that comes with Xcode.

## Layout of this folder

| Path             | Holds |
| ---------------- | ----- |
| `App/`           | The app, in SwiftUI |
| `Keyboard/`      | The keyboard extension's view controller |
| `Shared/Core/`   | Board format, layout, typing rules and storage; no UIKit |
| `Shared/UI/`     | The colours and keycap sets, the keycap drawing, and the view that draws and handles the keys, used by the keyboard and by the app's previews |
| `Boards/`        | The built-in boards |
| `Config/`        | Info.plist additions and entitlements for both targets |
| `Tests/`         | Command-line checks |
| `Tools/`         | The script that drew the app icon |
| `BOARDS.md`      | The board file format |

## Licence

MIT, as for the rest of Wikkey; see `LICENSE` in the repository's top folder.
Copyright (c) The Wikkey authors.
