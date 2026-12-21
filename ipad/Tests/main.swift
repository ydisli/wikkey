// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Command-line checks for the parts with no screen: the board format, the
// text rules, the typing engine and the key geometry. Run with Tests/run.sh.

import Foundation
import CoreGraphics

var failures = 0
var checks = 0

func check(_ condition: @autoclosure () -> Bool, _ message: String, line: Int = #line) {
    checks += 1
    if !condition() {
        failures += 1
        print("FAILED line \(line): \(message)")
    }
}

func equal<T: Equatable>(_ got: T, _ want: T, _ message: String, line: Int = #line) {
    checks += 1
    if got != want {
        failures += 1
        print("FAILED line \(line): \(message)\n  got:  \(got)\n  want: \(want)")
    }
}

/// A text field in memory.
final class Field: TextTarget {
    var before = ""
    var after = ""
    var selected = false
    var hasSelection: Bool { selected }
    var text: String { before + after }

    func insert(_ text: String) {
        selected = false
        before += text
    }

    func deleteBackward() {
        if selected { selected = false; return }
        if !before.isEmpty { before.removeLast() }
    }

    func move(byUTF16 offset: Int) {
        let all = Array((before + after).utf16)
        let position = min(max(before.utf16.count + offset, 0), all.count)
        before = String(decoding: all[..<position], as: UTF16.self)
        after = String(decoding: all[position...], as: UTF16.self)
    }
}

func parse(_ json: String) throws -> Board {
    try Board(data: Data(json.utf8))
}

func errorMessage(_ json: String) -> String {
    do {
        _ = try parse(json)
        return ""
    } catch {
        return "\(error)"
    }
}

func find(_ board: Board, role: KeyRole) -> BoardKey? {
    board.rows.joined().first { $0.role == role }
}

func find(_ board: Board, letter: String) -> BoardKey {
    board.rows.joined().first { $0.role == .character && $0.out[Layer.letters] == letter }!
}

let boardsFolder = URL(fileURLWithPath: CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "Boards")

func bundled(_ id: String) -> Board {
    let data = try! Data(contentsOf: boardsFolder.appendingPathComponent(id + ".json"))
    return try! Board(data: data)
}

// MARK: Bundled boards

for id in Store.builtInIDs {
    let url = boardsFolder.appendingPathComponent(id + ".json")
    guard let data = try? Data(contentsOf: url) else {
        check(false, "\(id).json is missing")
        continue
    }
    do {
        let board = try Board(data: data)
        let again = try Board(data: board.jsonData())
        equal(again, board, "\(id) survives writing and reading")
        equal(board.jsonText(), String(decoding: data, as: UTF8.self), "\(id).json is in the form the app writes")
        check(find(board, role: .return) != nil, "\(id) has a return key")
        check(find(board, role: .backspace) != nil, "\(id) has a backspace key")
        check(find(board, role: .space) != nil, "\(id) has a space bar")
        check(find(board, role: .globe) != nil, "\(id) has a globe key")
        check(find(board, role: .board) != nil, "\(id) has a board key")
        let widest = board.rows.map { $0.reduce(0.0) { $0 + $1.width } }.max()!
        for (index, row) in board.rows.enumerated() {
            let total = row.reduce(0.0) { $0 + $1.width }
            check(total <= widest + 0.001, "\(id) row \(index + 1) fits")
            if index == board.rows.count - 1 { equal(total, widest, "\(id) bottom row fills the width with every key shown") }
        }
        var seen: [String: Set<String>] = [:]
        for key in board.rows.joined() where key.role == .character {
            for layer in [Layer.letters, Layer.symbols, Layer.more] {
                guard let text = board.output(key, layer: layer) else { continue }
                if text == "," || text == "." { continue }
                check(!(seen[layer]?.contains(text) ?? false), "\(id) has \(text) once on \(layer)")
                seen[layer, default: []].insert(text)
            }
            for layer in board.allLayers {
                let alternates = board.alternates(key, layer: layer)
                equal(Set(alternates).count, alternates.count, "\(id) repeats no alternate")
            }
        }
    } catch {
        check(false, "\(id): \(error)")
    }
}

