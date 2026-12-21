# Wikkey board files

A board is one layout of the Wikkey on-screen keyboard: its rows, its keys, and
what each key types. A board is a JSON file. The app writes one when a board is
saved as a file or shared, and reads one with "Import a board". The ten boards
in `Boards/` are written in this format and are the best examples.

A file is UTF-8 JSON, at most 512 KB, and holds one object.

## A small board

```json
{
  "wikkey_board": 1,
  "name": "Tiny",
  "language": "en",
  "rows": [
    ["a", "b", {"out": "c", "alternates": ["ç", "ć"], "swipe": "@"}],
    [
      {"role": "shift", "width": 1.5},
      {"role": "space"},
      {"role": "backspace", "width": 1.5}
    ]
  ]
}
```

## The board

| Key            | Needed | Meaning |
| -------------- | ------ | ------- |
| `wikkey_board` | yes    | The format version. This document describes version `1`. |
| `name`         | yes    | The board's name, up to 60 characters. |
| `language`     | no     | A language tag such as `en`, `tr` or `de-CH`. It decides how letters are capitalised (with `tr`, `i` becomes `İ` and `ı` becomes `I`) and which built-in board a device starts with. Without it the board is treated as `en`. |
| `description`  | no     | One line about the board, up to 200 characters. |
| `layers`       | no     | Names of layers of the board's own, beyond the four built in. Up to 8. |
| `number_row`   | no     | `false` keeps the optional number row away from this board. Boards that already have digits on their letters layer, such as a numeric pad, set it. Default `true`. |
| `rows`         | yes    | 1 to 8 rows. Each row is a list of 1 to 20 keys. |

## Layers

A board always has four layers:

| Name      | Shown |
| --------- | ----- |
| `letters` | at rest |
| `shift`   | while shift is on, or locked |
| `symbols` | after a key that switches to `symbols` (the "123" key) |
| `more`    | after the shift key on the symbols layer (the "#+=" key) |

A layer of a board's own is named in `layers` with lower-case letters, digits,
`-` and `_`, and is reached with a key whose role is `layer` and whose `to` is
that name. The same key takes the keyboard back to letters while its layer is
shown.

## A key

A key is either a piece of text or an object.

Text is the short form: `"a"` is a key that types `a` on every layer (and `A`
on the shift layer). It is 1 to 64 characters.

An object has these keys, all optional:

| Key          | Meaning |
| ------------ | ------- |
| `role`       | What the key does. Default `character`. See the list below. |
| `out`        | What the key types. Text types the same on every layer. An object gives the text per layer: `{"letters": "q", "symbols": "1", "more": "["}`. Each text is at most 64 characters, so a key can type a word. |
| `alternates` | The choices offered when the key is held. A list belongs to the letters layer; an object gives a list per layer. At most 24 per layer, each 1 to 64 characters. |
| `swipe`      | What a swipe down on the key types. Text or an object per layer, like `out`. |
| `width`      | Width in key units, from 0.25 to 12. Default 1. |
| `label`      | The legend drawn on the key when it should differ from what the key types. Up to 24 characters. |
| `to`         | For a `layer` key: the layer it switches to. |
| `text`       | For a `snippet` key: the text it types, up to 2000 characters. |

### What is filled in

The file only needs to say what differs from the usual.

- **Shift.** When `out` has no `shift` entry, the shift layer types the letters
  output in capitals, using the board's language. Only a single character is
  capitalised; `ß` and longer texts stay as they are.
- **Alternates follow their character.** The letters alternates are offered on
  every layer where the key types the same character, capitalised on shift. So
  `{"out": "e", "alternates": ["é", "è"]}` offers `É` and `È` under shift
  without saying so.
- **Swipe.** The same holds for `swipe`. And when a key has no `swipe` at all,
  a swipe down on the letters or shift layer types the key's `symbols` output.
  `"swipe": ""` turns the swipe off for that key.
- **A layer with no output.** A `character` key that types nothing on a layer
  is drawn there as an empty socket (a pulled cap: the switch and its stem)
  and does nothing.

### Roles

| Role         | The key |
| ------------ | ------- |
| `character`  | types its `out` |
| `shift`      | capitals for the next letter; tapped twice, caps lock. On the symbols and more layers it switches between those two |
| `backspace`  | deletes; repeats while held; a swipe left deletes a word |
| `return`     | Return. The key shows the word the text field asks for, such as go, search or send |
| `space`      | a space; a drag along it moves the cursor. Space keys take up whatever width a row has left |
| `layer`      | switches to the layer named in `to` (`letters`, `symbols`, `more` or one of the board's own), and back to letters when that layer is shown |
| `globe`      | the system's next-keyboard key. It is shown only when the system asks for one |
| `board`      | steps to the next board in use. It is shown only when more than one board is in use |
| `tab`        | types a tab |
| `left`, `right` | moves the cursor by a character |
| `up`, `down` | moves the cursor a line. The system does not tell a keyboard where text wraps, so these follow hard line breaks only |
| `word_left`, `word_right` | moves the cursor by a word. All six cursor keys repeat while held |
| `dismiss`    | hides the keyboard |
| `snippet`    | types its `text` |
| `none`       | disabled: the key keeps its place, is drawn as an empty socket and does nothing |

## How a board is laid out

The widest row sets the size of one key unit: a board whose widest row adds up
to 10 units draws a 1-unit key at a tenth of the keyboard's width. A narrower
row is centred, unless it has a `space` key, which then grows to fill the row.
When a `globe` or `board` key is not shown, its room goes to the space key.

The optional number row and arrow row are not part of a board; they are options
of the keyboard and are added above and below it.

## When a file is refused

The app says which rule a file breaks and where, for example
`Row 2, key 4: "width" must be a number from 0.25 to 12.` A file is refused
when:

- it is not valid JSON, is not one object, or is over 512 KB;
- `wikkey_board` is missing or is a version this copy of Wikkey does not read;
- `name` or `rows` is missing, or a limit above is passed;
- a `role` is not in the list, or `out`, `alternates` or `swipe` name a layer
  the board does not have;
- a `layer` key has no `to`, or a `snippet` key has no `text`.

Keys the format does not know are ignored when a file is read. They are not
kept when the app saves the board again.

## How the app writes a file

Saved and shared files are written the same way every time: keys in the order
of the tables above, one key of the keyboard per line, and only the values that
differ from the defaults. A board that is read and saved again without a change comes
out the same, so files compare cleanly under version control.
