// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Everything about one key: its role, what it types on each layer, what it
// offers when held or swiped, its width, and whether it is there at all.

import SwiftUI

struct KeyInspector: View {
    let boardID: String
    @Binding var place: KeyPlace
    @EnvironmentObject private var library: Library
    var close: () -> Void
    @State private var roleBeforeDisabling: KeyRole?

    private var board: Board? { library.entry(boardID)?.board }

    private var key: BoardKey? {
        guard let board, board.rows.indices.contains(place.row),
              board.rows[place.row].indices.contains(place.index) else { return nil }
        return board.rows[place.row][place.index]
    }

    private func change(_ edit: (inout BoardKey) -> Void) {
        library.update(boardID) { board in
            guard board.rows.indices.contains(place.row),
                  board.rows[place.row].indices.contains(place.index) else { return }
            edit(&board.rows[place.row][place.index])
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Text("Row \(place.row + 1), key \(place.index + 1)")
                    .font(.body.weight(.medium))
                    .foregroundStyle(Color.ink)
                Spacer()
                Button("Done", action: close)
                    .font(.body)
                    .foregroundStyle(Color.ink)
            }
            .padding(.horizontal, 20)
            .padding(.top, 16)
            .padding(.bottom, 10)
            if let board, let key {
                form(board, key)
                    .id(place)
            } else {
                Spacer()
            }
        }
        .background(Color.paper.ignoresSafeArea())
    }

    private func form(_ board: Board, _ key: BoardKey) -> some View {
        Form {
            Section {
                Toggle("Disabled", isOn: Binding(get: { key.role == .none }, set: { off in
                    if off {
                        roleBeforeDisabling = key.role
                        change { $0.role = .none }
                    } else {
                        let back = roleBeforeDisabling ?? (key.text != nil ? .snippet : .character)
                        setRole(back == .none ? .character : back)
                    }
                }))
                .tint(Color.verdigris)
                Picker("Role", selection: Binding(get: { key.role }, set: { setRole($0) })) {
                    ForEach(KeyRole.allCases, id: \.self) { role in
                        Text(Naming.role(role)).tag(role)
                    }
                }
                Stepper(value: Binding(get: { key.width }, set: { width in change { $0.width = width } }),
                        in: 0.5...8, step: 0.25) {
                    HStack {
                        Text("Width")
                        Spacer()
                        Text(key.width == 1 ? "1 key" : "\(Board.trim(key.width)) keys")
                            .foregroundStyle(Color.inkSoft)
                    }
                }
                if key.role != .none, key.role != .globe {
                    PlainField(title: "Legend", prompt: "Automatic",
                               text: Binding(get: { key.label ?? "" },
                                             set: { text in change { $0.label = text.isEmpty ? nil : String(text.prefix(24)) } }))
                }
            } footer: {
                if key.role == .none {
                    FormNote("A disabled key keeps its place and is drawn as an empty socket.")
                }
            }
            .listRowBackground(Color.card)

            if key.role == .layer {
                Section {
                    Picker("Goes to", selection: Binding(get: { key.to ?? Layer.symbols }, set: { target in change { $0.to = target } })) {
                        ForEach([Layer.letters, Layer.symbols, Layer.more] + board.layers, id: \.self) { name in
                            Text(Naming.layer(name)).tag(name)
                        }
                    }
                } footer: {
                    FormNote("Pressed on its own layer, the key leads back to letters.")
                }
                .listRowBackground(Color.card)
            }

            if key.role == .snippet {
                Section {
                    TextField("Text to type", text: Binding(get: { key.text ?? "" },
                                                           set: { text in change { $0.text = String(text.prefix(2000)) } }),
                              axis: .vertical)
                        .lineLimit(2...8)
                } header: {
                    FormHeader("Phrase")
                }
                .listRowBackground(Color.card)
            }

            if key.role == .character {
                ForEach([Layer.letters, Layer.shift, Layer.symbols, Layer.more] + board.layers, id: \.self) { name in
                    LayerFields(layer: name, board: board, key: key, change: change)
                }
            }

            Section {
                Button {
                    library.update(boardID) { board in
                        guard board.rows.indices.contains(place.row), board.rows[place.row].count < 20 else { return }
                        board.rows[place.row].insert(BoardKey(), at: min(place.index + 1, board.rows[place.row].count))
                    }
                    place.index += 1
                } label: {
                    Label { Text("Add a key after this one") } icon: { Image(systemName: "plus").foregroundStyle(Color.prussian) }
                }
                Button {
                    library.update(boardID) { board in
                        guard board.rows.count < 8 else { return }
                        board.rows.insert([BoardKey()], at: min(place.row + 1, board.rows.count))
                    }
                    place = KeyPlace(row: place.row + 1, index: 0)
                } label: {
                    Label { Text("Add a row below") } icon: { Image(systemName: "rectangle.stack.badge.plus").foregroundStyle(Color.prussian) }
                }
                Button {
                    remove()
                } label: {
                    Label { Text("Remove this key") } icon: { Image(systemName: "minus").foregroundStyle(Color.vermilion) }
                }
                .disabled(board.keyCount <= 1)
            } footer: {
                FormNote("A new key starts as an empty socket; give it something to type. Removing the last key of a row removes the row.")
            }
            .listRowBackground(Color.card)
        }
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .foregroundStyle(Color.ink)
    }

    private func setRole(_ role: KeyRole) {
        change { key in
            key.role = role
            if role == .layer, key.to == nil { key.to = Layer.symbols }
            if role == .snippet, key.text == nil { key.text = "" }
        }
    }

    private func remove() {
        var closed = false
        library.update(boardID) { board in
            guard board.rows.indices.contains(place.row), board.rows[place.row].indices.contains(place.index),
                  board.keyCount > 1 else { return }
            board.rows[place.row].remove(at: place.index)
            if board.rows[place.row].isEmpty {
                board.rows.remove(at: place.row)
                closed = true
            }
        }
        if closed {
            close()
        } else if let board, board.rows.indices.contains(place.row) {
            place.index = min(place.index, board.rows[place.row].count - 1)
        }
    }
}

