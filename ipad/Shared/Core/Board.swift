// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The board model and its JSON format. See BOARDS.md. No UIKit here: this file
// is also compiled on macOS by Tests/run.sh.

import Foundation

enum Layer {
    static let letters = "letters"
    static let shift = "shift"
    static let symbols = "symbols"
    static let more = "more"
    static let standard = [letters, shift, symbols, more]

    static func isValidCustomName(_ name: String) -> Bool {
        guard !name.isEmpty, name.count <= 24, !standard.contains(name) else { return false }
        return name.unicodeScalars.allSatisfy { scalar in
            ("a"..."z").contains(scalar) || ("0"..."9").contains(scalar) || scalar == "_" || scalar == "-"
        }
    }
}

enum KeyRole: String, CaseIterable {
    case character
    case shift
    case backspace
    case `return`
    case space
    case layer
    case globe
    case board
    case tab
    case left
    case right
    case up
    case down
    case wordLeft = "word_left"
    case wordRight = "word_right"
    case dismiss
    case snippet
    case none
}

struct BoardKey: Equatable {
    var role: KeyRole = .character
    /// Layer name to the text the key types on that layer.
    var out: [String: String] = [:]
    /// Layer name to the choices offered when the key is held.
    var alternates: [String: [String]] = [:]
    /// Layer name to the text typed by a downward swipe.
    var swipe: [String: String] = [:]
    var width: Double = 1
    var label: String?
    /// Target layer of a `layer` key.
    var to: String?
    /// Text typed by a `snippet` key.
    var text: String?

    init(role: KeyRole = .character) {
        self.role = role
    }

    /// A character key that types the same text on every layer.
    init(everywhere text: String, customLayers: [String] = []) {
        role = .character
        for layer in [Layer.letters, Layer.symbols, Layer.more] + customLayers {
            out[layer] = text
        }
    }
}

struct BoardError: Error, Equatable, CustomStringConvertible {
    let message: String
    init(_ message: String) { self.message = message }
    var description: String { message }
}

struct Board: Equatable {
    var name: String
    var language = "en"
    var detail: String?
    /// Custom layers, on top of letters, shift, symbols and more.
    var layers: [String] = []
    /// False keeps the optional number row away from this board.
    var numberRow = true
    var rows: [[BoardKey]] = []

    static let version = 1
    static let maxFileBytes = 512 * 1024
    static let widthRange = 0.25...12.0

    var locale: Locale { Locale(identifier: language) }
    var allLayers: [String] { Layer.standard + layers }
    /// Layers that carry their own outputs (shift is derived unless a key sets it).
    var outputLayers: [String] { [Layer.letters, Layer.symbols, Layer.more] + layers }
    var keyCount: Int { rows.reduce(0) { $0 + $1.count } }

    /// The capital of a single character in the board's language; anything
    /// longer, or a letter whose capital is not one character, stays as it is.
    func upper(_ text: String) -> String {
        guard text.count == 1 else { return text }
        let capital = text.uppercased(with: locale)
        return capital.count == 1 ? capital : text
    }

    func output(_ key: BoardKey, layer: String) -> String? {
        let value: String?
        if layer == Layer.shift {
            value = key.out[Layer.shift] ?? key.out[Layer.letters].map(upper)
        } else {
            value = key.out[layer]
        }
        guard let value, !value.isEmpty else { return nil }
        return value
    }

    /// The choices offered when the key is held. A list written for the letters
    /// layer follows its character: it is offered on every layer where the key
    /// types that same text, and in capitals on the shift layer.
    func alternates(_ key: BoardKey, layer: String) -> [String] {
        guard key.role == .character else { return [] }
        if let own = key.alternates[layer] { return own }
        guard let base = key.alternates[Layer.letters] else { return [] }
        if layer == Layer.shift { return base.map(upper) }
        return output(key, layer: layer) == output(key, layer: Layer.letters) ? base : []
    }

    /// The swipe-down output. A swipe written for the letters layer follows its
    /// character like alternates do. With no `swipe` at all, the letters and
    /// shift layers fall back to the key's symbols output.
    func swipe(_ key: BoardKey, layer: String) -> String? {
        guard key.role == .character else { return nil }
        var explicit = key.swipe[layer]
        if explicit == nil, let base = key.swipe[Layer.letters],
           layer == Layer.shift || output(key, layer: layer) == output(key, layer: Layer.letters) {
            explicit = base
        }
        if let explicit { return explicit.isEmpty ? nil : explicit }
        guard layer == Layer.letters || layer == Layer.shift,
              let symbol = output(key, layer: Layer.symbols),
              symbol != output(key, layer: Layer.letters),
              symbol != output(key, layer: layer) else { return nil }
        return symbol
    }