let turkish = bundled("turkish-q")
equal(turkish.output(find(turkish, letter: "i"), layer: Layer.shift), "İ", "Turkish i capitalises to İ")
equal(turkish.output(find(turkish, letter: "ı"), layer: Layer.shift), "I", "Turkish ı capitalises to I")
equal(turkish.alternates(find(turkish, letter: "a"), layer: Layer.shift).first, "Â", "alternates capitalise with shift")
for letter in ["ğ", "ü", "ş", "ı", "ö", "ç"] {
    check(turkish.rows.joined().contains { $0.out[Layer.letters] == letter }, "Turkish Q has \(letter)")
}
let turkishF = bundled("turkish-f")
equal(Set(turkishF.rows.joined().compactMap { $0.role == .character ? $0.out[Layer.letters] : nil }).subtracting([",", "."]).count, 32, "Turkish F has 32 letters")
let german = bundled("german-qwertz")
check(german.alternates(find(german, letter: "s"), layer: Layer.letters).contains("ß"), "German s offers ß")
equal(german.swipe(find(german, letter: "q"), layer: Layer.letters), "1", "swipe falls back to the symbols output")
let english = bundled("english-qwerty")
equal(english.swipe(find(english, letter: "."), layer: Layer.letters), "?", "explicit swipe")
equal(english.swipe(find(english, letter: "."), layer: Layer.symbols), "?", "a swipe follows its character to other layers")
equal(english.alternates(find(english, letter: "."), layer: Layer.more).first, "…", "alternates follow their character to other layers")
equal(english.alternates(find(english, letter: "e"), layer: Layer.symbols), ["³", "¾"], "per-layer alternates")

// MARK: Format

let small = """
{"wikkey_board": 1, "name": "Small", "language": "de", "layers": ["greek"], "rows": [
  ["a", {"out": {"letters": "ß", "greek": "σ"}}, {"out": "->", "width": 2},
   {"role": "layer", "to": "greek"}, {"role": "snippet", "text": "Kind regards", "label": "KR"},
   {"role": "none"}, {"out": {"letters": "x", "shift": "!"}, "swipe": ""}]
]}
"""
do {
    let board = try parse(small)
    let keys = board.rows[0]
    equal(board.language, "de", "language")
    equal(board.output(keys[0], layer: Layer.shift), "A", "shift is derived")
    equal(board.output(keys[0], layer: Layer.symbols), "a", "a key written as text types on every layer")
    equal(board.output(keys[0], layer: "greek"), "a", "and on custom layers")
    equal(board.output(keys[1], layer: Layer.shift), "ß", "a letter with no single capital stays")
    equal(board.output(keys[1], layer: "greek"), "σ", "custom layer output")
    check(board.isEmpty(keys[1], layer: Layer.symbols), "no output on a layer is an empty socket")
    equal(board.output(keys[2], layer: Layer.shift), "->", "longer outputs are not capitalised")
    equal(keys[2].width, 2, "width")
    equal(keys[3].to, "greek", "layer target")
    equal(keys[4].text, "Kind regards", "snippet text")
    check(board.isEmpty(keys[5], layer: Layer.letters), "role none is empty")
    equal(board.output(keys[6], layer: Layer.shift), "!", "explicit shift output")
    equal(board.swipe(keys[6], layer: Layer.letters), nil, "an empty swipe switches the fallback off")
    equal(try parse(board.jsonText()), board, "round trip")
    var edited = board
    edited.removeLayer("greek")
    equal(edited.rows[0][3].to, Layer.letters, "removing a layer repoints its keys")
    equal(edited.rows[0][1].out["greek"], nil, "and drops its outputs")
    check(edited.addLayer("math") && !edited.addLayer("shift") && !edited.addLayer("Math"), "layer names")
} catch {
    check(false, "small board: \(error)")
}

