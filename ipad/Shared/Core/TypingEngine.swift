// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// What a key press does. The engine knows the current layer and shift state
// and talks to the text field through `TextTarget`, so it runs the same in
// the keyboard, in the app's previews and in the command-line tests. It keeps
// no copy of anything typed.

import Foundation

protocol TextTarget: AnyObject {
    /// Text before the cursor, as far as the field reveals it.
    var before: String { get }
    /// Text after the cursor, as far as the field reveals it.
    var after: String { get }
    var hasSelection: Bool { get }
    func insert(_ text: String)
    func deleteBackward()
    /// Moves the cursor; negative is towards the start.
    func move(byUTF16 offset: Int)
}

enum ShiftState {
    case off, once, locked
}

enum KeySymbol: Equatable {
    case shift, shiftOn, capsLock, backspace, enter, globe, board, tab
    case left, right, up, down, wordLeft, wordRight, dismiss
}

enum Legend: Equatable {
    case text(String)
    case symbol(KeySymbol)
    case blank
}

/// What the keyboard itself must do after a press, beyond editing text.
enum EngineRequest {
    case nothing, dismiss, nextBoard
}

final class TypingEngine {
    var board: Board {
        didSet { if !board.allLayers.contains(base) { base = Layer.letters } }
    }
    var options: Options
    var capitalMode = AutoCapitalise.sentences
    /// Word shown on the return key when the field asks for one ("search", "go").
    var returnLabel: String?
    /// Shown on the space bar; the keyboard sets it when several boards are in use.
    var spaceLabel: String?

    private(set) var base = Layer.letters
    private(set) var shift = ShiftState.off
    private var shiftIsAutomatic = false
    private var lastShiftTap = -Double.infinity
    private var lastSpace = -Double.infinity
    private var spaceArmed = false
    private var typedOnLayer = false

    static let doubleTapWindow = 0.35
    static let doubleSpaceWindow = 0.8

    init(board: Board, options: Options = Options()) {
        self.board = board
        self.options = options
    }

    /// The layer whose legends are on the keys right now.
    var shownLayer: String {
        guard base == Layer.letters else { return base }
        return shift == .off ? Layer.letters : Layer.shift
    }

    /// Puts a layer on the keys without a key press; the app's previews use it.
    func show(layer: String) {
        if layer == Layer.shift {
            base = Layer.letters
            shift = .once
        } else {
            base = board.allLayers.contains(layer) ? layer : Layer.letters
            shift = .off
        }
        shiftIsAutomatic = false
    }

    func resetLayer() {
        base = Layer.letters
        shift = .off
        shiftIsAutomatic = false
        spaceArmed = false
        typedOnLayer = false
    }

    // MARK: Legends

    func output(_ key: BoardKey) -> String? {
        board.output(key, layer: shownLayer)
    }

    func alternates(_ key: BoardKey) -> [String] {
        options.holdAlternates ? board.alternates(key, layer: shownLayer) : []
    }

    func swipe(_ key: BoardKey) -> String? {
        options.swipeDown ? board.swipe(key, layer: shownLayer) : nil
    }

    func legend(_ key: BoardKey) -> Legend {
        switch key.role {
        case .none:
            return .blank
        case .character:
            if let label = key.label, output(key) != nil { return .text(label) }
            return output(key).map(Legend.text) ?? .blank
        case .shift:
            if base == Layer.symbols { return .text("#+=") }
            if base == Layer.more { return .text("123") }
            switch shift {
            case .off: return .symbol(.shift)
            case .once: return .symbol(.shiftOn)
            case .locked: return .symbol(.capsLock)
            }
        case .layer:
            let target = layerTarget(key)
            if target != Layer.letters, let label = key.label { return .text(label) }
            return .text(TypingEngine.layerName(target))
        case .snippet:
            if let label = key.label { return .text(label) }
            let text = (key.text ?? "").split(whereSeparator: { $0.isNewline }).first.map(String.init) ?? ""
            return .text(text.count > 8 ? String(text.prefix(7)) + "…" : text)
        case .space:
            if let label = key.label { return .text(label) }
            return spaceLabel.map(Legend.text) ?? .blank
        case .return:
            if let label = key.label ?? returnLabel { return .text(label) }
            return .symbol(.enter)
        case .backspace: return labelOr(.backspace, key)
        case .globe: return .symbol(.globe)
        case .board: return labelOr(.board, key)
        case .tab: return labelOr(.tab, key)
        case .left: return .symbol(.left)
        case .right: return .symbol(.right)
        case .up: return .symbol(.up)
        case .down: return .symbol(.down)
        case .wordLeft: return .symbol(.wordLeft)
        case .wordRight: return .symbol(.wordRight)
        case .dismiss: return .symbol(.dismiss)
        }
    }

    private func labelOr(_ symbol: KeySymbol, _ key: BoardKey) -> Legend {
        key.label.map(Legend.text) ?? .symbol(symbol)
    }

    static func layerName(_ layer: String) -> String {
        switch layer {
        case Layer.letters, Layer.shift: return "ABC"
        case Layer.symbols: return "123"
        case Layer.more: return "#+="
        default: return layer
        }
    }