    /// True when a character key has nothing to type on the layer and so is
    /// drawn as an empty socket.
    func isEmpty(_ key: BoardKey, layer: String) -> Bool {
        switch key.role {
        case .none: return true
        case .character: return output(key, layer: layer) == nil
        default: return false
        }
    }
}

// MARK: - Reading

extension Board {
    init(data: Data) throws {
        guard data.count <= Board.maxFileBytes else {
            throw BoardError("The file is larger than 512 KB.")
        }
        guard let object = try? JSONSerialization.jsonObject(with: data) else {
            throw BoardError("The file is not valid JSON.")
        }
        try self.init(object: object)
    }

    init(object: Any) throws {
        guard let top = object as? [String: Any] else {
            throw BoardError("A board file holds one JSON object.")
        }
        guard let version = Board.number(top["wikkey_board"]) else {
            throw BoardError("The \"wikkey_board\" version key is missing, so this is not a Wikkey board.")
        }
        guard version == Double(Board.version) else {
            throw BoardError("This board uses format \(Board.trim(version)). This version of Wikkey reads format \(Board.version).")
        }
        guard let name = top["name"] as? String,
              !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw BoardError("The board has no \"name\".")
        }
        guard name.count <= 60 else { throw BoardError("The board name is longer than 60 characters.") }
        self.name = name