check(errorMessage("[]").contains("one JSON object"), "top level must be an object")
check(errorMessage("{\"name\": \"x\", \"rows\": [[\"a\"]]}").contains("wikkey_board"), "version key is required")
check(errorMessage("{\"wikkey_board\": 2, \"name\": \"x\", \"rows\": [[\"a\"]]}").contains("format 2"), "newer format is refused")
check(errorMessage("{\"wikkey_board\": true, \"name\": \"x\", \"rows\": [[\"a\"]]}").contains("wikkey_board"), "true is not a version")
check(errorMessage("{\"wikkey_board\": 1, \"rows\": [[\"a\"]]}").contains("name"), "name is required")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\"}").contains("rows"), "rows are required")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[]]}").contains("Row 1"), "empty row")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[{\"role\": \"escape\"}]]}").contains("unknown role"), "unknown role")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[{\"out\": \"a\", \"width\": 40}]]}").contains("width"), "width range")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[{\"role\": \"layer\"}]]}").contains("needs \"to\""), "layer needs a target")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[{\"role\": \"layer\", \"to\": \"shift\"}]]}").contains("\"to\""), "shift is not a target")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[{\"role\": \"snippet\"}]]}").contains("needs \"text\""), "snippet needs text")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[{\"out\": {\"greek\": \"a\"}}]]}").contains("unknown layer"), "unknown layer")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"layers\": [\"Shift Lock\"], \"rows\": [[\"a\"]]}").contains("layer name"), "bad layer name")
check(errorMessage("{\"wikkey_board\": 1, \"name\": \"x\", \"rows\": [[7]]}").contains("Row 1, key 1"), "errors name the key")
check(errorMessage("not json").contains("not valid JSON"), "not JSON")
equal(Board.quote("a\"b\\c\n\u{1}"), "\"a\\\"b\\\\c\\n\\u0001\"", "JSON escaping")

// MARK: Text rules

check(TextRules.wantsCapital(before: "", mode: .sentences), "capital at the start")
check(TextRules.wantsCapital(before: "Hello. ", mode: .sentences), "capital after a full stop and a space")
check(TextRules.wantsCapital(before: "Really?  ", mode: .sentences), "capital after a question mark")
check(TextRules.wantsCapital(before: "He said \"no.\" ", mode: .sentences), "capital after a closing quote")
check(TextRules.wantsCapital(before: "Line\n", mode: .sentences), "capital after a line break")
check(TextRules.wantsCapital(before: "Hola. ¿", mode: .sentences), "capital after an opening question mark")
check(TextRules.wantsCapital(before: "   ", mode: .sentences), "capital after only spaces")
check(!TextRules.wantsCapital(before: "Hello.", mode: .sentences), "no capital straight after a full stop")
check(!TextRules.wantsCapital(before: "Hello ", mode: .sentences), "no capital mid sentence")
check(!TextRules.wantsCapital(before: "Hello, ", mode: .sentences), "no capital after a comma")
check(!TextRules.wantsCapital(before: "don'", mode: .sentences), "no capital after an apostrophe")
check(!TextRules.wantsCapital(before: "dijo ¿", mode: .sentences), "no capital mid sentence after ¿")
check(TextRules.wantsCapital(before: "two ", mode: .words) && !TextRules.wantsCapital(before: "tw", mode: .words), "words mode")
check(TextRules.wantsCapital(before: "x", mode: .all) && !TextRules.wantsCapital(before: "", mode: .none), "all and none modes")

check(TextRules.doubleSpaceMakesStop(before: "word "), "two spaces after a word")
check(!TextRules.doubleSpaceMakesStop(before: "word. "), "not after a full stop")
check(!TextRules.doubleSpaceMakesStop(before: "word  "), "not after two spaces")
check(!TextRules.doubleSpaceMakesStop(before: " "), "not at the start")
check(!TextRules.doubleSpaceMakesStop(before: "word"), "not without a space")

equal(TextRules.wordDeleteCount(before: "hello world"), 5, "delete a word")
equal(TextRules.wordDeleteCount(before: "hello world  "), 7, "delete a word and the spaces after it")
equal(TextRules.wordDeleteCount(before: "wait..."), 3, "delete a run of punctuation")
equal(TextRules.wordDeleteCount(before: "don't"), 5, "an apostrophe is part of a word")
equal(TextRules.wordDeleteCount(before: "line\n"), 1, "a line break is deleted alone")
equal(TextRules.wordDeleteCount(before: ""), 1, "an empty context still deletes once")
equal(TextRules.wordDeleteCount(before: "çığ gözlüğü"), 7, "letters outside ASCII are word characters")
equal(TextRules.wordDeleteCount(before: "one\n  "), 2, "spaces stop at a line break")

