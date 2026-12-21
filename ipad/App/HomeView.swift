// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.

import SwiftUI
import UniformTypeIdentifiers

struct HomeView: View {
    @EnvironmentObject private var library: Library
    @Environment(\.scenePhase) private var scenePhase
    @State private var path: [Route] = []
    @State private var sample = ""
    @State private var importing = false
    @State private var importProblem: String?
    @State private var keyboardIsOn: Bool?

    private let columns = [GridItem(.adaptive(minimum: 290, maximum: 460), spacing: 14, alignment: .top)]

    var body: some View {
        NavigationStack(path: $path) {
            ScrollView {
                VStack(alignment: .leading, spacing: 30) {
                    header
                    tryIt
                    boards
                    more
                    Text("Wikkey has no network code and keeps nothing you type.")
                        .font(.footnote)
                        .foregroundStyle(Color.inkSoft)
                }
                .padding(.horizontal, 16)
                .padding(.top, 20)
                .padding(.bottom, 32)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(Color.paper.ignoresSafeArea())
            .safeAreaInset(edge: .top, spacing: 0) {
                // Keeps scrolled cards from showing through the status bar.
                Color.paper
                    .frame(height: 0)
                    .background(Color.paper, ignoresSafeAreaEdges: .top)
            }
            .toolbar(.hidden, for: .navigationBar)
            .navigationTitle("Wikkey")
            .navigationDestination(for: Route.self) { route in
                switch route {
                case .board(let id): BoardScreen(id: id, path: $path)
                case .options: OptionsView()
                case .setup: SetupView()
                }
            }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { result in
            switch result {
            case .success(let url):
                do {
                    let id = try library.importBoard(from: url)
                    path.append(.board(id))
                } catch {
                    importProblem = "\(error)"
                }
            case .failure:
                importProblem = "The file could not be opened."
            }
        }
        .alert("This board could not be imported", isPresented: Binding(get: { importProblem != nil }, set: { if !$0 { importProblem = nil } })) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(importProblem ?? "")
        }
        .onAppear { keyboardIsOn = library.keyboardIsOn }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { keyboardIsOn = library.keyboardIsOn }
        }
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Wikkey")
                .font(.largeTitle)
                .foregroundStyle(Color.ink)
                .accessibilityAddTraits(.isHeader)
            Text("An on-screen keyboard you lay out yourself.")
                .font(.body)
                .foregroundStyle(Color.inkSoft)
            if let keyboardIsOn {
                Button {
                    path.append(.setup)
                } label: {
                    HStack(spacing: 8) {
                        Circle()
                            .fill(keyboardIsOn ? Color.verdigris : Color.ochre)
                            .frame(width: 8, height: 8)
                        Text(keyboardIsOn ? "The keyboard is turned on in Settings." : "The keyboard is not turned on yet. See how.")
                            .font(.subheadline)
                            .foregroundStyle(Color.ink)
                    }
                    .padding(.top, 6)
                }
                .buttonStyle(.plain)
            }
            if !library.shared {
                Text("This build has no App Group, so the keyboard cannot read the boards and options chosen here and uses its built-in defaults. The README explains how to set the group when building.")
                    .font(.footnote)
                    .foregroundStyle(Color.inkSoft)
                    .padding(.top, 6)
            }
        }
    }

    private var tryIt: some View {
        VStack(alignment: .leading, spacing: 10) {
            SectionTitle("Try it")
            TextField("Type here", text: $sample, axis: .vertical)
                .lineLimit(3...8)
                .font(.body)
                .foregroundStyle(Color.ink)
                .padding(12)
                .card()
            Text("Hold the globe key and choose Wikkey. What is typed here is not kept.")
                .font(.footnote)
                .foregroundStyle(Color.inkSoft)
        }
    }

    private var boards: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                SectionTitle("Boards")
                Spacer()
                Button {
                    importing = true
                } label: {
                    Label("Import a board", systemImage: "square.and.arrow.down")
                        .font(.subheadline)
                }
                .buttonStyle(.plain)
                .foregroundStyle(Color.ink)
            }
            Text("Boards with a tick are in the keyboard. With more than one, the keyboard gets a key to step through them.")
                .font(.footnote)
                .foregroundStyle(Color.inkSoft)
            LazyVGrid(columns: columns, alignment: .leading, spacing: 14) {
                ForEach(library.entries) { entry in
                    BoardCard(entry: entry, inUse: library.isActive(entry.id)) {
                        path.append(.board(entry.id))
                    } toggle: {
                        library.setActive(entry.id, !library.isActive(entry.id))
                    }
                }
            }
        }
    }

    private var more: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button {
                path.append(.options)
            } label: {
                RowLabel(symbol: "slider.horizontal.3", mark: .prussian, title: "Options",
                         detail: "Extra rows, holding and swiping, size, sound")
            }
            .buttonStyle(.plain)
            RowDivider()
            Button {
                path.append(.setup)
            } label: {
                RowLabel(symbol: "keyboard", mark: .verdigris, title: "Turning the keyboard on",
                         detail: "Where it is in Settings, Full Access, hardware keyboards")
            }
            .buttonStyle(.plain)
        }
        .card()
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct BoardCard: View {
    var entry: BoardEntry
    var inUse: Bool
    var open: () -> Void
    var toggle: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Button(action: open) {
                BoardMiniature(board: entry.board)
                    .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Color.hairline, lineWidth: 1))
                    .allowsHitTesting(false)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Open \(entry.board.name)")
            HStack(alignment: .center, spacing: 10) {
                Button(action: open) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(entry.board.name)
                            .font(.body.weight(.medium))
                            .foregroundStyle(Color.ink)
                        Text(detail)
                            .font(.footnote)
                            .foregroundStyle(Color.inkSoft)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                Button(action: toggle) {
                    InUseMark(on: inUse)
                        .frame(width: 40, height: 40)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(inUse ? "In the keyboard" : "Not in the keyboard")
                .accessibilityHint("Adds the board to the keyboard or takes it out")
            }
        }
        .padding(12)
        .card()
    }

    private var detail: String {
        let keys = "\(entry.board.keyCount) keys"
        return "\(entry.board.languageName) · \(keys) · \(entry.builtIn ? "built in" : "yours")"
    }
}
