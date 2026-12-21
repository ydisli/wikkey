// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The app's boards and options, and their files. Everything is saved in the
// shared App Group folder so the keyboard can read it; the keyboard gets one
// file, keyboard.json, with the options and the boards in use.

import Foundation
import SwiftUI
import UIKit
import UniformTypeIdentifiers

struct BoardEntry: Identifiable, Equatable {
    let id: String
    var board: Board
    var builtIn: Bool
}

@MainActor
final class Library: ObservableObject {
    @Published private(set) var entries: [BoardEntry] = []
    @Published private(set) var active: [String] = []
    @Published var options = Options() {
        didSet { if options != oldValue { scheduleSave() } }
    }

    /// False when the App Group is missing from this build; the keyboard then
    /// cannot see the app's files and uses its built-in defaults.
    let shared: Bool
    private let folder: URL
    private var dirty: Set<String> = []
    private var pending: DispatchWorkItem?

    private struct State: Codable {
        var options: Options
        var active: [String]
        var own: [String]
    }

    init() {
        if let sharedFolder = Store.sharedFolder() {
            folder = sharedFolder
            shared = true
        } else {
            let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            folder = support.appendingPathComponent(Store.folderName, isDirectory: true)
            shared = false
        }
        load()
    }

    private var boardsFolder: URL { folder.appendingPathComponent("boards", isDirectory: true) }
    private var stateURL: URL { folder.appendingPathComponent("state.json") }

    private func fileURL(_ id: String) -> URL {
        boardsFolder.appendingPathComponent(id + ".json")
    }

    private func load() {
        var loaded: [BoardEntry] = Store.builtInIDs.compactMap { id in
            Store.builtIn(id).map { BoardEntry(id: id, board: $0, builtIn: true) }
        }
        var state: State?
        if let data = try? Data(contentsOf: stateURL) {
            state = try? JSONDecoder().decode(State.self, from: data)
        }
        for id in state?.own ?? [] {
            guard let data = try? Data(contentsOf: fileURL(id)), let board = try? Board(data: data) else { continue }
            loaded.append(BoardEntry(id: id, board: board, builtIn: false))
        }
        entries = loaded
        options = state?.options ?? Options()
        let known = Set(loaded.map(\.id))
        active = (state?.active ?? []).filter { known.contains($0) }
        if active.isEmpty {
            let fallback = Store.defaultBoardID()
            active = [known.contains(fallback) ? fallback : (loaded.first?.id ?? fallback)]
        }
        pending?.cancel()
        // The keyboard needs a snapshot even if nothing is ever changed in the app.
        saveNow()
    }

    // MARK: Reading

    func entry(_ id: String) -> BoardEntry? {
        entries.first { $0.id == id }
    }

    func isActive(_ id: String) -> Bool {
        active.contains(id)
    }

    /// The boards in use, in the order the keyboard steps through them.
    var activeEntries: [BoardEntry] {
        entries.filter { active.contains($0.id) }
    }

    /// Whether the keyboard is switched on in Settings, when the system tells.
    var keyboardIsOn: Bool? {
        guard let keyboards = UserDefaults.standard.object(forKey: "AppleKeyboards") as? [String],
              let app = Bundle.main.bundleIdentifier else { return nil }
        return keyboards.contains { $0.hasPrefix(app + ".") }
    }

    // MARK: Changing

    /// Turns a board on or off for the keyboard. One board always stays on.
    func setActive(_ id: String, _ on: Bool) {
        if on {
            guard !active.contains(id), entry(id) != nil else { return }
            active.append(id)
        } else {
            guard active.count > 1 else { return }
            active.removeAll { $0 == id }
        }
        scheduleSave()
    }

    func update(_ id: String, _ change: (inout Board) -> Void) {
        guard let index = entries.firstIndex(where: { $0.id == id }), !entries[index].builtIn else { return }
        var board = entries[index].board
        change(&board)
        guard board != entries[index].board else { return }
        entries[index].board = board
        dirty.insert(id)
        scheduleSave()
    }

    @discardableResult
    func add(_ board: Board) -> String {
        let id = "own-" + UUID().uuidString.lowercased()
        var copy = board
        copy.name = freeName(board.name)
        entries.append(BoardEntry(id: id, board: copy, builtIn: false))
        dirty.insert(id)
        scheduleSave()
        return id
    }

    @discardableResult
    func duplicate(_ id: String) -> String? {
        guard let source = entry(id) else { return nil }
        var copy = source.board
        copy.name = source.board.name + " copy"
        return add(copy)
    }