equal(TextRules.stepLeft(before: "a😀"), 2, "an emoji is two UTF-16 units")
equal(TextRules.stepRight(after: "é"), 1, "a precomposed letter is one unit")
equal(TextRules.wordLeft(before: "one two  "), 5, "word left skips spaces")
equal(TextRules.wordRight(after: ", three four"), 7, "word right skips punctuation")
equal(TextRules.lineUp(before: "abcdef\nxyz"), 7, "line up keeps the column")
equal(TextRules.lineUp(before: "ab\nwxyz"), 5, "line up stops at a shorter line's end")
equal(TextRules.lineUp(before: "only"), 4, "line up on the first line goes to the start")
equal(TextRules.lineDown(before: "ab", after: "cd\nwxyz\nq"), 5, "line down keeps the column")
equal(TextRules.lineDown(before: "abcd", after: "\nx"), 2, "line down stops at a shorter line's end")
equal(TextRules.lineDown(before: "ab", after: "cd"), 2, "line down on the last line goes to the end")

// MARK: Typing engine

func typing(_ board: Board, options: Options = Options()) -> (TypingEngine, Field) {
    let engine = TypingEngine(board: board, options: options)
    let field = Field()
    engine.contextChanged(target: field)
    return (engine, field)
}

func tap(_ engine: TypingEngine, _ field: Field, _ letters: String, at time: inout Double) {
    for letter in letters {
        time += 1
        if letter == " " {
            engine.press(find(engine.board, role: .space)!, target: field, now: time)
        } else {
            engine.press(find(engine.board, letter: String(letter)), target: field, now: time)
        }
    }
}

do {
    let (engine, field) = typing(english)
    var time = 0.0
    equal(engine.shownLayer, Layer.shift, "an empty field starts with a capital")
    engine.press(find(english, letter: "h"), target: field, now: 1)
    equal(field.text, "H", "the first letter is a capital")
    equal(engine.shownLayer, Layer.letters, "shift drops after one letter")
    time = 10
    engine.press(find(english, letter: "i"), target: field, now: time)
    let space = find(english, role: .space)!
    engine.press(space, target: field, now: 20)
    engine.press(space, target: field, now: 20.3)
    equal(field.text, "Hi. ", "two quick spaces make a full stop")
    equal(engine.shownLayer, Layer.shift, "and the next letter is a capital")
    engine.press(space, target: field, now: 20.5)
    equal(field.text, "Hi.  ", "a third space is just a space")
    engine.press(find(english, role: .backspace)!, target: field, now: 21)
    engine.press(find(english, role: .backspace)!, target: field, now: 22)
    equal(field.text, "Hi.", "backspace")
    equal(engine.shownLayer, Layer.letters, "no capital straight after the full stop")
    engine.press(space, target: field, now: 30)
    engine.press(space, target: field, now: 32)
    equal(field.text, "Hi.  ", "slow spaces stay spaces")
}

do {
    var options = Options()
    options.doubleSpaceStop = false
    options.autoCapitalise = false
    let (engine, field) = typing(english, options: options)
    var time = 0.0
    equal(engine.shownLayer, Layer.letters, "no capital when the option is off")
    tap(engine, field, "ok", at: &time)
    engine.press(find(english, role: .space)!, target: field, now: 100)
    engine.press(find(english, role: .space)!, target: field, now: 100.2)
    equal(field.text, "ok  ", "two spaces stay when the option is off")
}

do {
    let (engine, field) = typing(english)
    let shift = find(english, role: .shift)!
    var time = 0.0
    tap(engine, field, "a", at: &time)
    equal(field.text, "A", "automatic capital")
    engine.press(shift, target: field, now: 50)
    engine.press(shift, target: field, now: 50.2)
    equal(engine.shift, .locked, "double tap locks")
    equal(engine.legend(shift), .symbol(.capsLock), "caps lock legend")
    time = 60
    tap(engine, field, "bc", at: &time)
    equal(field.text, "ABC", "caps lock holds")
    engine.press(shift, target: field, now: 70)
    equal(engine.shift, .off, "one tap unlocks")
    engine.press(shift, target: field, now: 80)
    equal(engine.shift, .once, "one tap shifts once")
    engine.press(shift, target: field, now: 90)
    equal(engine.shift, .off, "a slow second tap turns shift off")
    engine.options.capsLock = false
    engine.press(shift, target: field, now: 100)
    engine.press(shift, target: field, now: 100.1)
    equal(engine.shift, .off, "no caps lock when the option is off")
}

