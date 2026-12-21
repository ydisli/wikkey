// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// One board: what it looks like on each layer, whether the keyboard uses it,
// and, for a board of your own, the editor. Tapping a key opens its inspector.

import SwiftUI
import UIKit
import UniformTypeIdentifiers

struct KeyPlace: Hashable {
    var row: Int
    var index: Int

    var source: KeySource { .board(row: row, index: index) }
}

struct BoardScreen: View {
    let id: String
    @Binding var path: [Route]
    @EnvironmentObject private var library: Library
    @State private var layer = Layer.letters
    @State private var place = KeyPlace(row: 0, index: 0)
    @State private var inspecting = false
    @State private var renaming = false
    @State private var draftName = ""
    @State private var addingLayer = false
    @State private var draftLayer = ""
    @State private var layerProblem = false
    @State private var confirmingDelete = false
    @State private var exporting = false
    @State private var shareAnchor = ShareAnchor.Holder()
    @Environment(\.horizontalSizeClass) private var sizeClass

    private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    var body: some View {
        Group {
            if let entry = library.entry(id) {
                content(entry)
            } else {
                Color.paper
            }
        }
        .background(Color.paper.ignoresSafeArea())
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.visible, for: .navigationBar)
        .toolbar {
            if library.entry(id)?.builtIn == false {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        inspecting.toggle()
                    } label: {
                        Image(systemName: "sidebar.trailing")
                    }
                    .accessibilityLabel(inspecting ? "Hide the key inspector" : "Show the key inspector")
                }
            }
        }
        .inspector(isPresented: $inspecting) {
            KeyInspector(boardID: id, place: $place) { inspecting = false }
                .inspectorColumnWidth(min: 320, ideal: 380, max: 460)
                .presentationDetents([.medium, .large])
                .presentationBackgroundInteraction(.enabled(upThrough: .medium))
                .tint(Color.ink)
        }
        .fileExporter(isPresented: $exporting,
                      document: library.entry(id).map { BoardFile(name: $0.board.name, text: $0.board.jsonText()) },
                      contentType: .json,
                      defaultFilename: library.entry(id).map { BoardFile(name: $0.board.name, text: "").fileStem }) { _ in }
        .alert("Rename the board", isPresented: $renaming) {
            TextField("Name", text: $draftName)
            Button("Cancel", role: .cancel) {}
            Button("Rename") {
                let name = String(draftName.trimmingCharacters(in: .whitespacesAndNewlines).prefix(60))
                if !name.isEmpty { library.update(id) { $0.name = name } }
            }
        }
        .alert("Add a layer", isPresented: $addingLayer) {
            TextField("Name, such as greek", text: $draftLayer)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            Button("Cancel", role: .cancel) {}
            Button("Add") {
                let name = draftLayer.trimmingCharacters(in: .whitespaces).lowercased()
                var added = false
                library.update(id) { added = $0.addLayer(name) }
                if added { layer = name } else { layerProblem = true }
            }
        } message: {
            Text("Lower-case letters, digits, - and _. Give a key the role \u{201C}Switches layer\u{201D} to reach it.")
        }
        .alert("That name cannot be used", isPresented: $layerProblem) {
            Button("OK", role: .cancel) {}
        } message: {
            Text("A layer name has lower-case letters, digits, - and _, is not letters, shift, symbols or more, and is not used twice. A board holds eight layers of its own.")
        }
    }

    private func content(_ entry: BoardEntry) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 22) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(entry.board.name)
                        .font(.title2)
                        .foregroundStyle(Color.ink)
                    Text("\(entry.board.languageName) · \(entry.board.keyCount) keys · \(entry.builtIn ? "built in" : "yours")")
                        .font(.subheadline)
                        .foregroundStyle(Color.inkSoft)
                    if let detail = entry.board.detail {
                        Text(detail)
                            .font(.subheadline)
                            .foregroundStyle(Color.inkSoft)
                            .padding(.top, 2)
                    }
                }
                VStack(alignment: .leading, spacing: 10) {
                    layerPicker(entry.board)
                    KeyboardPreview(board: entry.board, layer: layer, options: editorOptions,
                                    environment: KeyboardEnvironment(isPad: isPad, editing: true),
                                    interaction: entry.builtIn ? .none : .selecting,
                                    selected: inspecting ? place.source : nil) { source in
                        if case .board(let row, let index) = source {
                            place = KeyPlace(row: row, index: index)
                            inspecting = true
                        }
                    }
                    .aspectRatio(aspect(entry.board), contentMode: .fit)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(Color.hairline, lineWidth: 1))
                    Text(entry.builtIn
                         ? "Built-in boards stay as they are. Make a copy to change its keys."
                         : "Tap a key to change what it types, what it offers when held, its width, or to disable it. An empty socket is a key that does nothing.")
                        .font(.footnote)
                        .foregroundStyle(Color.inkSoft)
                }
                .frame(maxWidth: 720, alignment: .leading)
                actions(entry)
                if !entry.builtIn { details(entry.board) }
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, inspecting && sizeClass == .compact ? 380 : 32)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var editorOptions: Options {
        var options = Options()
        options.legend = library.options.legend
        options.gap = library.options.gap
        return options
    }

    private func aspect(_ board: Board) -> CGFloat {
        let units = board.rows.map { $0.reduce(0.0) { $0 + $1.width } }.max() ?? 10
        return CGFloat(units) / (CGFloat(max(board.rows.count, 1)) * (isPad && !inspecting ? 1.0 : 1.25))
    }

    @ViewBuilder
    private func layerPicker(_ board: Board) -> some View {
        let layers = board.allLayers
        if layers.count <= 5 {
            Picker("Layer", selection: $layer) {
                ForEach(layers, id: \.self) { Text(Naming.layer($0)).tag($0) }
            }
            .pickerStyle(.segmented)
        } else {
            Picker("Layer shown", selection: $layer) {
                ForEach(layers, id: \.self) { Text(Naming.layer($0)).tag($0) }
            }
            .pickerStyle(.menu)
        }
    }

    private func actions(_ entry: BoardEntry) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Toggle(isOn: Binding(get: { library.isActive(id) }, set: { library.setActive(id, $0) })) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("In the keyboard")
                        .font(.body)
                        .foregroundStyle(Color.ink)
                    if library.isActive(id), library.active.count == 1 {
                        Text("The keyboard always keeps one board.")
                            .font(.footnote)
                            .foregroundStyle(Color.inkSoft)
                    }
                }
            }
            .tint(Color.verdigris)
            .disabled(library.isActive(id) && library.active.count == 1)
            .padding(.vertical, 9)
            .padding(.horizontal, 14)
            RowDivider().padding(.leading, -36)
            if entry.builtIn {
                Button {
                    if let copy = library.duplicate(id) {
                        path.append(.board(copy))
                    }
                } label: {
                    RowLabel(symbol: "plus.square.on.square", mark: .prussian, title: "Make a copy to edit", detail: nil)
                }
                .buttonStyle(.plain)
            } else {
                Button {
                    draftName = entry.board.name
                    renaming = true
                } label: {
                    RowLabel(symbol: "pencil", mark: .prussian, title: "Rename", detail: nil)
                }
                .buttonStyle(.plain)
                RowDivider()
                Button {
                    if let copy = library.duplicate(id) {
                        path.append(.board(copy))
                    }
                } label: {
                    RowLabel(symbol: "plus.square.on.square", mark: .prussian, title: "Duplicate", detail: nil)
                }
                .buttonStyle(.plain)
            }
            RowDivider()
            Button {
                exporting = true
            } label: {
                RowLabel(symbol: "folder", mark: .ochre, title: "Save as a file",
                         detail: "A small JSON file; BOARDS.md in the source describes it")
            }
            .buttonStyle(.plain)
            RowDivider()
            Button {
                Sharing.share(BoardFile(name: entry.board.name, text: entry.board.jsonText()), from: shareAnchor.view)
            } label: {
                RowLabel(symbol: "square.and.arrow.up", mark: .ochre, title: "Share", detail: nil)
            }
            .buttonStyle(.plain)
            .background(alignment: .leading) {
                ShareAnchor(holder: shareAnchor).frame(width: 56)
            }
            if !entry.builtIn {
                RowDivider()
                Button {
                    confirmingDelete = true
                } label: {
                    RowLabel(symbol: "trash", mark: .vermilion, title: "Delete", detail: nil)
                }
                .buttonStyle(.plain)
                .confirmationDialog("Delete this board?", isPresented: $confirmingDelete, titleVisibility: .visible) {
                    Button("Delete", role: .destructive) {
                        path.removeAll { $0 == .board(id) }
                        library.delete(id)
                    }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text("It cannot be brought back. Save it as a file first to keep a copy.")
                }
            }
        }
        .card()
        .frame(maxWidth: 720, alignment: .leading)
    }

    private func details(_ board: Board) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionTitle("Details")
            VStack(alignment: .leading, spacing: 0) {
                HStack {
                    Text("Language")
                        .font(.body)
                        .foregroundStyle(Color.ink)
                    Spacer()
                    LanguageField(tag: board.language) { tag in
                        library.update(id) { $0.language = tag }
                    }
                }
                .padding(.vertical, 11)
                .padding(.horizontal, 14)
                RowDivider().padding(.leading, -36)
                Toggle(isOn: Binding(get: { board.numberRow }, set: { on in library.update(id) { $0.numberRow = on } })) {
                    Text("Takes the number row")
                        .font(.body)
                        .foregroundStyle(Color.ink)
                }
                .tint(Color.verdigris)
                .padding(.vertical, 9)
                .padding(.horizontal, 14)
                ForEach(board.layers, id: \.self) { name in
                    RowDivider().padding(.leading, -36)
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(name)
                                .font(.body)
                                .foregroundStyle(Color.ink)
                            Text("A layer of your own")
                                .font(.footnote)
                                .foregroundStyle(Color.inkSoft)
                        }
                        Spacer()
                        Button {
                            if layer == name { layer = Layer.letters }
                            library.update(id) { $0.removeLayer(name) }
                        } label: {
                            Image(systemName: "minus.circle")
                                .font(.body)
                                .foregroundStyle(Color.vermilion)
                                .frame(width: 40, height: 36)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Remove the layer \(name)")
                    }
                    .padding(.vertical, 6)
                    .padding(.leading, 14)
                    .padding(.trailing, 6)
                }
                if board.layers.count < 8 {
                    RowDivider().padding(.leading, -36)
                    Button {
                        draftLayer = ""
                        addingLayer = true
                    } label: {
                        RowLabel(symbol: "square.stack", mark: .madder, title: "Add a layer",
                                 detail: "Beyond letters, shift, symbols and more symbols")
                    }
                    .buttonStyle(.plain)
                }
            }
            .card()
            Text("The language is a tag such as en, tr or de. It decides how letters are capitalised: with tr, i becomes İ.")
                .font(.footnote)
                .foregroundStyle(Color.inkSoft)
        }
        .frame(maxWidth: 720, alignment: .leading)
    }
}

/// A short field for a language tag; it saves only tags the format accepts.
private struct LanguageField: View {
    var save: (String) -> Void
    @State private var text: String

    init(tag: String, save: @escaping (String) -> Void) {
        self.save = save
        _text = State(initialValue: tag)
    }

    var body: some View {
        TextField("en", text: $text)
            .multilineTextAlignment(.trailing)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .font(.body)
            .foregroundStyle(Color.ink)
            .frame(maxWidth: 140)
            .onChange(of: text) { _, new in
                let tag = new.trimmingCharacters(in: .whitespaces)
                let fits = !tag.isEmpty && tag.count <= 35 && tag.unicodeScalars.allSatisfy {
                    $0.isASCII && ($0.properties.isAlphabetic || ("0"..."9").contains($0) || $0 == "-")
                }
                if fits { save(tag) }
            }
    }
}