        if let language = top["language"] {
            guard let tag = language as? String, tag.count <= 35,
                  tag.unicodeScalars.allSatisfy({ $0.isASCII && ($0.properties.isAlphabetic || ("0"..."9").contains($0) || $0 == "-") }),
                  !tag.isEmpty else {
                throw BoardError("\"language\" must be a language tag such as \"en\" or \"tr\".")
            }
            self.language = tag
        }
        if let detail = top["description"] {
            guard let text = detail as? String, text.count <= 200 else {
                throw BoardError("\"description\" must be text of at most 200 characters.")
            }
            self.detail = text.isEmpty ? nil : text
        }
        if let custom = top["layers"] {
            guard let names = custom as? [String], names.count <= 8 else {
                throw BoardError("\"layers\" must be a list of at most 8 layer names.")
            }
            for layer in names {
                guard Layer.isValidCustomName(layer) else {
                    throw BoardError("\"\(layer)\" cannot be a layer name. Use lower-case letters, digits, \"-\" and \"_\", and none of the built-in names.")
                }
            }
            guard Set(names).count == names.count else { throw BoardError("\"layers\" names a layer twice.") }
            self.layers = names
        }
        if let allowed = top["number_row"] {
            guard let flag = Board.bool(allowed) else { throw BoardError("\"number_row\" must be true or false.") }
            self.numberRow = flag
        }
        guard let rows = top["rows"] as? [Any], !rows.isEmpty else {
            throw BoardError("The board has no \"rows\".")
        }
        guard rows.count <= 8 else { throw BoardError("A board has at most 8 rows.") }
        var parsed: [[BoardKey]] = []
        for (rowIndex, rowObject) in rows.enumerated() {
            guard let keys = rowObject as? [Any], !keys.isEmpty else {
                throw BoardError("Row \(rowIndex + 1) must be a list with at least one key.")
            }
            guard keys.count <= 20 else { throw BoardError("Row \(rowIndex + 1) has more than 20 keys.") }
            var row: [BoardKey] = []
            for (keyIndex, keyObject) in keys.enumerated() {
                row.append(try parseKey(keyObject, place: "Row \(rowIndex + 1), key \(keyIndex + 1)"))
            }
            parsed.append(row)
        }
        self.rows = parsed
    }

    private func parseKey(_ object: Any, place: String) throws -> BoardKey {
        if let text = object as? String {
            guard !text.isEmpty, text.count <= 64 else {
                throw BoardError("\(place): a key written as text needs 1 to 64 characters.")
            }
            return BoardKey(everywhere: text, customLayers: layers)
        }
        guard let fields = object as? [String: Any] else {
            throw BoardError("\(place): a key is either text or an object.")
        }
        var key = BoardKey()
        if let role = fields["role"] {
            guard let name = role as? String, let known = KeyRole(rawValue: name) else {
                throw BoardError("\(place): unknown role \"\(role)\".")
            }
            key.role = known
        }
        if let width = fields["width"] {
            guard let value = Board.number(width), Board.widthRange.contains(value) else {
                throw BoardError("\(place): \"width\" must be a number from 0.25 to 12.")
            }
            key.width = value
        }
        if let label = fields["label"] {
            guard let text = label as? String, text.count <= 24 else {
                throw BoardError("\(place): \"label\" must be text of at most 24 characters.")
            }
            key.label = text.isEmpty ? nil : text
        }
        if let out = fields["out"] {
            if let text = out as? String {
                guard text.count <= 64 else { throw BoardError("\(place): \"out\" is longer than 64 characters.") }
                key.out = BoardKey(everywhere: text, customLayers: layers).out
            } else if let perLayer = out as? [String: Any] {
                for (layer, value) in perLayer {
                    guard allLayers.contains(layer) else {
                        throw BoardError("\(place): \"out\" names the unknown layer \"\(layer)\".")
                    }
                    guard let text = value as? String, text.count <= 64 else {
                        throw BoardError("\(place): the \"\(layer)\" output must be text of at most 64 characters.")
                    }
                    if !text.isEmpty { key.out[layer] = text }
                }
            } else {
                throw BoardError("\(place): \"out\" must be text or an object of layer names.")
            }
        }
        if let alternates = fields["alternates"] {
            if let list = alternates as? [Any] {
                key.alternates[Layer.letters] = try parseAlternates(list, place: place)
            } else if let perLayer = alternates as? [String: Any] {
                for (layer, value) in perLayer {
                    guard allLayers.contains(layer) else {
                        throw BoardError("\(place): \"alternates\" names the unknown layer \"\(layer)\".")
                    }
                    guard let list = value as? [Any] else {
                        throw BoardError("\(place): the \"\(layer)\" alternates must be a list.")
                    }
                    key.alternates[layer] = try parseAlternates(list, place: place)
                }
            } else {
                throw BoardError("\(place): \"alternates\" must be a list or an object of layer names.")
            }
            key.alternates = key.alternates.filter { !$0.value.isEmpty }
        }
        if let swipe = fields["swipe"] {
            if let text = swipe as? String {
                guard text.count <= 64 else { throw BoardError("\(place): \"swipe\" is longer than 64 characters.") }
                key.swipe[Layer.letters] = text
            } else if let perLayer = swipe as? [String: Any] {
                for (layer, value) in perLayer {
                    guard allLayers.contains(layer) else {
                        throw BoardError("\(place): \"swipe\" names the unknown layer \"\(layer)\".")
                    }
                    guard let text = value as? String, text.count <= 64 else {
                        throw BoardError("\(place): the \"\(layer)\" swipe must be text of at most 64 characters.")
                    }
                    key.swipe[layer] = text
                }
            } else {
                throw BoardError("\(place): \"swipe\" must be text or an object of layer names.")
            }
        }
        if let target = fields["to"] {
            guard let layer = target as? String, layer != Layer.shift, allLayers.contains(layer) else {
                throw BoardError("\(place): \"to\" must name letters, symbols, more or one of the board's own layers.")
            }
            key.to = layer
        }
        if let text = fields["text"] {
            guard let snippet = text as? String, snippet.count <= 2000 else {
                throw BoardError("\(place): \"text\" must be text of at most 2000 characters.")
            }
            key.text = snippet
        }
        switch key.role {
        case .layer where key.to == nil:
            throw BoardError("\(place): a layer key needs \"to\".")
        case .snippet where key.text == nil:
            throw BoardError("\(place): a snippet key needs \"text\".")
        default:
            break
        }
        return key
    }

    private func parseAlternates(_ list: [Any], place: String) throws -> [String] {
        guard list.count <= 24 else { throw BoardError("\(place): a key has at most 24 alternates per layer.") }
        return try list.map { item in
            guard let text = item as? String, !text.isEmpty, text.count <= 64 else {
                throw BoardError("\(place): every alternate must be text of 1 to 64 characters.")
            }
            return text
        }
    }

    private static func isBoolean(_ value: Any) -> Bool {
        guard let number = value as? NSNumber else { return false }
        return CFGetTypeID(number) == CFBooleanGetTypeID()
    }

    private static func number(_ value: Any?) -> Double? {
        guard let value, !isBoolean(value), let number = value as? NSNumber else { return nil }
        return number.doubleValue
    }

    private static func bool(_ value: Any) -> Bool? {
        guard isBoolean(value), let number = value as? NSNumber else { return nil }
        return number.boolValue
    }

    static func trim(_ value: Double) -> String {
        value == value.rounded() && abs(value) < 1e9 ? String(Int(value)) : String(value)
    }
}

// MARK: - Writing