do {
    let (engine, field) = typing(english)
    let layer = find(english, role: .layer)!
    let shift = find(english, role: .shift)!
    var time = 0.0
    tap(engine, field, "a", at: &time)
    equal(engine.legend(layer), .text("123"), "layer key legend")
    engine.press(layer, target: field, now: 5)
    equal(engine.shownLayer, Layer.symbols, "to symbols")
    equal(engine.legend(layer), .text("ABC"), "the layer key leads back")
    equal(engine.legend(shift), .text("#+="), "shift leads to more symbols")
    engine.press(shift, target: field, now: 6)
    equal(engine.shownLayer, Layer.more, "to more symbols")
    equal(engine.legend(shift), .text("123"), "and back")
    engine.press(shift, target: field, now: 7)
    engine.press(find(english, letter: "q"), target: field, now: 8)
    equal(field.text, "A1", "symbols type")
    engine.press(find(english, role: .space)!, target: field, now: 9)
    equal(engine.shownLayer, Layer.letters, "letters come back after a symbol and a space")
    engine.press(layer, target: field, now: 10)
    engine.press(find(english, role: .space)!, target: field, now: 11)
    equal(engine.shownLayer, Layer.symbols, "a space alone does not leave symbols")
    engine.press(layer, target: field, now: 12)
    equal(engine.shownLayer, Layer.letters, "the layer key toggles")
}

do {
    let (engine, field) = typing(english)
    field.before = "one two three"
    engine.deleteWord(target: field)
    equal(field.text, "one two ", "delete a word")
    engine.deleteWord(target: field)
    equal(field.text, "one ", "delete a word and the space before the cursor")
    field.selected = true
    engine.deleteWord(target: field)
    equal(field.text, "one ", "a selection is deleted in one step")
    field.before = "a😀b"
    field.after = ""
    engine.moveCursor(steps: -2, target: field)
    equal(field.before, "a", "the cursor crosses an emoji whole")
    engine.moveCursor(steps: 1, target: field)
    equal(field.before, "a😀", "and back")
    field.before = "first line\nsecond"
    field.after = " line"
    engine.press(BoardKey(role: .up), target: field, now: 1)
    equal(field.before, "first ", "up one line")
    engine.press(BoardKey(role: .down), target: field, now: 2)
    equal(field.before, "first line\nsecond", "down one line")
    engine.press(BoardKey(role: .wordLeft), target: field, now: 3)
    equal(field.before, "first line\n", "word left")
    engine.press(BoardKey(role: .wordRight), target: field, now: 4)
    equal(field.before, "first line\nsecond", "word right")
    equal(engine.press(BoardKey(role: .dismiss), target: field, now: 5), .dismiss, "dismiss is passed on")
    equal(engine.press(BoardKey(role: .board), target: field, now: 6), .nextBoard, "the board key is passed on")
    let text = field.text
    engine.press(BoardKey(role: .none), target: field, now: 7)
    equal(field.text, text, "a disabled key does nothing")
}

do {
    let custom = try! parse(small)
    let (engine, field) = typing(custom)
    engine.options.autoCapitalise = false
    engine.resetLayer()
    let layer = custom.rows[0][3]
    equal(engine.legend(layer), .text("greek"), "a custom layer key is named after its layer")
    engine.press(layer, target: field, now: 1)
    equal(engine.shownLayer, "greek", "custom layer shows")
    equal(engine.legend(custom.rows[0][1]), .text("σ"), "custom layer legend")
    engine.press(custom.rows[0][1], target: field, now: 2)
    engine.press(custom.rows[0][4], target: field, now: 3)
    equal(field.text, "σKind regards", "custom layer output and a snippet")
    equal(engine.legend(custom.rows[0][4]), .text("KR"), "snippet label")
    equal(engine.legend(custom.rows[0][5]), .blank, "a disabled key has no legend")
    equal(engine.legend(layer), .text("ABC"), "the layer key leads back to letters")
}

