// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The app's look in one place: the palette as SwiftUI colours, and the few
// shapes every screen shares.

import SwiftUI
import UIKit

extension Color {
    static let paper = Color(uiColor: Palette.paper)
    static let card = Color(uiColor: Palette.card)
    static let hairline = Color(uiColor: Palette.hairline)
    static let ink = Color(uiColor: Palette.ink)
    static let inkSoft = Color(uiColor: Palette.inkSoft)
    static let inkFaint = Color(uiColor: Palette.inkFaint)
    static let prussian = Color(uiColor: Palette.prussian)
    static let verdigris = Color(uiColor: Palette.verdigris)
    static let vermilion = Color(uiColor: Palette.vermilion)
    static let ochre = Color(uiColor: Palette.ochre)
    static let madder = Color(uiColor: Palette.madder)
}

/// A sheet of card stock on the paper: a flat fill and a hairline, no shadow.
struct CardBackground: ViewModifier {
    var radius: CGFloat = 10

    func body(content: Content) -> some View {
        content
            .background(Color.card, in: RoundedRectangle(cornerRadius: radius, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: radius, style: .continuous).strokeBorder(Color.hairline, lineWidth: 1))
    }
}

extension View {
    func card(radius: CGFloat = 10) -> some View {
        modifier(CardBackground(radius: radius))
    }
}

/// A section title: a size up from the text, regular weight.
struct SectionTitle: View {
    var text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text)
            .font(.title3)
            .foregroundStyle(Color.ink)
            .accessibilityAddTraits(.isHeader)
    }
}

/// One line in a card: a small coloured mark, a name, a grey detail line.
struct RowLabel: View {
    var symbol: String
    var mark: Color
    var title: String
    var detail: String?

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Image(systemName: symbol)
                .font(.body)
                .foregroundStyle(mark)
                .frame(width: 24)
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.body)
                    .foregroundStyle(Color.ink)
                if let detail {
                    Text(detail)
                        .font(.footnote)
                        .foregroundStyle(Color.inkSoft)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, 11)
        .padding(.horizontal, 14)
        .contentShape(Rectangle())
    }
}

struct RowDivider: View {
    var body: some View {
        Rectangle()
            .fill(Color.hairline)
            .frame(height: 1)
            .padding(.leading, 50)
    }
}

extension Board {
    var languageName: String {
        Locale.current.localizedString(forIdentifier: language) ?? language
    }
}

enum Naming {
    static func layer(_ layer: String) -> String {
        switch layer {
        case Layer.letters: return "Letters"
        case Layer.shift: return "Shift"
        case Layer.symbols: return "Symbols"
        case Layer.more: return "More symbols"
        default: return layer
        }
    }

    static func role(_ role: KeyRole) -> String {
        switch role {
        case .character: return "Types a character"
        case .snippet: return "Types a phrase"
        case .shift: return "Shift"
        case .backspace: return "Backspace"
        case .return: return "Return"
        case .space: return "Space"
        case .tab: return "Tab"
        case .layer: return "Switches layer"
        case .globe: return "Next keyboard (globe)"
        case .board: return "Next Wikkey board"
        case .left: return "Cursor left"
        case .right: return "Cursor right"
        case .up: return "Cursor up"
        case .down: return "Cursor down"
        case .wordLeft: return "Cursor to word start"
        case .wordRight: return "Cursor to word end"
        case .dismiss: return "Hides the keyboard"
        case .none: return "Disabled"
        }
    }
}
