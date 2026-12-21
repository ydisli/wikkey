// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Decisions about text that need no screen: when to capitalise, when two
// spaces make a full stop, how much a word delete removes, how far a cursor
// key moves. Cursor distances are in UTF-16 units, which is what the text
// field counts in.

import Foundation

enum AutoCapitalise {
    case none, words, sentences, all
}

enum TextRules {
    private static let sentenceEnders: Set<Character> = [".", "!", "?", "…"]
    private static let closers: Set<Character> = ["\"", "'", "”", "’", ")", "]", "»"]
    private static let openers: Set<Character> = ["\"", "'", "“", "‘", "(", "[", "«", "¿", "¡"]
    private static let stopBlockers: Set<Character> = [".", ",", ";", ":", "!", "?", "…", "¿", "¡"]

    /// Whether the next letter should be a capital, given the text before the cursor.
    static func wantsCapital(before: String, mode: AutoCapitalise) -> Bool {
        switch mode {
        case .none:
            return false
        case .all:
            return true
        case .words:
            guard let last = before.last else { return true }
            return last.isWhitespace || openers.contains(last)
        case .sentences:
            var text = Substring(before)
            // Opening marks typed just before the cursor (¿, an opening quote) do not start the sentence.
            while let last = text.last, openers.contains(last), !last.isWhitespace {
                // A straight quote right after a word closes it rather than opens.
                if (last == "\"" || last == "'"), let previous = text.dropLast().last, !previous.isWhitespace {
                    break
                }
                text = text.dropLast()
            }
            guard let last = text.last else { return true }
            if last.isNewline { return true }
            guard last.isWhitespace else { return false }
            while let tail = text.last, tail.isWhitespace {
                if tail.isNewline { return true }
                text = text.dropLast()
            }
            while let tail = text.last, closers.contains(tail) { text = text.dropLast() }
            guard let end = text.last else { return true }
            return sentenceEnders.contains(end)
        }
    }

    /// True when the text ends in exactly one space after a word, so a second
    /// space should turn into a full stop.
    static func doubleSpaceMakesStop(before: String) -> Bool {
        guard before.last == " " else { return false }
        guard let previous = before.dropLast().last else { return false }
        return !previous.isWhitespace && !stopBlockers.contains(previous)
    }

    /// How many characters a word delete removes: the spaces before the cursor,
    /// then one word or one run of punctuation. A line break is deleted alone.
    static func wordDeleteCount(before: String) -> Int {
        guard let last = before.last else { return 1 }
        if last.isNewline { return 1 }
        var count = 0
        var text = Substring(before)
        while let tail = text.last, tail.isWhitespace, !tail.isNewline {
            count += 1
            text = text.dropLast()
        }
        guard let first = text.last, !first.isNewline else { return max(count, 1) }
        let wordly = isWordCharacter(first)
        while let tail = text.last, !tail.isWhitespace, isWordCharacter(tail) == wordly {
            count += 1
            text = text.dropLast()
        }
        return max(count, 1)
    }

    static func isWordCharacter(_ character: Character) -> Bool {
        character.isLetter || character.isNumber || character == "'" || character == "’" || character == "_"
    }

    // MARK: Cursor movement, in UTF-16 units

    static func stepLeft(before: String) -> Int {
        before.last.map { $0.utf16.count } ?? 1
    }

    static func stepRight(after: String) -> Int {
        after.first.map { $0.utf16.count } ?? 1
    }

    /// To the start of the word before the cursor.
    static func wordLeft(before: String) -> Int {
        var units = 0
        var text = Substring(before)
        while let tail = text.last, !isWordCharacter(tail) {
            units += tail.utf16.count
            text = text.dropLast()
        }
        while let tail = text.last, isWordCharacter(tail) {
            units += tail.utf16.count
            text = text.dropLast()
        }
        return max(units, 1)
    }

    /// To the end of the word after the cursor.
    static func wordRight(after: String) -> Int {
        var units = 0
        var text = Substring(after)
        while let head = text.first, !isWordCharacter(head) {
            units += head.utf16.count
            text = text.dropFirst()
        }
        while let head = text.first, isWordCharacter(head) {
            units += head.utf16.count
            text = text.dropFirst()
        }
        return max(units, 1)
    }

    /// Up one line, keeping the column where the line above is long enough.
    /// Lines are those ended by a line break; a wrapped paragraph counts as one
    /// line, because a keyboard is not told where text wraps. Returns a
    /// distance to move left.
    static func lineUp(before: String) -> Int {
        let lines = before.split(omittingEmptySubsequences: false, whereSeparator: { $0.isNewline })
        guard lines.count >= 2, let current = lines.last else { return before.utf16.count }
        let above = lines[lines.count - 2]
        let column = min(current.count, above.count)
        return current.utf16.count + 1 + above.dropFirst(column).utf16.count
    }

    /// Down one line; the counterpart of `lineUp`. Returns a distance to move right.
    static func lineDown(before: String, after: String) -> Int {
        let column = before.split(omittingEmptySubsequences: false, whereSeparator: { $0.isNewline }).last?.count ?? 0
        let lines = after.split(omittingEmptySubsequences: false, whereSeparator: { $0.isNewline })
        guard lines.count >= 2 else { return after.utf16.count }
        let below = lines[1]
        return lines[0].utf16.count + 1 + below.prefix(column).utf16.count
    }
}
