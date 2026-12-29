# Changes

## 0.1.0

First version.

- Remapping engine: another key, key with modifiers, disabled keys, tap and hold, by number
  of taps, layers (held, switched, for one key, as base), sticky modifiers, typed text,
  macros, hold until pressed again, rapid fire, capitals for one word, keyboard lock,
  profile switching.
- Shortcut rules for all apps, some apps or all but some apps; combinations of keys
  pressed together.
- Profiles as JSON files that work on macOS and Windows; fourteen ready-made profiles,
  five of them for moving between a Mac and a Windows PC.
- macOS app: key editor with a drawn keyboard for ANSI, ISO and PC shapes, shortcut and
  combination editors, options, a view to try a profile, notes, a menu bar item, an
  on-screen keyboard, light and dark appearance.
- Caps Lock can be tapped and held on macOS; media keys and extra mouse buttons can be
  given other jobs.
- Windows: window and keyboard hook code, type-checked but not yet built or run on a
  Windows machine.
- iPad and iPhone: an on-screen system keyboard with boards for several languages.
- Keys drawn flat, in Wikkey's own lettering; a changed key is printed in the ink of
  what it now does (another key, a shortcut, text, tap and hold, a layer), with a
  colour key under the keyboard. Four keycap colourways to choose from.
- Fill a layer with a language: every letter, digit and symbol key types what it types
  in any keyboard layout macOS ships (on Windows, the layouts added to the system),
  whatever layout is in use. The keys show the letters they type. A layout's Option
  (AltGr) level can fill a second layer, for languages with more letters than keys.
  Dead keys work: each accent gets a layer of accented letters that its key switches on
  for the next key, so ^ then E types ê, and with Shift Ê.
- A key can be one thing as it is and another with Shift held.
- A one-shot layer waits while a modifier is pressed, so Shift goes with the next key.
- `scripts/install-mac.sh` installs Wikkey in Applications.
- Layers are edited in their tabs: rename, duplicate, move and delete; the layer panel
  lists the keys that switch a layer on and adds one.
- The Keys view starts with a few one-click changes, and the key panel says in words
  what the chosen key does.
- Fixed: pressing Caps Lock with a Wikkey window in front closed the app on macOS.