/// The three fields of one layer: what the key types, holds and swipes to.
private struct LayerFields: View {
    let layer: String
    let board: Board
    let key: BoardKey
    var change: ((inout BoardKey) -> Void) -> Void
    @State private var held: String

    init(layer: String, board: Board, key: BoardKey, change: @escaping ((inout BoardKey) -> Void) -> Void) {
        self.layer = layer
        self.board = board
        self.key = key
        self.change = change
        _held = State(initialValue: (key.alternates[layer] ?? []).joined(separator: " "))
    }

    var body: some View {
        Section {
            PlainField(title: "Types", prompt: board.output(key, layer: layer) ?? "Nothing",
                       text: Binding(get: { key.out[layer] ?? "" },
                                     set: { text in change { $0.out[layer] = text.isEmpty ? nil : String(text.prefix(64)) } }))
            PlainField(title: "When held", prompt: heldPrompt, text: $held)
                .onChange(of: held) { _, text in
                    let choices = text.split(whereSeparator: { $0.isWhitespace }).prefix(24).map { String($0.prefix(64)) }
                    change { $0.alternates[layer] = choices.isEmpty ? nil : Array(choices) }
                }
            PlainField(title: "Swipe down", prompt: board.swipe(key, layer: layer) ?? "Nothing",
                       text: Binding(get: { key.swipe[layer] ?? "" },
                                     set: { text in change { $0.swipe[layer] = text.isEmpty ? nil : String(text.prefix(64)) } }))
        } header: {
            FormHeader(Naming.layer(layer))
        } footer: {
            if layer == Layer.letters {
                FormNote("Separate held choices with spaces. Grey values are what the key does when a field is left empty: shift capitalises, and the swipe takes the symbol.")
            }
        }
        .listRowBackground(Color.card)
    }

    private var heldPrompt: String {
        let derived = board.alternates(key, layer: layer)
        return derived.isEmpty ? "Nothing" : derived.joined(separator: " ")
    }
}

struct PlainField: View {
    var title: String
    var prompt: String
    @Binding var text: String

    var body: some View {
        HStack(spacing: 12) {
            Text(title)
                .foregroundStyle(Color.ink)
            TextField("", text: $text, prompt: Text(prompt).foregroundStyle(Color.inkFaint))
                .multilineTextAlignment(.trailing)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .foregroundStyle(Color.ink)
        }
    }
}

struct FormHeader: View {
    var text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text)
            .font(.subheadline.weight(.medium))
            .foregroundStyle(Color.ink)
            .textCase(nil)
    }
}

struct FormNote: View {
    var text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text)
            .font(.footnote)
            .foregroundStyle(Color.inkSoft)
            .textCase(nil)
    }
}
