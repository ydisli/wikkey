// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Draws the app icon: one beige keycap on paper. Run on a Mac with
//   swift Tools/make-icon.swift App/Assets.xcassets/AppIcon.appiconset/icon-1024.png

import AppKit

let side = 1024
let output = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "icon-1024.png"

func color(_ hex: UInt32) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
}

let space = CGColorSpace(name: CGColorSpace.sRGB)!
let context = CGContext(data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0,
                        space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
context.setFillColor(color(0xEDEAE3))
context.fill(CGRect(x: 0, y: 0, width: side, height: side))

// The socket the cap sits in, then the cap with its darker lower edge.
let cap = CGRect(x: 232, y: 250, width: 560, height: 560)
context.setFillColor(color(0xD3CEC2))
context.addPath(CGPath(roundedRect: cap.insetBy(dx: -26, dy: -26).offsetBy(dx: 0, dy: -8), cornerWidth: 116, cornerHeight: 116, transform: nil))
context.fillPath()
context.setFillColor(color(0xB3AD9E))
context.addPath(CGPath(roundedRect: cap.offsetBy(dx: 0, dy: -30), cornerWidth: 96, cornerHeight: 96, transform: nil))
context.fillPath()
context.setFillColor(color(0xE4DFD3))
context.addPath(CGPath(roundedRect: cap, cornerWidth: 96, cornerHeight: 96, transform: nil))
context.fillPath()

let font = NSFont.systemFont(ofSize: 330, weight: .regular)
let legend = NSAttributedString(string: "W", attributes: [
    .font: font, .foregroundColor: NSColor(cgColor: color(0x1D1C1A))!
])
let line = CTLineCreateWithAttributedString(legend)
let bounds = CTLineGetBoundsWithOptions(line, .useGlyphPathBounds)
context.textPosition = CGPoint(x: cap.midX - bounds.midX, y: cap.midY - bounds.midY)
CTLineDraw(line, context)

// The small Prussian blue mark, as on a key with a second function.
context.setFillColor(color(0x2B4C7E))
context.fillEllipse(in: CGRect(x: cap.maxX - 112, y: cap.maxY - 112, width: 44, height: 44))

let image = context.makeImage()!
let destination = CGImageDestinationCreateWithURL(URL(fileURLWithPath: output) as CFURL, "public.png" as CFString, 1, nil)!
CGImageDestinationAddImage(destination, image, nil)
guard CGImageDestinationFinalize(destination) else { fatalError("could not write \(output)") }
