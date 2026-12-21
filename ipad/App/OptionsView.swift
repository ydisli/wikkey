// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Every switch the keyboard has, with a preview drawn by the keyboard's own code.

import SwiftUI
import UIKit

struct OptionsView: View {
    @EnvironmentObject private var library: Library

    private var isPad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    var body: some View {
        Form {
            Section {
                preview
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.paper)
            } footer: {
                FormNote("A preview of \(previewBoard.name) with these options.")
            }

            Section {
                ForEach(Options.Keycaps.allCases, id: \.self) { set in
                    keycapRow(set)
                }
            } header: {
                FormHeader("Keycaps")
            } footer: {
                FormNote("The same sets as Wikkey on the desktop. The keyboard, the previews and the board pictures all use the set chosen here, in light and dark appearance alike.")
            }
            .listRowBackground(Color.card)

            Section {
                toggle("Number row", \.numberRow)
                toggle("Arrow row", \.arrowRow)
            } header: {
                FormHeader("Extra rows")
            } footer: {
                FormNote("The arrow row moves by character, by word and by line. Up and down follow lines that end in a line break: iPadOS does not tell a keyboard where text wraps, so inside a wrapped paragraph they go to its start or end.")
            }
            .listRowBackground(Color.card)

            Section {
                toggle("Split for thumbs on iPad", \.split)
                Picker("One-handed on iPhone", selection: $library.options.oneHanded) {
                    Text("Off").tag(Options.OneHanded.off)
                    Text("Left").tag(Options.OneHanded.left)
                    Text("Right").tag(Options.OneHanded.right)
                }
            } header: {
                FormHeader("Layout")
            } footer: {
                FormNote("Split puts half of each row at either edge of an iPad. One-handed narrows the keyboard on an iPhone held upright; the arrow beside it moves it to the other hand.")
            }
            .listRowBackground(Color.card)

            Section {
                slider("Height", \.height, Options.heightRange, step: 0.05) { "\(Int(($0 * 100).rounded())) %" }
                slider("Gap between keys", \.gap, Options.gapRange, step: 1) { "\(Int($0)) pt" }
                slider("Legend size", \.legend, Options.legendRange, step: 0.05) { "\(Int(($0 * 100).rounded())) %" }
            } header: {
                FormHeader("Size")
            }
            .listRowBackground(Color.card)

            Section {
                toggle("Hold a key for its alternates", \.holdAlternates)
                if library.options.holdAlternates {
                    slider("Hold time", \.holdDelay, Options.holdDelayRange, step: 0.05) { String(format: "%.2f s", $0) }
                }
                toggle("Swipe down for the second symbol", \.swipeDown)
                if library.options.swipeDown {
                    toggle("Show second symbols on the keys", \.swipeHints)
                }
                toggle("Drag on the space bar to move the cursor", \.spaceCursor)
                toggle("Swipe left on backspace to delete a word", \.backspaceWordSwipe)
            } header: {
                FormHeader("Holding and swiping")
            } footer: {
                FormNote("Hold a key, then slide to one of its alternates and let go.")
            }
            .listRowBackground(Color.card)

            Section {
                toggle("Backspace and arrows repeat while held", \.keyRepeat)
                if library.options.keyRepeat {
                    slider("Wait before repeating", \.repeatDelay, Options.repeatDelayRange, step: 0.05) { String(format: "%.2f s", $0) }
                    slider("Repeats", \.repeatsPerSecond, Options.repeatRateRange, step: 1) { "\(Int($0)) a second" }
                }
            } header: {
                FormHeader("Key repeat")
            }
            .listRowBackground(Color.card)

            Section {
                toggle("Capital after the end of a sentence", \.autoCapitalise)
                toggle("Double-tap shift for caps lock", \.capsLock)
                toggle("Two spaces make a full stop", \.doubleSpaceStop)
                toggle("Back to letters after a symbol and a space", \.lettersAfterSpace)
            } header: {
                FormHeader("Typing")
            }
            .listRowBackground(Color.card)

            Section {
                toggle("Show the pressed key above the finger", \.preview)
                toggle("Key click", \.click)
            } header: {
                FormHeader("Feedback")
            } footer: {
                FormNote("The click is the system’s own and sounds only when keyboard sound is on in Settings. Wikkey has no haptics: iPadOS allows them only with Full Access, which Wikkey never asks for.")
            }
            .listRowBackground(Color.card)

            Section {
                Button {
                    library.options = Options()
                } label: {
                    Label { Text("Put every option back") } icon: {
                        Image(systemName: "arrow.uturn.backward").foregroundStyle(Color.ochre)
                    }
                }
                .disabled(library.options == Options())
            }
            .listRowBackground(Color.card)
        }
        .scrollContentBackground(.hidden)
        .background(Color.paper.ignoresSafeArea())
        .foregroundStyle(Color.ink)
        .navigationTitle("Options")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.visible, for: .navigationBar)
    }

    private var previewBoard: Board {
        library.activeEntries.first?.board ?? Board.lastResort
    }

    private var preview: some View {
        KeyboardPreview(board: previewBoard, options: library.options,
                        environment: KeyboardEnvironment(isPad: isPad, landscape: false, needsGlobe: true,
                                                         multipleBoards: library.active.count > 1, editing: false),
                        spaceLabel: library.active.count > 1 ? previewBoard.name : nil)
            .accessibilityHidden(true)
    }

    private func keycapRow(_ set: Options.Keycaps) -> some View {
        let chosen = library.options.keycaps == set
        return Button {
            library.options.keycaps = set
        } label: {
            HStack(spacing: 14) {
                KeycapSwatch(keycaps: set)
                    .frame(width: 64, height: 32)
                Text(set.name)
                    .foregroundStyle(Color.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if chosen {
                    Image(systemName: "checkmark")
                        .font(.body.weight(.medium))
                        .foregroundStyle(Color.prussian)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(set.name)
        .accessibilityAddTraits(chosen ? [.isButton, .isSelected] : .isButton)
    }

    private func toggle(_ title: String, _ keyPath: WritableKeyPath<Options, Bool>) -> some View {
        Toggle(title, isOn: Binding(get: { library.options[keyPath: keyPath] },
                                    set: { library.options[keyPath: keyPath] = $0 }))
            .tint(Color.verdigris)
    }

    private func slider(_ title: String, _ keyPath: WritableKeyPath<Options, Double>, _ range: ClosedRange<Double>,
                        step: Double, format: @escaping (Double) -> String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(title)
                Spacer()
                Text(format(library.options[keyPath: keyPath]))
                    .foregroundStyle(Color.inkSoft)
                    .monospacedDigit()
            }
            Slider(value: Binding(get: { library.options[keyPath: keyPath] },
                                  set: { library.options[keyPath: keyPath] = $0 }),
                   in: range, step: step)
                .tint(Color.prussian)
                .accessibilityLabel(title)
                .accessibilityValue(format(library.options[keyPath: keyPath]))
        }
        .padding(.vertical, 2)
    }
}