do {
    let (engine, _) = typing(english)
    engine.options.holdAlternates = false
    equal(engine.alternates(find(english, letter: "e")), [], "no alternates when the option is off")
    engine.options.swipeDown = false
    equal(engine.swipe(find(english, letter: "e")), nil, "no swipe when the option is off")
    engine.returnLabel = "search"
    equal(engine.legend(find(english, role: .return)!), .text("search"), "return key word")
}

// MARK: Geometry

func placed(_ layout: BoardLayout, _ role: KeyRole) -> [PlacedKey] {
    layout.keys.filter { $0.key.role == role }
}

do {
    let size = CGSize(width: 390, height: BoardLayout.height(board: english, width: 390, options: Options(), env: KeyboardEnvironment()))
    equal(size.height, 4 * 54 + 6, "four rows on a phone")
    let all = BoardLayout.make(board: english, size: size, options: Options(), env: KeyboardEnvironment(needsGlobe: true, multipleBoards: true))
    equal(all.keys.count, english.keyCount, "every key is placed")
    for key in all.keys {
        check(key.slot.minX >= -0.01 && key.slot.maxX <= size.width + 0.01 && key.slot.minY >= 0 && key.slot.maxY <= size.height + 0.01, "keys stay inside")
        check(key.cap.width > 0 && key.cap.height > 0 && key.slot.contains(key.cap), "caps sit inside their slots")
    }
    for row in 0..<all.rowCount {
        let keys = all.keys.filter { $0.row == row }.sorted { $0.slot.minX < $1.slot.minX }
        for (a, b) in zip(keys, keys.dropFirst()) {
            check(abs(a.slot.maxX - b.slot.minX) < 0.01, "keys in a row touch and do not overlap")
        }
    }
    let q = all.keys.first { $0.key.out[Layer.letters] == "q" }!
    let a = all.keys.first { $0.key.out[Layer.letters] == "a" }!
    check(abs(a.slot.minX - q.slot.minX - q.slot.width / 2) < 0.01, "the shorter row is centred")
    let bare = BoardLayout.make(board: english, size: size, options: Options(), env: KeyboardEnvironment(needsGlobe: false, multipleBoards: false))
    equal(bare.keys.count, english.keyCount - 2, "globe and board keys hide")
    check(placed(bare, .space)[0].slot.width > placed(all, .space)[0].slot.width + q.slot.width * 1.9, "the space bar takes their room")
    equal(all.index(at: CGPoint(x: 1, y: a.slot.midY)).map { all.keys[$0].key.out[Layer.letters] }, "a", "a touch beside a row reaches its first key")
    equal(all.index(at: CGPoint(x: q.slot.midX, y: -5)).map { all.keys[$0].key.out[Layer.letters] }, "q", "a touch above reaches the top row")

    var options = Options()
    options.numberRow = true
    options.arrowRow = true
    let tall = BoardLayout.make(board: english, size: CGSize(width: 390, height: 330), options: options, env: KeyboardEnvironment())
    equal(tall.rowCount, 6, "number and arrow rows add two rows")
    equal(tall.keys.first?.source, .numberRow(0), "the number row is on top")
    equal(tall.keys.last?.source, .arrowRow(5), "the arrow row is at the bottom")
    let pad = bundled("numeric-pad")
    equal(BoardLayout.make(board: pad, size: CGSize(width: 390, height: 330), options: options, env: KeyboardEnvironment()).rowCount, 5, "a board can refuse the number row")
    let editing = BoardLayout.make(board: english, size: size, options: options, env: KeyboardEnvironment(needsGlobe: false, editing: true))
    equal(editing.keys.count, english.keyCount, "the editor shows every key and no extra rows")

    options = Options()
    options.oneHanded = .right
    let narrow = BoardLayout.make(board: english, size: size, options: options, env: KeyboardEnvironment())
    check(narrow.handle != nil && narrow.handleOnLeft, "one-handed right leaves a strip on the left")
    check(narrow.keys.allSatisfy { $0.slot.minX >= narrow.handle!.maxX - 0.01 }, "keys keep out of the strip")
    equal(narrow.index(at: CGPoint(x: 5, y: 100)), nil, "the strip is not a key")
    check(BoardLayout.make(board: english, size: size, options: options, env: KeyboardEnvironment(isPad: true)).handle == nil, "one-handed is for phones")

    options = Options()
    options.split = true
    let padSize = CGSize(width: 1024, height: 320)
    let split = BoardLayout.make(board: english, size: padSize, options: options, env: KeyboardEnvironment(isPad: true, multipleBoards: true))
    equal(placed(split, .space).count, 2, "a split keyboard has two space bars")
    let leftMax = split.keys.filter { $0.slot.midX < 512 }.map { $0.slot.maxX }.max()!
    let rightMin = split.keys.filter { $0.slot.midX > 512 }.map { $0.slot.minX }.min()!
    check(rightMin - leftMax > 200, "a split keyboard has a wide gap in the middle")
    check(split.keys.allSatisfy { $0.slot.minX >= 0 && $0.slot.maxX <= 1024.01 }, "split keys stay inside")
    equal(split.keys.count, english.keyCount + 1, "every key is still there")
    check(BoardLayout.make(board: english, size: size, options: options, env: KeyboardEnvironment(multipleBoards: true)).keys.count == english.keyCount, "no split on a phone")
}

