// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The colours. The app's paper and inks have a light and a dark value; text
// stays in warm neutrals and the five inks are for small marks only. The
// keycap sets are physical objects and look the same in light and dark: the
// same five sets, with the same colours, as the desktop app.

import UIKit

enum Palette {
    static func pair(_ light: UInt32, _ dark: UInt32) -> UIColor {
        UIColor { traits in
            UIColor(hex: traits.userInterfaceStyle == .dark ? dark : light)
        }
    }

    /// Window background.
    static let paper = pair(0xEDEAE3, 0x1F1E1C)
    /// A sheet lying on the paper.
    static let card = pair(0xF6F4EE, 0x282725)
    static let hairline = pair(0xD3CEC2, 0x3A3834)

    static let ink = pair(0x1D1C1A, 0xF1EEE7)
    static let inkSoft = pair(0x6A675F, 0xA7A39A)
    static let inkFaint = pair(0x8E8A80, 0x7C7971)

    // Marks.
    static let prussian = pair(0x2B4C7E, 0x6E8FC2)
    static let verdigris = pair(0x3C8A78, 0x58A792)
    static let vermilion = pair(0xC0432B, 0xD6634C)
    static let ochre = pair(0xB3842B, 0xC89B48)
    static let madder = pair(0x8E3B4C, 0xB5607A)

    static func caps(_ set: Options.Keycaps) -> CapSet {
        switch set {
        case .bone:
            return CapSet(alpha: CapInk(0xE9E4D8, 0xC4BDAD, 0x2A2925, 0x7A7468),
                          modifier: CapInk(0x8E9088, 0x6E7069, 0x1E1F1C, 0x45463F),
                          case: UIColor(hex: 0x2E2F31), plate: UIColor(hex: 0x1C1D1F), ring: UIColor(hex: 0xF4F0E6))
        case .graphite:
            return CapSet(alpha: CapInk(0x3C3D40, 0x28292B, 0xE6E2D8, 0x9C9991),
                          modifier: CapInk(0x2B2C2E, 0x1C1D1E, 0xE6E2D8, 0x8F8C85),
                          case: UIColor(hex: 0x161718), plate: UIColor(hex: 0x0C0C0D), ring: UIColor(hex: 0xE6E2D8))
        case .porcelain:
            return CapSet(alpha: CapInk(0xF3F2EE, 0xCFCDC6, 0x55565A, 0x8E8F92),
                          modifier: CapInk(0xD6D6D2, 0xAEAEA9, 0x55565A, 0x7C7D80),
                          case: UIColor(hex: 0xC6C8CA), plate: UIColor(hex: 0x6C6F73), ring: UIColor(hex: 0x26272A))
        case .olive:
            return CapSet(alpha: CapInk(0xD9D0BA, 0xB3A88E, 0x2E2B24, 0x7A715F),
                          modifier: CapInk(0x5F6751, 0x464D3B, 0xECE8DC, 0xB7BAA8),
                          case: UIColor(hex: 0x33362F), plate: UIColor(hex: 0x1E201B), ring: UIColor(hex: 0xF2EEE2))
        case .indigo:
            return CapSet(alpha: CapInk(0xEDEAE3, 0xC9C4B8, 0x23262D, 0x737680),
                          modifier: CapInk(0x2C4064, 0x1D2B46, 0xE9E7E1, 0xA7B0C2),
                          case: UIColor(hex: 0x20242C), plate: UIColor(hex: 0x111318), ring: UIColor(hex: 0xF2EFE8))
        }
    }
}

/// The colours of one kind of cap in a set: the top it is touched on, the
/// skirt round its sides, and the inks of its main and its smaller legends.
struct CapInk {
    let top: UIColor
    let skirt: UIColor
    let text: UIColor
    let text2: UIColor

    init(_ top: UInt32, _ skirt: UInt32, _ text: UInt32, _ text2: UInt32) {
        self.top = UIColor(hex: top)
        self.skirt = UIColor(hex: skirt)
        self.text = UIColor(hex: text)
        self.text2 = UIColor(hex: text2)
    }

    /// A light top: its highlight is stronger and its marks take the dark ink.
    var isLight: Bool { top.luminance > 0.5 }
}

/// A keycap set: the letter caps, the working caps, the case and the plate
/// under them, and the ring drawn on the plate round a selected key.
struct CapSet {
    let alpha: CapInk
    let modifier: CapInk
    let `case`: UIColor
    let plate: UIColor
    let ring: UIColor
}

extension UIColor {
    convenience init(hex: UInt32) {
        self.init(red: CGFloat((hex >> 16) & 0xFF) / 255,
                  green: CGFloat((hex >> 8) & 0xFF) / 255,
                  blue: CGFloat(hex & 0xFF) / 255,
                  alpha: 1)
    }

    private var rgba: (CGFloat, CGFloat, CGFloat, CGFloat) {
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        getRed(&r, green: &g, blue: &b, alpha: &a)
        return (r, g, b, a)
    }

    /// This colour moved `amount` of the way towards `other`.
    func mix(_ other: UIColor, _ amount: CGFloat) -> UIColor {
        let (r0, g0, b0, a0) = rgba
        let (r1, g1, b1, a1) = other.rgba
        return UIColor(red: r0 + (r1 - r0) * amount, green: g0 + (g1 - g0) * amount,
                       blue: b0 + (b1 - b0) * amount, alpha: a0 + (a1 - a0) * amount)
    }

    var luminance: CGFloat {
        let (r, g, b, _) = rgba
        return 0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}
