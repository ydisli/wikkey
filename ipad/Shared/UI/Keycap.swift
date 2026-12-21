// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// How a keycap is drawn, the same way the desktop app draws it: a skirt, the
// footprint seen from slightly above and in front, and a top face inset from
// it, a little at the back, more at the sides and most at the front, so the
// front of the skirt shows. Touch keys are wider and flatter than desktop
// keys, so every inset follows the cap's height. Lengths snap to whole device
// pixels so the edges stay crisp on 2x and 3x screens.

import UIKit

enum Keycap {
    /// Rounds a length to whole device pixels, never below one.
    static func snap(_ value: CGFloat, _ scale: CGFloat) -> CGFloat {
        max((value * scale).rounded() / scale, 1 / scale)
    }

    static func snap(_ rect: CGRect, _ scale: CGFloat) -> CGRect {
        let x0 = (rect.minX * scale).rounded() / scale
        let y0 = (rect.minY * scale).rounded() / scale
        let x1 = (rect.maxX * scale).rounded() / scale
        let y1 = (rect.maxY * scale).rounded() / scale
        return CGRect(x: x0, y: y0, width: x1 - x0, height: y1 - y0)
    }

    /// The top face a cap in `cap` will have, without drawing it.
    static func face(of cap: CGRect, pressed: Bool, scale: CGFloat) -> CGRect {
        let h = cap.height
        let px = 1 / scale
        let side = snap(min(h * 0.075, cap.width * 0.1), scale)
        let back = snap(h * 0.04, scale)
        let front = max(snap(h * 0.115, scale), px * 2)
        let dip = pressed ? min(snap(h * 0.05, scale), front - px) : 0
        return CGRect(x: cap.minX + side, y: cap.minY + back + dip,
                      width: cap.width - side * 2, height: h - back - front)
    }

    /// Draws a cap's body and returns its top face, where the legend goes.
    /// A pressed cap sits lower on its skirt and its top darkens.
    @discardableResult
    static func body(_ rect: CGRect, radius: CGFloat, ink: CapInk, plate: UIColor,
                     pressed: Bool = false, scale: CGFloat) -> CGRect {
        guard let context = UIGraphicsGetCurrentContext() else { return rect }
        let px = 1 / scale
        let cap = snap(rect, scale)
        let skirtRadius = min(radius, cap.height * 0.16, cap.width / 3)
        let skirt = UIBezierPath(roundedRect: cap, cornerRadius: skirtRadius)
        let top = pressed ? ink.top.mix(ink.skirt, 0.35) : ink.top

        // The thin dark line where the skirt meets the plate: only its lowest
        // rows show, below the skirt.
        context.saveGState()
        context.clip(to: CGRect(x: cap.minX, y: cap.maxY - skirtRadius, width: cap.width, height: skirtRadius + px * 2))
        plate.mix(.black, 0.55).setFill()
        UIBezierPath(roundedRect: cap.offsetBy(dx: 0, dy: px), cornerRadius: skirtRadius).fill()
        context.restoreGState()

        // The skirt: the sides catch a little more light than the front.
        gradient(skirt, from: ink.skirt.mix(ink.top, 0.38), to: ink.skirt, y0: cap.minY, y1: cap.maxY, context)

        let face = face(of: cap, pressed: pressed, scale: scale)
        let faceRadius = max(skirtRadius * 0.85, px)
        let facePath = UIBezierPath(roundedRect: face, cornerRadius: faceRadius)
        // A one-pixel highlight along the top edge, then the face, shaded as if dished.
        context.saveGState()
        context.clip(to: CGRect(x: face.minX, y: face.minY, width: face.width, height: faceRadius + px * 2))
        top.mix(.white, ink.isLight ? 0.55 : 0.16).setFill()
        facePath.fill()
        context.restoreGState()
        let lower = UIBezierPath(roundedRect: CGRect(x: face.minX, y: face.minY + px, width: face.width, height: face.height - px),
                                 cornerRadius: faceRadius)
        gradient(lower, from: top.mix(.white, 0.045), to: top.mix(.black, 0.035), y0: face.minY, y1: face.maxY, context)
        return face
    }

