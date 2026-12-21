// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Where boards and options live. The app writes one file, keyboard.json, into
// the shared App Group folder; the keyboard reads it and never writes there
// (without Full Access it cannot, and Wikkey does not ask for Full Access).
// Nothing typed is ever part of these files.

import Foundation

/// What the keyboard needs: the options and the boards in use, in order.
struct KeyboardSnapshot: Equatable {
    struct Entry: Equatable {
        var id: String
        var board: Board
    }

    var options = Options()
    var boards: [Entry] = []

    static let version = 1

    func data() -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let optionsText = (try? encoder.encode(options)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
        let entries = boards.map { entry in
            "{\"id\": \(Board.quote(entry.id)), \"board\": \(entry.board.jsonText())}"
        }
        let text = "{\"wikkey_keyboard\": \(KeyboardSnapshot.version), \"options\": \(optionsText), \"boards\": [\(entries.joined(separator: ", "))]}\n"
        return Data(text.utf8)
    }

    init(options: Options = Options(), boards: [Entry] = []) {
        self.options = options
        self.boards = boards
    }

    init?(data: Data) {
        guard let top = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              (top["wikkey_keyboard"] as? NSNumber)?.intValue == KeyboardSnapshot.version else { return nil }
        if let optionsObject = top["options"],
           let optionsData = try? JSONSerialization.data(withJSONObject: optionsObject),
           let decoded = try? JSONDecoder().decode(Options.self, from: optionsData) {
            options = decoded
        }
        for item in (top["boards"] as? [[String: Any]]) ?? [] {
            guard let id = item["id"] as? String, let object = item["board"],
                  let board = try? Board(object: object) else { continue }
            boards.append(Entry(id: id, board: board))
        }
    }
}

enum Store {
    /// The bundled boards, in the order the app lists them.
    static let builtInIDs = [
        "english-qwerty", "turkish-q", "turkish-f", "german-qwertz", "french-azerty",
        "spanish", "dvorak", "colemak", "numeric-pad", "code-symbols"
    ]

    static let folderName = "Wikkey"
    static let snapshotName = "keyboard.json"
    /// Posted by the app after it writes the snapshot. It carries no data.
    static let changedNotification = "com.slipperysign.wikkey.keyboard-changed"

    /// The App Group named in the bundle's Info.plist (set by the WIKKEY_APP_GROUP build setting).
    static func groupIdentifier(bundle: Bundle = .main) -> String? {
        guard let name = bundle.object(forInfoDictionaryKey: "WikkeyAppGroup") as? String,
              name.hasPrefix("group.") else { return nil }
        return name
    }

    /// The shared folder, or nil when the App Group is not available to this build.
    static func sharedFolder(bundle: Bundle = .main) -> URL? {
        guard let group = groupIdentifier(bundle: bundle),
              let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group) else {
            return nil
        }
        return container.appendingPathComponent(folderName, isDirectory: true)
    }

    static func builtIn(_ id: String, bundle: Bundle = .main) -> Board? {
        guard builtInIDs.contains(id),
              let url = bundle.url(forResource: id, withExtension: "json"),
              let data = try? Data(contentsOf: url) else { return nil }
        return try? Board(data: data)
    }

    /// The built-in board that suits the device's first language.
    static func defaultBoardID(languages: [String] = Locale.preferredLanguages) -> String {
        for language in languages {
            let code = language.lowercased().split(separator: "-").first.map(String.init) ?? ""
            switch code {
            case "en": return "english-qwerty"
            case "tr": return "turkish-q"
            case "de": return "german-qwertz"
            case "fr": return "french-azerty"
            case "es": return "spanish"
            default: continue
            }
        }
        return "english-qwerty"
    }

    /// What the keyboard uses when the app has not written anything it can read.
    static func fallbackSnapshot(bundle: Bundle = .main) -> KeyboardSnapshot {
        let id = defaultBoardID()
        let board = builtIn(id, bundle: bundle) ?? builtIn("english-qwerty", bundle: bundle) ?? Board.lastResort
        return KeyboardSnapshot(options: Options(), boards: [.init(id: id, board: board)])
    }

    /// The snapshot written by the app, or the bundled defaults.
    static func loadSnapshot(bundle: Bundle = .main) -> KeyboardSnapshot {
        if let folder = sharedFolder(bundle: bundle),
           let data = try? Data(contentsOf: folder.appendingPathComponent(snapshotName)),
           let snapshot = KeyboardSnapshot(data: data), !snapshot.boards.isEmpty {
            return snapshot
        }
        return fallbackSnapshot(bundle: bundle)
    }
}

extension Board {
    /// A plain QWERTY, used only if the bundled files cannot be read at all.
    static var lastResort: Board {
        func letters(_ text: String) -> [BoardKey] { text.map { BoardKey(everywhere: String($0)) } }
        var shift = BoardKey(role: .shift)
        shift.width = 1.5
        var backspace = BoardKey(role: .backspace)
        backspace.width = 1.5
        var space = BoardKey(role: .space)
        space.width = 5
        var enter = BoardKey(role: .return)
        enter.width = 2
        var globe = BoardKey(role: .globe)
        globe.width = 1.5
        return Board(name: "QWERTY", rows: [
            letters("qwertyuiop"),
            letters("asdfghjkl"),
            [shift] + letters("zxcvbnm") + [backspace],
            [globe, BoardKey(everywhere: ","), space, BoardKey(everywhere: "."), enter]
        ])
    }
}