    /// Where a layer key leads from here: to its layer, or back to letters
    /// when that layer is already showing.
    func layerTarget(_ key: BoardKey) -> String {
        let target = key.to ?? Layer.symbols
        return target == base ? Layer.letters : target
    }

    /// True for keys that act the moment they are touched and repeat while held.
    static func repeats(_ role: KeyRole) -> Bool {
        switch role {
        case .backspace, .left, .right, .up, .down, .wordLeft, .wordRight: return true
        default: return false
        }
    }

    // MARK: Presses

    @discardableResult
    func press(_ key: BoardKey, target: TextTarget, now: TimeInterval) -> EngineRequest {
        switch key.role {
        case .none, .globe:
            break
        case .character:
            if let text = output(key) { type(text, target: target) }
        case .snippet:
            if let text = key.text, !text.isEmpty { type(text, target: target) }
        case .tab:
            type("\t", target: target)
        case .shift:
            shiftPressed(now: now)
        case .layer:
            base = layerTarget(key)
            typedOnLayer = false
            spaceArmed = false
        case .backspace:
            target.deleteBackward()
            spaceArmed = false
            contextChanged(target: target)
        case .return:
            target.insert("\n")
            spaceArmed = false
            leaveSymbolsIfDone()
            contextChanged(target: target)
        case .space:
            space(target: target, now: now)
        case .left:
            moveCursor(steps: -1, target: target)
        case .right:
            moveCursor(steps: 1, target: target)
        case .wordLeft:
            move(-TextRules.wordLeft(before: target.before), target: target)
        case .wordRight:
            move(TextRules.wordRight(after: target.after), target: target)
        case .up:
            move(-max(TextRules.lineUp(before: target.before), 1), target: target)
        case .down:
            move(max(TextRules.lineDown(before: target.before, after: target.after), 1), target: target)
        case .board:
            return .nextBoard
        case .dismiss:
            return .dismiss
        }
        return .nothing
    }

    /// Types text: a key's output, a held alternate or a swiped symbol.
    func type(_ text: String, target: TextTarget) {
        target.insert(text)
        spaceArmed = false
        if base != Layer.letters { typedOnLayer = true }
        if shift == .once {
            shift = .off
            shiftIsAutomatic = false
        }
        contextChanged(target: target)
    }

    /// Deletes back over one word, or the selection when there is one.
    func deleteWord(target: TextTarget) {
        let count = target.hasSelection ? 1 : TextRules.wordDeleteCount(before: target.before)
        for _ in 0..<count { target.deleteBackward() }
        spaceArmed = false
        contextChanged(target: target)
    }

    /// Moves the cursor by whole characters; the space-bar drag and the arrow keys use it.
    func moveCursor(steps: Int, target: TextTarget) {
        guard steps != 0 else { return }
        var offset = 0
        var before = Substring(target.before)
        var after = Substring(target.after)
        for _ in 0..<abs(steps) {
            if steps < 0 {
                let unit = before.last.map { $0.utf16.count } ?? 1
                offset -= unit
                if !before.isEmpty { before = before.dropLast() }
            } else {
                let unit = after.first.map { $0.utf16.count } ?? 1
                offset += unit
                if !after.isEmpty { after = after.dropFirst() }
            }
        }
        move(offset, target: target)
    }

    private func move(_ offset: Int, target: TextTarget) {
        target.move(byUTF16: offset)
        spaceArmed = false
        contextChanged(target: target)
    }

    /// Call when the text or the cursor changed, from a press or from outside.
    func contextChanged(target: TextTarget) {
        guard options.autoCapitalise, base == Layer.letters, shift != .locked else { return }
        let wanted = TextRules.wantsCapital(before: target.before, mode: capitalMode)
        if wanted, shift == .off {
            shift = .once
            shiftIsAutomatic = true
        } else if !wanted, shift == .once, shiftIsAutomatic {
            shift = .off
            shiftIsAutomatic = false
        }
    }

    private func shiftPressed(now: TimeInterval) {
        if base == Layer.symbols {
            base = Layer.more
            return
        }
        if base == Layer.more {
            base = Layer.symbols
            return
        }
        guard base == Layer.letters else { return }
        let quick = now - lastShiftTap < TypingEngine.doubleTapWindow
        lastShiftTap = now
        if options.capsLock, quick, shift != .locked {
            shift = .locked
            lastShiftTap = -Double.infinity
        } else {
            shift = shift == .off ? .once : .off
        }
        shiftIsAutomatic = false
    }

    private func space(target: TextTarget, now: TimeInterval) {
        if options.doubleSpaceStop, spaceArmed, now - lastSpace < TypingEngine.doubleSpaceWindow,
           !target.hasSelection, TextRules.doubleSpaceMakesStop(before: target.before) {
            target.deleteBackward()
            target.insert(". ")
            spaceArmed = false
        } else {
            target.insert(" ")
            spaceArmed = true
            lastSpace = now
        }
        leaveSymbolsIfDone()
        if shift == .once, !shiftIsAutomatic { shift = .off }
        contextChanged(target: target)
    }

    private func leaveSymbolsIfDone() {
        if options.lettersAfterSpace, typedOnLayer, base == Layer.symbols || base == Layer.more {
            base = Layer.letters
        }
        typedOnLayer = false
    }
}