extension Board {
    /// The board as JSON text, one key per line, in the shortest form the
    /// format allows.
    func jsonText() -> String {
        var lines: [String] = ["{", "  \"wikkey_board\": \(Board.version),", "  \"name\": \(Board.quote(name)),"]
        lines.append("  \"language\": \(Board.quote(language)),")
        if let detail { lines.append("  \"description\": \(Board.quote(detail)),") }
        if !layers.isEmpty { lines.append("  \"layers\": [\(layers.map(Board.quote).joined(separator: ", "))],") }
        if !numberRow { lines.append("  \"number_row\": false,") }
        lines.append("  \"rows\": [")
        for (rowIndex, row) in rows.enumerated() {
            lines.append("    [")
            for (keyIndex, key) in row.enumerated() {
                lines.append("      " + keyText(key) + (keyIndex == row.count - 1 ? "" : ","))
            }
            lines.append("    ]" + (rowIndex == rows.count - 1 ? "" : ","))
        }
        lines.append("  ]")
        lines.append("}")
        return lines.joined(separator: "\n") + "\n"
    }

    func jsonData() -> Data { Data(jsonText().utf8) }

    private func keyText(_ key: BoardKey) -> String {
        var fields: [String] = []
        if key.role != .character { fields.append("\"role\": \(Board.quote(key.role.rawValue))") }

        let out = key.out.filter { !$0.value.isEmpty }
        var uniform: String?
        if !out.isEmpty, out[Layer.shift] == nil, let first = out[Layer.letters],
           outputLayers.allSatisfy({ out[$0] == first }) {
            uniform = first
        }
        if let uniform {
            fields.append("\"out\": \(Board.quote(uniform))")
        } else if !out.isEmpty {
            fields.append("\"out\": " + layerObject(out) { Board.quote($0) })
        }

        let alternates = key.alternates.filter { !$0.value.isEmpty }
        let list: ([String]) -> String = { "[" + $0.map(Board.quote).joined(separator: ", ") + "]" }
        if alternates.count == 1, let only = alternates[Layer.letters] {
            fields.append("\"alternates\": " + list(only))
        } else if !alternates.isEmpty {
            fields.append("\"alternates\": " + layerObject(alternates, value: list))
        }

        if key.swipe.count == 1, let only = key.swipe[Layer.letters] {
            fields.append("\"swipe\": \(Board.quote(only))")
        } else if !key.swipe.isEmpty {
            fields.append("\"swipe\": " + layerObject(key.swipe) { Board.quote($0) })
        }

        if key.width != 1 { fields.append("\"width\": \(Board.trim(key.width))") }
        if let label = key.label, !label.isEmpty { fields.append("\"label\": \(Board.quote(label))") }
        if key.role == .layer { fields.append("\"to\": \(Board.quote(key.to ?? Layer.symbols))") }
        if key.role == .snippet { fields.append("\"text\": \(Board.quote(key.text ?? ""))") }

        if fields.count == 1, let uniform, !uniform.isEmpty { return Board.quote(uniform) }
        return "{" + fields.joined(separator: ", ") + "}"
    }

    private func layerObject<Value>(_ values: [String: Value], value: (Value) -> String) -> String {
        let order = allLayers + values.keys.filter { !allLayers.contains($0) }.sorted()
        let parts = order.compactMap { layer in values[layer].map { "\(Board.quote(layer)): \(value($0))" } }
        return "{" + parts.joined(separator: ", ") + "}"
    }

    static func quote(_ text: String) -> String {
        var result = "\""
        for scalar in text.unicodeScalars {
            switch scalar {
            case "\"": result += "\\\""
            case "\\": result += "\\\\"
            case "\n": result += "\\n"
            case "\r": result += "\\r"
            case "\t": result += "\\t"
            default:
                if scalar.value < 0x20 || scalar.value == 0x2028 || scalar.value == 0x2029 {
                    result += String(format: "\\u%04x", scalar.value)
                } else {
                    result.unicodeScalars.append(scalar)
                }
            }
        }
        return result + "\""
    }
}

// MARK: - Editing helpers

extension Board {
    /// Adds a custom layer. Character keys start empty on it.
    mutating func addLayer(_ name: String) -> Bool {
        guard Layer.isValidCustomName(name), !layers.contains(name), layers.count < 8 else { return false }
        layers.append(name)
        return true
    }

    /// Removes a custom layer and everything keys hold for it.
    mutating func removeLayer(_ name: String) {
        guard let index = layers.firstIndex(of: name) else { return }
        layers.remove(at: index)
        for row in rows.indices {
            for column in rows[row].indices {
                rows[row][column].out[name] = nil
                rows[row][column].alternates[name] = nil
                rows[row][column].swipe[name] = nil
                if rows[row][column].role == .layer, rows[row][column].to == name {
                    rows[row][column].to = Layer.letters
                }
            }
        }
    }
}