    /// A pulled cap: the plate, the switch housing and the cross of its stem.
    static func socket(_ rect: CGRect, radius: CGFloat, plate: UIColor, scale: CGFloat) {
        let cap = snap(rect, scale)
        plate.setFill()
        UIBezierPath(roundedRect: cap, cornerRadius: radius).fill()
        let size = snap(min(cap.height * 0.6, cap.width * 0.62), scale)
        guard size >= 4 else { return }
        let housing = snap(CGRect(x: cap.midX - size / 2, y: cap.midY - size / 2, width: size, height: size), scale)
        plate.mix(.white, 0.16).setFill()
        UIBezierPath(roundedRect: housing, cornerRadius: size * 0.12).fill()
        plate.mix(.white, 0.07).setFill()
        UIBezierPath(roundedRect: housing.insetBy(dx: snap(size * 0.08, scale), dy: snap(size * 0.08, scale)),
                     cornerRadius: size * 0.09).fill()
        let arm = size * 0.19
        let thick = snap(max(cap.height * 0.05, 1.2), scale)
        let centre = CGPoint(x: housing.midX, y: housing.midY)
        Keycap.stem.setFill()
        UIBezierPath(roundedRect: snap(CGRect(x: centre.x - arm, y: centre.y - thick / 2, width: arm * 2, height: thick), scale),
                     cornerRadius: thick * 0.3).fill()
        UIBezierPath(roundedRect: snap(CGRect(x: centre.x - thick / 2, y: centre.y - arm, width: thick, height: arm * 2), scale),
                     cornerRadius: thick * 0.3).fill()
    }

    /// The ring round a selected cap, drawn on the plate before the cap itself:
    /// a gap of the colour under it, then the ring.
    static func ring(_ rect: CGRect, radius: CGFloat, ring: UIColor, under: UIColor, scale: CGFloat) {
        let cap = snap(rect, scale)
        let gap = snap(1, scale)
        let width = snap(2, scale)
        ring.setFill()
        UIBezierPath(roundedRect: cap.insetBy(dx: -(gap + width), dy: -(gap + width)), cornerRadius: radius + gap + width).fill()
        under.setFill()
        UIBezierPath(roundedRect: cap.insetBy(dx: -gap, dy: -gap), cornerRadius: radius + gap).fill()
    }

    /// The stem of a switch: the red of a common linear switch.
    static let stem = UIColor(hex: 0xC0432B)

    /// The small mark for caps lock, in Prussian blue dark enough for a light
    /// cap or light enough for a dark one.
    static func lockMark(on ink: CapInk) -> UIColor {
        UIColor(hex: ink.isLight ? 0x2B4C7E : 0x8FAAD6)
    }

    private static func gradient(_ path: UIBezierPath, from start: UIColor, to end: UIColor,
                                 y0: CGFloat, y1: CGFloat, _ context: CGContext) {
        context.saveGState()
        path.addClip()
        if let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB),
                                     colors: [start.cgColor, end.cgColor] as CFArray, locations: [0, 1]) {
            context.drawLinearGradient(gradient, start: CGPoint(x: 0, y: y0), end: CGPoint(x: 0, y: y1),
                                       options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        }
        context.restoreGState()
    }
}

/// A small picture of a keycap set: two caps, a letter and a working key, on
/// the set's plate. Shown beside each set in the options.
final class KeycapSwatchView: UIView {
    var keycaps = Options.Keycaps.bone {
        didSet { if keycaps != oldValue { setNeedsDisplay() } }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        contentMode = .redraw
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("KeycapSwatchView is made in code")
    }

    override func draw(_ rect: CGRect) {
        let set = Palette.caps(keycaps)
        let scale = max(traitCollection.displayScale, 1)
        let plate = bounds
        set.plate.setFill()
        UIBezierPath(roundedRect: plate, cornerRadius: min(7, plate.height * 0.2)).fill()
        let pad = max(3, plate.height * 0.14)
        let height = plate.height - pad * 2
        let gap = max(2, height * 0.1)
        let modifierWidth = (plate.width - pad * 2 - gap) * 0.58
        let first = CGRect(x: plate.minX + pad, y: plate.minY + pad, width: plate.width - pad * 2 - gap - modifierWidth, height: height)
        let second = CGRect(x: first.maxX + gap, y: first.minY, width: modifierWidth, height: height)
        let radius = max(2, height * 0.14)
        let face = Keycap.body(first, radius: radius, ink: set.alpha, plate: set.plate, scale: scale)
        Keycap.body(second, radius: radius, ink: set.modifier, plate: set.plate, scale: scale)
        let font = UIFont.systemFont(ofSize: max(8, face.height * 0.55), weight: .regular)
        let text = NSAttributedString(string: "A", attributes: [.font: font, .foregroundColor: set.alpha.text])
        let size = text.size()
        text.draw(at: CGPoint(x: ((face.midX - size.width / 2) * scale).rounded() / scale,
                              y: ((face.midY - size.height / 2) * scale).rounded() / scale))
    }
}
