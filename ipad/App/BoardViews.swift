// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The keyboard's own drawing code, shown inside the app: as a miniature on a
// board's card, as a preview of the options, and as the editor's surface.

import SwiftUI
import UIKit

struct KeyboardPreview: UIViewRepresentable {
    var board: Board
    var layer = Layer.letters
    var options = Options()
    var environment = KeyboardEnvironment(editing: true)
    var interaction = KeyboardView.Interaction.none
    var selected: KeySource?
    var spaceLabel: String?
    var onSelect: ((KeySource) -> Void)?

    func makeUIView(context: Context) -> KeyboardView {
        let view = KeyboardView(engine: TypingEngine(board: board, options: options))
        view.interaction = interaction
        view.environment = environment
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        return view
    }

    func updateUIView(_ view: KeyboardView, context: Context) {
        var changed = false
        if view.engine.board != board {
            view.engine.board = board
            changed = true
        }
        if view.engine.options != options {
            view.engine.options = options
            changed = true
        }
        if view.interaction != interaction {
            view.interaction = interaction
            changed = true
        }
        view.engine.spaceLabel = spaceLabel
        view.engine.show(layer: layer)
        view.onSelect = onSelect
        view.selected = selected
        if view.environment != environment {
            view.environment = environment
        } else if changed {
            view.reload()
        } else {
            view.refresh()
        }
    }

    /// As tall as the real keyboard would be at this width.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: KeyboardView, context: Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite, width > 0 else { return nil }
        if let height = proposal.height, height.isFinite, height > 0, environment.editing {
            return CGSize(width: width, height: height)
        }
        let height = BoardLayout.height(board: board, width: width, options: options, env: environment)
        return CGSize(width: width, height: height)
    }
}

/// A board drawn small, legends included, so layouts can be told apart at a glance.
struct BoardMiniature: View {
    @EnvironmentObject private var library: Library
    var board: Board

    private var miniatureOptions: Options {
        var options = Options()
        options.keycaps = library.options.keycaps
        options.gap = 3
        options.swipeHints = false
        return options
    }

    /// Every miniature has the same shape, so the cards line up in their grid.
    private let aspect: CGFloat = 2.25

    var body: some View {
        KeyboardPreview(board: board, options: miniatureOptions)
            .aspectRatio(aspect, contentMode: .fit)
            .padding(5)
            .background(Color(uiColor: Palette.caps(library.options.keycaps).plate))
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// A keycap set drawn small: a letter cap and a working cap on the set's plate.
struct KeycapSwatch: UIViewRepresentable {
    var keycaps: Options.Keycaps

    func makeUIView(context: Context) -> KeycapSwatchView {
        KeycapSwatchView(frame: .zero)
    }

    func updateUIView(_ view: KeycapSwatchView, context: Context) {
        view.keycaps = keycaps
    }
}

/// The round mark that says a board is in use.
struct InUseMark: View {
    var on: Bool

    var body: some View {
        ZStack {
            if on {
                Circle().fill(Color.prussian)
                Image(systemName: "checkmark")
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(Color.card)
            } else {
                Circle().strokeBorder(Color.inkFaint, lineWidth: 1.5)
            }
        }
        .frame(width: 26, height: 26)
    }
}