    func importBoard(from url: URL) throws -> String {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        guard size <= Board.maxFileBytes else { throw BoardError("The file is larger than 512 KB.") }
        guard let data = try? Data(contentsOf: url) else { throw BoardError("The file could not be read.") }
        return add(try Board(data: data))
    }

    func delete(_ id: String) {
        guard let index = entries.firstIndex(where: { $0.id == id }), !entries[index].builtIn else { return }
        entries.remove(at: index)
        active.removeAll { $0 == id }
        if active.isEmpty, let first = entries.first { active = [first.id] }
        dirty.remove(id)
        try? FileManager.default.removeItem(at: fileURL(id))
        scheduleSave()
    }

    private func freeName(_ wanted: String) -> String {
        let taken = Set(entries.map(\.board.name))
        guard taken.contains(wanted) else { return wanted }
        var number = 2
        while taken.contains("\(wanted) \(number)") { number += 1 }
        return "\(wanted) \(number)"
    }

    // MARK: Saving

    private func scheduleSave() {
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.saveNow() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: work)
    }

    /// Writes everything that changed, then the keyboard's snapshot.
    func saveNow() {
        pending?.cancel()
        pending = nil
        let files = FileManager.default
        try? files.createDirectory(at: boardsFolder, withIntermediateDirectories: true)
        for id in dirty {
            guard let entry = entry(id) else { continue }
            try? entry.board.jsonData().write(to: fileURL(id), options: .atomic)
        }
        dirty.removeAll()
        let state = State(options: options, active: active, own: entries.filter { !$0.builtIn }.map(\.id))
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? encoder.encode(state) {
            try? data.write(to: stateURL, options: .atomic)
        }
        let snapshot = KeyboardSnapshot(options: options,
                                        boards: activeEntries.map { .init(id: $0.id, board: $0.board) })
        try? snapshot.data().write(to: folder.appendingPathComponent(Store.snapshotName), options: .atomic)
        let name = CFNotificationName(Store.changedNotification as CFString)
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), name, nil, nil, true)
    }
}

/// A board as a file, for the Files exporter and the share sheet.
struct BoardFile: FileDocument {
    static let readableContentTypes: [UTType] = [.json]

    var name: String
    var text: String

    init(name: String, text: String) {
        self.name = name
        self.text = text
    }

    init(configuration: ReadConfiguration) throws {
        guard let data = configuration.file.regularFileContents, let text = String(data: data, encoding: .utf8) else {
            throw CocoaError(.fileReadCorruptFile)
        }
        self.name = configuration.file.filename ?? "board"
        self.text = text
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: Data(text.utf8))
    }

    /// The name without the .json the system adds.
    var fileStem: String {
        let safe = name.map { $0.isLetter || $0.isNumber || $0 == "-" || $0 == " " ? $0 : "-" }
        let stem = String(safe).trimmingCharacters(in: .whitespaces)
        return (stem.isEmpty ? "board" : stem) + ".wikkey"
    }

    var fileName: String { fileStem + ".json" }
}

/// The share sheet, shown from the row that asked for it. The board is written
/// to a file in the app's temporary folder for the sheet and removed afterwards.
enum Sharing {
    static func share(_ file: BoardFile, from anchor: UIView?) {
        guard let anchor, let window = anchor.window, var top = window.rootViewController else { return }
        while let next = top.presentedViewController { top = next }
        let folder = FileManager.default.temporaryDirectory
            .appendingPathComponent("export-" + UUID().uuidString, isDirectory: true)
        let url = folder.appendingPathComponent(file.fileName)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try Data(file.text.utf8).write(to: url, options: .atomic)
        } catch {
            return
        }
        let sheet = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        sheet.completionWithItemsHandler = { _, _, _, _ in
            try? FileManager.default.removeItem(at: folder)
        }
        sheet.popoverPresentationController?.sourceView = anchor
        sheet.popoverPresentationController?.sourceRect = anchor.bounds
        top.present(sheet, animated: true)
    }
}

/// An invisible view under a row's icon, for the share sheet to point at.
struct ShareAnchor: UIViewRepresentable {
    final class Holder {
        weak var view: UIView?
    }

    let holder: Holder

    func makeUIView(context: Context) -> UIView {
        let view = UIView()
        view.isUserInteractionEnabled = false
        holder.view = view
        return view
    }

    func updateUIView(_ view: UIView, context: Context) {
        holder.view = view
    }
}
