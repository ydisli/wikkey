// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Everything the app lets a person switch. The app writes it; the keyboard
// only reads it.

import Foundation

struct Options: Equatable, Codable {
    enum OneHanded: String, Codable, CaseIterable {
        case off, left, right
    }

    /// The keycap set the keys are drawn in, the same five sets as the desktop app.
    /// Named for what the caps are made of; each has its own plate under the keys.
    enum Keycaps: String, Codable, CaseIterable {
        case bone, graphite, porcelain, olive, indigo

        var name: String {
            switch self {
            case .bone: return "Bone and slate"
            case .graphite: return "Graphite"
            case .porcelain: return "Porcelain and aluminium"
            case .olive: return "Olive and clay"
            case .indigo: return "Indigo and paper"
            }
        }

        /// A set by its short name or its full name; the default set if unknown.
        init(named text: String) {
            let wanted = text.trimmingCharacters(in: .whitespaces).lowercased()
            self = Keycaps.allCases.first {
                $0.rawValue == wanted || $0.name.lowercased() == wanted
                    || $0.name.lowercased().replacingOccurrences(of: " ", with: "-") == wanted
            } ?? .bone
        }

        init(from decoder: Decoder) throws {
            self.init(named: try decoder.singleValueContainer().decode(String.self))
        }
    }

    /// Hold a key to see its alternates, then slide to one.
    var holdAlternates = true
    var holdDelay = 0.35
    /// Swipe down on a key for its second symbol.
    var swipeDown = true
    var swipeHints = true
    /// Backspace and arrows repeat while held.
    var keyRepeat = true
    var repeatDelay = 0.45
    var repeatsPerSecond = 14.0
    /// Drag on the space bar to move the cursor.
    var spaceCursor = true
    /// Swipe left on backspace to delete a word.
    var backspaceWordSwipe = true
    /// Double-tap shift for caps lock.
    var capsLock = true
    var autoCapitalise = true
    /// Two spaces make a full stop and a space.
    var doubleSpaceStop = true
    /// After a symbol and a space, go back to letters.
    var lettersAfterSpace = true
    var numberRow = false
    var arrowRow = false
    /// Two halves at the edges of an iPad.
    var split = false
    /// A narrower keyboard at one edge of an iPhone.
    var oneHanded = OneHanded.off
    var height = 1.0
    var gap = 6.0
    var legend = 1.0
    /// Show the pressed character above the finger.
    var preview = true
    var click = true
    /// The same in light and dark appearance: a keyboard is an object, not a page.
    var keycaps = Keycaps.bone

    static let holdDelayRange = 0.2...0.8
    static let repeatDelayRange = 0.2...1.0
    static let repeatRateRange = 4.0...30.0
    static let heightRange = 0.8...1.3
    static let gapRange = 2.0...10.0
    static let legendRange = 0.8...1.4

    init() {}

    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        let defaults = Options()
        func flag(_ key: CodingKeys, _ fallback: Bool) -> Bool {
            (try? values.decodeIfPresent(Bool.self, forKey: key)) ?? fallback
        }
        func number(_ key: CodingKeys, _ fallback: Double, _ range: ClosedRange<Double>) -> Double {
            let value = (try? values.decodeIfPresent(Double.self, forKey: key)) ?? fallback
            return value.isFinite ? min(max(value, range.lowerBound), range.upperBound) : fallback
        }
        holdAlternates = flag(.holdAlternates, defaults.holdAlternates)
        holdDelay = number(.holdDelay, defaults.holdDelay, Options.holdDelayRange)
        swipeDown = flag(.swipeDown, defaults.swipeDown)
        swipeHints = flag(.swipeHints, defaults.swipeHints)
        keyRepeat = flag(.keyRepeat, defaults.keyRepeat)
        repeatDelay = number(.repeatDelay, defaults.repeatDelay, Options.repeatDelayRange)
        repeatsPerSecond = number(.repeatsPerSecond, defaults.repeatsPerSecond, Options.repeatRateRange)
        spaceCursor = flag(.spaceCursor, defaults.spaceCursor)
        backspaceWordSwipe = flag(.backspaceWordSwipe, defaults.backspaceWordSwipe)
        capsLock = flag(.capsLock, defaults.capsLock)
        autoCapitalise = flag(.autoCapitalise, defaults.autoCapitalise)
        doubleSpaceStop = flag(.doubleSpaceStop, defaults.doubleSpaceStop)
        lettersAfterSpace = flag(.lettersAfterSpace, defaults.lettersAfterSpace)
        numberRow = flag(.numberRow, defaults.numberRow)
        arrowRow = flag(.arrowRow, defaults.arrowRow)
        split = flag(.split, defaults.split)
        oneHanded = (try? values.decodeIfPresent(OneHanded.self, forKey: .oneHanded)) ?? defaults.oneHanded
        height = number(.height, defaults.height, Options.heightRange)
        gap = number(.gap, defaults.gap, Options.gapRange)
        legend = number(.legend, defaults.legend, Options.legendRange)
        preview = flag(.preview, defaults.preview)
        click = flag(.click, defaults.click)
        keycaps = (try? values.decodeIfPresent(Keycaps.self, forKey: .keycaps)) ?? defaults.keycaps
    }
}
