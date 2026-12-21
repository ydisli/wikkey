// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The colours, each with a light and a dark value. Text and keycaps stay in
// warm neutrals; the five inks are for small marks only.

import UIKit

enum Palette {
    static func pair(_ light: UInt32, _ dark: UInt32) -> UIColor {
        UIColor { traits in
            UIColor(hex: traits.userInterfaceStyle == .dark ? dark : light)
        }
    }

    /// Window and keyboard background.
    static let paper = pair(0xEDEAE3, 0x1F1E1C)
    /// A sheet lying on the paper.
    static let card = pair(0xF6F4EE, 0x282725)
    static let hairline = pair(0xD3CEC2, 0x3A3834)

    /// Letter keys.
    static let alphaCap = pair(0xE4DFD3, 0x4B4842)
    static let alphaEdge = pair(0xB3AD9E, 0x121110)
    /// Shift, backspace, return and the other working keys.
    static let modifierCap = pair(0xB9B5AB, 0x34322E)
    static let modifierEdge = pair(0x918D84, 0x100F0E)
    /// The empty socket of a disabled key.
    static let socket = pair(0xE7E3DB, 0x191817)
    static let socketLine = pair(0xC2BCAE, 0x3B3935)

    static let ink = pair(0x1D1C1A, 0xF1EEE7)
    static let inkSoft = pair(0x6A675F, 0xA7A39A)
    static let inkFaint = pair(0x8E8A80, 0x7C7971)

    // Marks.
    static let prussian = pair(0x2B4C7E, 0x6E8FC2)
    static let verdigris = pair(0x3C8A78, 0x58A792)
    static let vermilion = pair(0xC0432B, 0xD6634C)
    static let ochre = pair(0xB3842B, 0xC89B48)
    static let madder = pair(0x8E3B4C, 0xB5607A)
}

extension UIColor {
    convenience init(hex: UInt32) {
        self.init(red: CGFloat((hex >> 16) & 0xFF) / 255,
                  green: CGFloat((hex >> 8) & 0xFF) / 255,
                  blue: CGFloat(hex & 0xFF) / 255,
                  alpha: 1)
    }
}
