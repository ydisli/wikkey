// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// How to turn the keyboard on, why Full Access is never needed, and
// what iPadOS allows for hardware keyboards.

import SwiftUI
import UIKit

struct SetupView: View {
    @Environment(\.openURL) private var openURL

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 30) {
                VStack(alignment: .leading, spacing: 14) {
                    SectionTitle("Turn the keyboard on")
                    VStack(alignment: .leading, spacing: 0) {
                        step(1, "Open Settings and go to General > Keyboard > Keyboards.")
                        RowDivider()
                        step(2, "Tap Add New Keyboard and choose Wikkey.")
                        RowDivider()
                        step(3, "In any app, bring up the keyboard, hold the globe key and choose Wikkey.")
                    }
                    .card()
                    Button {
                        if let url = URL(string: UIApplication.openSettingsURLString) { openURL(url) }
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: "gearshape")
                                .foregroundStyle(Color.prussian)
                            Text("Open Settings")
                                .foregroundStyle(Color.ink)
                        }
                        .font(.body)
                        .padding(.vertical, 10)
                        .padding(.horizontal, 14)
                        .card()
                    }
                    .buttonStyle(.plain)
                    note("To take Wikkey out again, swipe it away in the Keyboards list.")
                }

                VStack(alignment: .leading, spacing: 10) {
                    SectionTitle("Full Access is never needed")
                    paragraph("Many keyboards ask for Allow Full Access in Settings. Wikkey is built without it: its entry in the Keyboards list has no such switch, and nothing in the keyboard waits for one.")
                    paragraph("Without Full Access, iPadOS keeps a keyboard away from the network and from other apps. Wikkey has no network code in any case, and it does not store or log what you type. The boards and options you choose here are saved on the device, in a folder the keyboard can read and cannot write.")
                    paragraph("Two things the system reserves: password fields always use Apple’s keyboard, and haptic taps need Full Access, so Wikkey has a click sound and no haptics.")
                }

                VStack(alignment: .leading, spacing: 10) {
                    SectionTitle("Hardware keyboards")
                    paragraph("iPadOS does not let any app remap a hardware keyboard, so Wikkey changes only the keyboard on the screen. A keyboard attached by cable, Bluetooth or the Smart Connector types as iPadOS decides.")
                    paragraph("What the system itself offers is in Settings > General > Keyboard > Hardware Keyboard > Modifier Keys, where Caps Lock, Control, Option, Command and Globe can be swapped or switched off. The layout of a hardware keyboard is chosen on the same Hardware Keyboard page.")
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 12)
            .padding(.bottom, 32)
            .frame(maxWidth: 680, alignment: .leading)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.paper.ignoresSafeArea())
        .navigationTitle("Turning the keyboard on")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.visible, for: .navigationBar)
    }

    private func step(_ number: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text("\(number)")
                .font(.body.monospacedDigit())
                .foregroundStyle(Color.ink)
                .frame(width: 24, height: 24)
                .overlay(Circle().strokeBorder(Color.prussian, lineWidth: 1.5))
            Text(text)
                .font(.body)
                .foregroundStyle(Color.ink)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, 11)
        .padding(.horizontal, 14)
    }

    private func paragraph(_ text: String) -> some View {
        Text(text)
            .font(.body)
            .foregroundStyle(Color.ink)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func note(_ text: String) -> some View {
        Text(text)
            .font(.footnote)
            .foregroundStyle(Color.inkSoft)
            .fixedSize(horizontal: false, vertical: true)
    }
}