// MARK: Options and snapshot

do {
    let decoded = try! JSONDecoder().decode(Options.self, from: Data("{\"gap\": 99, \"numberRow\": true, \"oneHanded\": \"left\", \"holdDelay\": \"soon\"}".utf8))
    equal(decoded.gap, 10, "out-of-range numbers are clamped")
    check(decoded.numberRow && decoded.oneHanded == .left, "known keys are read")
    equal(decoded.holdDelay, Options().holdDelay, "a wrong type falls back to the default")
    equal(decoded.autoCapitalise, true, "missing keys take their defaults")
    equal(decoded.keycaps, .bone, "a missing keycap set is Bone and slate")
    equal(Options().keycaps, .bone, "the default keycap set is Bone and slate")
    let odd = try! JSONDecoder().decode(Options.self, from: Data("{\"keycaps\": \"marble\", \"click\": false}".utf8))
    equal(odd.keycaps, .bone, "an unknown keycap set falls back to the default")
    check(!odd.click, "an unknown keycap set does not spoil the other options")
    let wrongType = try! JSONDecoder().decode(Options.self, from: Data("{\"keycaps\": 3}".utf8))
    equal(wrongType.keycaps, .bone, "a keycap set of the wrong type falls back to the default")
    let byName = try! JSONDecoder().decode(Options.self, from: Data("{\"keycaps\": \"Olive and clay\"}".utf8))
    equal(byName.keycaps, .olive, "a keycap set can be named in full")
    for set in Options.Keycaps.allCases {
        var chosen = Options()
        chosen.keycaps = set
        let again = try! JSONDecoder().decode(Options.self, from: JSONEncoder().encode(chosen))
        equal(again.keycaps, set, "the keycap set \(set.name) survives writing and reading")
    }
    var options = Options()
    options.split = true
    options.legend = 1.2
    options.keycaps = .indigo
    let snapshot = KeyboardSnapshot(options: options, boards: [.init(id: "turkish-q", board: turkish), .init(id: "own-1", board: english)])
    let read = KeyboardSnapshot(data: snapshot.data())
    equal(read, snapshot, "the snapshot survives writing and reading")
    check(KeyboardSnapshot(data: Data("{}".utf8)) == nil, "a file without the version key is not a snapshot")
    equal(Store.defaultBoardID(languages: ["tr-TR", "en-US"]), "turkish-q", "default board follows the first language")
    equal(Store.defaultBoardID(languages: ["ja-JP"]), "english-qwerty", "unknown languages get English")
}

print(failures == 0 ? "All \(checks) checks passed." : "\(failures) of \(checks) checks failed.")
exit(failures == 0 ? 0 : 1)
