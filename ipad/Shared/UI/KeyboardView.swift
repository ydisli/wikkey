// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// Draws a board and turns touches into key presses. The keyboard extension
// types with it; the app uses the same view for its previews and its editor,
// so what is edited is what is typed on.

import UIKit

protocol KeyboardViewDelegate: AnyObject {
    /// A finger came down on a working key; the place for the click sound.
    func keyboardViewDidTouchKey(_ view: KeyboardView)
    /// A key was pressed as itself: shift, space, return, backspace and so on.
    func keyboardView(_ view: KeyboardView, press key: BoardKey)
    /// Text was chosen: a key's output, a held alternate or a swiped symbol.
    func keyboardView(_ view: KeyboardView, type text: String)
    func keyboardViewDeleteWord(_ view: KeyboardView)
    func keyboardView(_ view: KeyboardView, moveCursor steps: Int)
    /// The spare strip of a one-handed keyboard was tapped.
    func keyboardViewFlipSide(_ view: KeyboardView)
}

final class KeyboardView: UIView {
    enum Interaction {
        case typing, selecting, none
    }

    let engine: TypingEngine
    weak var delegate: KeyboardViewDelegate?
    var interaction = Interaction.typing
    var environment = KeyboardEnvironment() {
        didSet { if environment != oldValue { reload() } }
    }
    /// Overrides the one-handed side from the options; the strip's tap sets it.
    var oneHandedSide: Options.OneHanded? {
        didSet { if oneHandedSide != oldValue { reload() } }
    }
    /// In the editor: called with the key that was tapped.
    var onSelect: ((KeySource) -> Void)?
    var selected: KeySource? {
        didSet { if selected != oldValue { setNeedsDisplay() } }
    }
    /// Sits over the globe key. The keyboard wires it to the system's list of
    /// keyboards, which wants a real control and its touch events.
    let globeControl = UIControl()

    private(set) var layout = BoardLayout()
    private let popups = PopupView()
    private var tracks: [ObjectIdentifier: Track] = [:]
    private var pressed: [Int: Int] = [:]
    private var globeIsDown = false
    private var keyElements: [UIAccessibilityElement] = []

    init(engine: TypingEngine) {
        self.engine = engine
        super.init(frame: .zero)
        backgroundColor = Palette.paper
        isMultipleTouchEnabled = true
        contentMode = .redraw
        popups.isUserInteractionEnabled = false
        popups.backgroundColor = .clear
        popups.isOpaque = false
        addSubview(globeControl)
        addSubview(popups)
        globeControl.addTarget(self, action: #selector(globeDown), for: .touchDown)
        globeControl.addTarget(self, action: #selector(globeUp), for: [.touchUpInside, .touchUpOutside, .touchCancel])
        globeControl.isAccessibilityElement = true
        globeControl.accessibilityLabel = "Next keyboard"
        globeControl.accessibilityTraits = .keyboardKey
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (view: KeyboardView, _: UITraitCollection) in
            view.setNeedsDisplay()
            view.popups.setNeedsDisplay()
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("KeyboardView is made in code")
    }

    /// Call after the board, the options or the environment changed.
    func reload() {
        cancelTouches()
        rebuild()
        setNeedsDisplay()
    }

    /// Call after the engine's layer or shift state changed.
    func refresh() {
        setNeedsDisplay()
        updateAccessibility()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        popups.frame = bounds
        if layout.size != bounds.size {
            cancelTouches()
            rebuild()
            setNeedsDisplay()
        }
    }

    private func rebuild() {
        layout = BoardLayout.make(board: engine.board, size: bounds.size, options: engine.options,
                                  env: environment, oneHanded: oneHandedSide)
        pressed.removeAll()
        if interaction == .typing, let globe = layout.keys.first(where: { $0.key.role == .globe }) {
            globeControl.frame = globe.slot
            globeControl.isHidden = false
        } else {
            globeControl.isHidden = true
        }
        updateAccessibility()
    }

    // MARK: Drawing

    private var legendScale: CGFloat { CGFloat(engine.options.legend) }

    override func draw(_ rect: CGRect) {
        for (index, placed) in layout.keys.enumerated() where placed.slot.insetBy(dx: -2, dy: -2).intersects(rect) {
            let down = pressed[index] != nil || (placed.key.role == .globe && globeIsDown)
            draw(placed, down: down)
        }
        if let handle = layout.handle {
            let name = layout.handleOnLeft ? "chevron.left" : "chevron.right"
            drawSymbol(name, size: 17, color: Palette.inkSoft, centredIn: handle)
        }
    }

    private func draw(_ placed: PlacedKey, down: Bool) {
        let key = placed.key
        let radius = layout.metrics.radius
        let scale = max(traitCollection.displayScale, 1)
        var cap = placed.cap
        cap.origin.x = (cap.origin.x * scale).rounded() / scale
        cap.origin.y = (cap.origin.y * scale).rounded() / scale
        cap.size.width = (cap.size.width * scale).rounded() / scale
        cap.size.height = (cap.size.height * scale).rounded() / scale

        if engine.board.isEmpty(key, layer: engine.shownLayer) {
            drawSocket(cap, radius: radius)
            if selected == placed.source { drawSelection(cap, radius: radius) }
            return
        }

        let alpha = key.role == .character || key.role == .space || key.role == .snippet
        let shiftIsOn = key.role == .shift && engine.base == Layer.letters && engine.shift != .off
        let light = alpha != down || (shiftIsOn && !down)
        if down {
            // A pressed cap sinks onto its edge.
            cap.origin.y += 1
        } else {
            (light ? Palette.alphaEdge : Palette.modifierEdge).setFill()
            UIBezierPath(roundedRect: cap.offsetBy(dx: 0, dy: 1), cornerRadius: radius).fill()
        }
        (light ? Palette.alphaCap : Palette.modifierCap).setFill()
        UIBezierPath(roundedRect: cap, cornerRadius: radius).fill()

        let large = layout.metrics.large
        // Short caps (miniatures, the editor beside the inspector) shrink
        // every legend by the same amount.
        let fit = min(1, cap.height / 38)
        var legendArea = cap
        if key.role == .character, engine.options.swipeHints, let hint = engine.swipe(key), hint.count <= 2 {
            let font = UIFont.systemFont(ofSize: (large ? 12.5 : 10) * max(fit, 0.8) * legendScale)
            let text = NSAttributedString(string: hint, attributes: [.font: font, .foregroundColor: Palette.inkSoft])
            let size = text.size()
            // The hint sits in the corner and the letter a little lower, so the hint
            // stays clear of the accents on letters such as ö and ğ.
            text.draw(at: CGPoint(x: cap.maxX - size.width - (large ? 5 : 3), y: cap.minY + (large ? 2 : 1)))
            legendArea = cap.offsetBy(dx: 0, dy: large ? 6 : 4)
        }

        switch engine.legend(key) {
        case .blank:
            break
        case .text(let text):
            let single = key.role == .character && text.count == 1
            var size: CGFloat
            var color = Palette.ink
            if single {
                size = (large ? 27 : 23) * fit
            } else if key.role == .space {
                size = (large ? 15 : 13) * fit
                color = Palette.inkSoft
                // A split space bar carries its label once, on the wider half,
                // and a bar too short for the label stays bare.
                let other = layout.keys.contains {
                    $0.source == placed.source
                        && ($0.cap.width > placed.cap.width + 0.5
                            || (abs($0.cap.width - placed.cap.width) <= 0.5 && $0.cap.minX < placed.cap.minX))
                }
                if other || !fits(text, size: max(size * legendScale * 0.75, 9), in: legendArea) { break }
            } else {
                size = (large ? 19 : 16) * fit
            }
            drawText(text, size: size * legendScale, color: color, in: legendArea)
        case .symbol(let symbol):
            let name = KeyboardView.symbolName(symbol, down: down)
            drawSymbol(name, size: (large ? 21 : 18) * fit * legendScale, color: Palette.ink, centredIn: cap)
            if symbol == .capsLock {
                Palette.prussian.setFill()
                let dot = CGRect(x: cap.maxX - 9, y: cap.minY + 5, width: 4, height: 4)
                UIBezierPath(ovalIn: dot).fill()
            }
        }
        if selected == placed.source { drawSelection(cap, radius: radius) }
    }

    /// A disabled key: the empty socket a keycap would sit in. A sunk floor
    /// with a darker rim, deepest along the top, and the round hole for the
    /// switch stem; no cap and no legend.
    private func drawSocket(_ cap: CGRect, radius: CGFloat) {
        guard let context = UIGraphicsGetCurrentContext() else { return }
        let path = UIBezierPath(roundedRect: cap, cornerRadius: radius)
        context.saveGState()
        path.addClip()
        Palette.socketLine.setFill()
        context.fill(cap)
        let depth = max(2, min(cap.height * 0.07, 4))
        Palette.socket.setFill()
        UIBezierPath(roundedRect: CGRect(x: cap.minX + 1, y: cap.minY + depth, width: cap.width - 2, height: cap.height - depth - 1),
                     cornerRadius: max(radius - 1, 1)).fill()
        context.restoreGState()
        let hole = min(cap.width, cap.height) * 0.2
        if hole >= 3 {
            Palette.socketLine.setStroke()
            let ring = UIBezierPath(ovalIn: CGRect(x: cap.midX - hole / 2, y: cap.midY - hole / 2 + depth / 2, width: hole, height: hole))
            ring.lineWidth = 1
            ring.stroke()
        }
    }

    private func drawSelection(_ cap: CGRect, radius: CGFloat) {
        Palette.prussian.setStroke()
        let ring = UIBezierPath(roundedRect: cap.insetBy(dx: -1.5, dy: -1.5), cornerRadius: radius + 1.5)
        ring.lineWidth = 2
        ring.stroke()
    }

    private func fits(_ text: String, size: CGFloat, in area: CGRect) -> Bool {
        let font = UIFont.systemFont(ofSize: size, weight: .regular)
        return NSAttributedString(string: text, attributes: [.font: font]).size().width <= area.width - 6
    }

    private func drawText(_ text: String, size: CGFloat, color: UIColor, in area: CGRect) {
        var font = UIFont.systemFont(ofSize: size, weight: .regular)
        var attributed = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
        var measured = attributed.size()
        let room = area.width - 6
        if measured.width > room, room > 0 {
            font = UIFont.systemFont(ofSize: max(size * room / measured.width, 8), weight: .regular)
            attributed = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
            measured = attributed.size()
        }
        attributed.draw(at: CGPoint(x: area.midX - measured.width / 2, y: area.midY - measured.height / 2))
    }

    private func drawSymbol(_ name: String, size: CGFloat, color: UIColor, centredIn area: CGRect) {
        let configuration = UIImage.SymbolConfiguration(pointSize: size, weight: .regular)
        guard let image = UIImage(systemName: name, withConfiguration: configuration)?
            .withTintColor(color.resolvedColor(with: traitCollection), renderingMode: .alwaysOriginal) else { return }
        image.draw(at: CGPoint(x: area.midX - image.size.width / 2, y: area.midY - image.size.height / 2))
    }

    static func symbolName(_ symbol: KeySymbol, down: Bool = false) -> String {
        switch symbol {
        case .shift: return "shift"
        case .shiftOn: return "shift.fill"
        case .capsLock: return "capslock.fill"
        case .backspace: return down ? "delete.left.fill" : "delete.left"
        case .enter: return "return"
        case .globe: return "globe"
        case .board: return "keyboard"
        case .tab: return "arrow.right.to.line"
        case .left: return "arrow.left"
        case .right: return "arrow.right"
        case .up: return "arrow.up"
        case .down: return "arrow.down"
        case .wordLeft: return "arrow.left.to.line"
        case .wordRight: return "arrow.right.to.line"
        case .dismiss: return "keyboard.chevron.compact.down"
        }
    }

    // MARK: Touches

    private final class Track {
        enum Mode {
            case plain, choosing, swiping, cursor, deletingWords, done
        }

        var index: Int
        let start: CGPoint
        var mode = Mode.plain
        var holdTimer: Timer?
        var repeatTimer: Timer?
        var anchorX: CGFloat = 0
        var choices: [String] = []
        var choice = 0
        var choiceFrames: [CGRect] = []

        init(index: Int, start: CGPoint) {
            self.index = index
            self.start = start
        }

        func stopTimers() {
            holdTimer?.invalidate()
            holdTimer = nil
            repeatTimer?.invalidate()
            repeatTimer = nil
        }
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard interaction != .none else { return }
        for touch in touches {
            let point = touch.location(in: self)
            if interaction == .selecting {
                if let index = layout.index(at: point) { onSelect?(layout.keys[index].source) }
                continue
            }
            if let handle = layout.handle, handle.contains(point) {
                delegate?.keyboardViewFlipSide(self)
                continue
            }
            guard let index = layout.index(at: point) else { continue }
            // A second finger commits the first: two thumbs overlap when typing fast.
            for (id, other) in tracks where other.mode == .plain {
                switch layout.keys[other.index].key.role {
                case .character, .space, .snippet, .tab: finish(id, commit: true)
                default: break
                }
            }
            let track = Track(index: index, start: point)
            let id = ObjectIdentifier(touch)
            tracks[id] = track
            begin(track, id: id)
        }
    }

    private func begin(_ track: Track, id: ObjectIdentifier) {
        let key = layout.keys[track.index].key
        guard !engine.board.isEmpty(key, layer: engine.shownLayer) else {
            track.mode = .done
            return
        }
        setPressed(track.index, true)
        delegate?.keyboardViewDidTouchKey(self)
        switch key.role {
        case .shift, .layer:
            track.mode = .done
            delegate?.keyboardView(self, press: key)
        case .character:
            showPreview(for: track, id: id)
            startHoldTimer(track, id: id)
        default:
            guard TypingEngine.repeats(key.role) else { break }
            delegate?.keyboardView(self, press: key)
            guard engine.options.keyRepeat else { break }
            let interval = 1 / max(engine.options.repeatsPerSecond, 1)
            track.repeatTimer = scheduled(after: engine.options.repeatDelay) { [weak self, weak track] in
                guard let self, let track, track.mode == .plain else { return }
                self.delegate?.keyboardView(self, press: key)
                track.repeatTimer = self.scheduled(after: interval, repeats: true) { [weak self, weak track] in
                    guard let self, let track, track.mode == .plain else { return }
                    self.delegate?.keyboardView(self, press: key)
                }
            }
        }
    }

    private func scheduled(after interval: TimeInterval, repeats: Bool = false, _ block: @escaping () -> Void) -> Timer {
        let timer = Timer(timeInterval: interval, repeats: repeats) { _ in block() }
        RunLoop.main.add(timer, forMode: .common)
        return timer
    }

    private func startHoldTimer(_ track: Track, id: ObjectIdentifier) {
        track.holdTimer?.invalidate()
        track.holdTimer = nil
        let key = layout.keys[track.index].key
        guard !engine.alternates(key).isEmpty else { return }
        track.holdTimer = scheduled(after: engine.options.holdDelay) { [weak self, weak track] in
            guard let self, let track, track.mode == .plain, track.index < self.layout.keys.count else { return }
            let placed = self.layout.keys[track.index]
            let alternates = self.engine.alternates(placed.key)
            guard !alternates.isEmpty, let base = self.engine.output(placed.key) else { return }
            track.choices = [base] + alternates
            track.choice = 0
            track.mode = .choosing
            let (frames, container) = self.choiceFrames(count: track.choices.count, above: placed.cap)
            track.choiceFrames = frames
            self.popups.previews[id] = nil
            self.popups.choices = PopupView.Choices(items: track.choices, selected: 0, frames: frames, container: container)
        }
    }

    /// Cells for a held key's choices: in a row above the key, growing towards
    /// the middle of the keyboard, in more rows when one is not enough.
    private func choiceFrames(count: Int, above cap: CGRect) -> ([CGRect], CGRect) {
        let cellWidth = max(cap.width, layout.metrics.large ? 52 : 36)
        let cellHeight = max(cap.height, 40)
        let inset: CGFloat = 4
        let perRow = max(1, min(count, Int((bounds.width - 2 * inset - 4) / cellWidth)))
        let rowCount = Int((Double(count) / Double(perRow)).rounded(.up))
        let width = CGFloat(perRow) * cellWidth + 2 * inset
        let height = CGFloat(rowCount) * cellHeight + 2 * inset
        let growsRight = cap.midX < bounds.midX
        var x = growsRight ? cap.midX - cellWidth / 2 - inset : cap.midX + cellWidth / 2 + inset - width
        x = min(max(x, 2), bounds.width - width - 2)
        let y = max(cap.minY - height - 4, 1)
        let container = CGRect(x: x, y: y, width: width, height: height)
        var frames: [CGRect] = []
        for index in 0..<count {
            let row = index / perRow
            let column = growsRight ? index % perRow : perRow - 1 - index % perRow
            frames.append(CGRect(x: container.minX + inset + CGFloat(column) * cellWidth,
                                 y: container.maxY - inset - CGFloat(row + 1) * cellHeight,
                                 width: cellWidth, height: cellHeight))
        }
        return (frames, container)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            let id = ObjectIdentifier(touch)
            guard let track = tracks[id], track.index < layout.keys.count else { continue }
            let point = touch.location(in: self)
            let placed = layout.keys[track.index]
            let key = placed.key
            let dx = point.x - track.start.x
            let dy = point.y - track.start.y
            let swipeDistance = max(16, placed.cap.height * 0.4)

            switch track.mode {
            case .done:
                break
            case .choosing:
                // The finger usually rests on the key, below the choices: its x picks
                // within the bottom row, and moving up reaches the rows above.
                let floor = track.choiceFrames.map { $0.maxY }.max() ?? 0
                var best = track.choice
                var bestDistance = CGFloat.greatestFiniteMagnitude
                for (index, frame) in track.choiceFrames.enumerated() {
                    var distance = abs(point.x - frame.midX)
                    if point.y < frame.minY {
                        distance += frame.minY - point.y
                    } else if point.y > frame.maxY, frame.maxY < floor {
                        distance += point.y - frame.maxY
                    }
                    if distance < bestDistance {
                        bestDistance = distance
                        best = index
                    }
                }
                if best != track.choice {
                    track.choice = best
                    popups.choices?.selected = best
                }
            case .cursor:
                let step: CGFloat = layout.metrics.large ? 12 : 9
                let steps = Int((point.x - track.anchorX) / step)
                if steps != 0 {
                    track.anchorX += CGFloat(steps) * step
                    delegate?.keyboardView(self, moveCursor: steps)
                }
            case .deletingWords:
                let step: CGFloat = layout.metrics.large ? 44 : 34
                while point.x < track.anchorX - step {
                    track.anchorX -= step
                    delegate?.keyboardViewDeleteWord(self)
                }
                if point.x > track.anchorX { track.anchorX = point.x }
            case .swiping:
                if dy < swipeDistance * 0.5 {
                    track.mode = .plain
                    showPreview(for: track, id: id)
                }
            case .plain:
                switch key.role {
                case .space:
                    if engine.options.spaceCursor, abs(dx) > 14 {
                        track.mode = .cursor
                        track.anchorX = point.x
                    }
                case .backspace:
                    if engine.options.backspaceWordSwipe, dx < -22, abs(dy) < 30 {
                        track.stopTimers()
                        track.mode = .deletingWords
                        track.anchorX = point.x
                        delegate?.keyboardViewDeleteWord(self)
                    }
                case .character:
                    let swipe = engine.swipe(key)
                    if let swipe, dy > swipeDistance, abs(dx) < dy {
                        track.stopTimers()
                        track.mode = .swiping
                        showPreview(for: track, id: id, text: swipe)
                    } else if !(swipe != nil && dy > 0 && abs(dx) < dy),
                              !placed.slot.insetBy(dx: -6, dy: -6).contains(point),
                              let next = layout.index(at: point), next != track.index,
                              layout.keys[next].key.role == .character,
                              !engine.board.isEmpty(layout.keys[next].key, layer: engine.shownLayer) {
                        // Sliding off a key onto its neighbour picks the neighbour.
                        setPressed(track.index, false)
                        track.index = next
                        setPressed(next, true)
                        showPreview(for: track, id: id)
                        startHoldTimer(track, id: id)
                    }
                default:
                    break
                }
            }
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches { finish(ObjectIdentifier(touch), commit: true) }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches { finish(ObjectIdentifier(touch), commit: false) }
    }

    private func finish(_ id: ObjectIdentifier, commit: Bool) {
        guard let track = tracks.removeValue(forKey: id) else { return }
        track.stopTimers()
        setPressed(track.index, false)
        popups.previews[id] = nil
        if track.mode == .choosing { popups.choices = nil }
        guard commit, track.index < layout.keys.count else { return }
        let key = layout.keys[track.index].key
        switch track.mode {
        case .plain:
            switch key.role {
            case .character, .space, .return, .tab, .snippet, .dismiss, .board:
                delegate?.keyboardView(self, press: key)
            default:
                break
            }
        case .choosing:
            if track.choices.indices.contains(track.choice) {
                delegate?.keyboardView(self, type: track.choices[track.choice])
            }
        case .swiping:
            if let text = engine.swipe(key) { delegate?.keyboardView(self, type: text) }
        case .cursor, .deletingWords, .done:
            break
        }
    }

    private func cancelTouches() {
        for id in Array(tracks.keys) { finish(id, commit: false) }
        popups.previews.removeAll()
        popups.choices = nil
    }

    private func setPressed(_ index: Int, _ down: Bool) {
        guard index < layout.keys.count else { return }
        if down {
            pressed[index, default: 0] += 1
        } else if let count = pressed[index] {
            pressed[index] = count > 1 ? count - 1 : nil
        }
        setNeedsDisplay(layout.keys[index].slot.insetBy(dx: -2, dy: -2))
    }

    private func showPreview(for track: Track, id: ObjectIdentifier, text: String? = nil) {
        guard engine.options.preview, track.index < layout.keys.count else {
            popups.previews[id] = nil
            return
        }
        let placed = layout.keys[track.index]
        guard let shown = text ?? engine.output(placed.key) else {
            popups.previews[id] = nil
            return
        }
        popups.previews[id] = PopupView.Preview(text: shown, cap: placed.cap)
    }

    @objc private func globeDown() {
        globeIsDown = true
        delegate?.keyboardViewDidTouchKey(self)
        setNeedsDisplay()
    }

    @objc private func globeUp() {
        globeIsDown = false
        setNeedsDisplay()
    }

    // MARK: Accessibility

    private final class KeyElement: UIAccessibilityElement {
        var activate: (() -> Void)?

        override func accessibilityActivate() -> Bool {
            guard let activate else { return false }
            activate()
            return true
        }
    }

    private func updateAccessibility() {
        guard interaction == .typing else {
            accessibilityElements = nil
            return
        }
        var elements: [Any] = []
        for placed in layout.keys {
            let key = placed.key
            if key.role == .globe {
                elements.append(globeControl)
                continue
            }
            guard !engine.board.isEmpty(key, layer: engine.shownLayer) else { continue }
            let element = KeyElement(accessibilityContainer: self)
            element.accessibilityFrameInContainerSpace = placed.cap
            element.accessibilityTraits = .keyboardKey
            element.accessibilityLabel = KeyboardView.spokenName(key, legend: engine.legend(key))
            element.activate = { [weak self] in
                guard let self else { return }
                self.delegate?.keyboardView(self, press: key)
            }
            elements.append(element)
        }
        accessibilityElements = elements
    }

    static func spokenName(_ key: BoardKey, legend: Legend) -> String {
        switch key.role {
        case .character, .snippet, .layer:
            if case .text(let text) = legend { return text }
            return ""
        case .shift:
            if case .text(let text) = legend { return text }
            return legend == .symbol(.capsLock) ? "Caps lock" : "Shift"
        case .backspace: return "Delete"
        case .return: return "Return"
        case .space: return "Space"
        case .globe: return "Next keyboard"
        case .board: return "Next board"
        case .tab: return "Tab"
        case .left: return "Left"
        case .right: return "Right"
        case .up: return "Up"
        case .down: return "Down"
        case .wordLeft: return "Word left"
        case .wordRight: return "Word right"
        case .dismiss: return "Hide keyboard"
        case .none: return ""
        }
    }
}

/// The balloon over a pressed key and the row of choices over a held one.
final class PopupView: UIView {
    struct Preview {
        var text: String
        var cap: CGRect
    }

    struct Choices {
        var items: [String]
        var selected: Int
        var frames: [CGRect]
        var container: CGRect
    }

    var previews: [ObjectIdentifier: Preview] = [:] {
        didSet { setNeedsDisplay() }
    }
    var choices: Choices? {
        didSet { setNeedsDisplay() }
    }

    override func draw(_ rect: CGRect) {
        for preview in previews.values { draw(preview) }
        if let choices { draw(choices) }
    }

    private func sheet(_ frame: CGRect, radius: CGFloat) {
        let path = UIBezierPath(roundedRect: frame, cornerRadius: radius)
        Palette.alphaCap.setFill()
        path.fill()
        Palette.alphaEdge.setStroke()
        let line = UIBezierPath(roundedRect: frame.insetBy(dx: 0.5, dy: 0.5), cornerRadius: radius)
        line.lineWidth = 1
        line.stroke()
    }

    private func draw(_ preview: Preview) {
        let cap = preview.cap
        let width = max(cap.width + 14, 46)
        let height = max(cap.height + 6, 46)
        var frame = CGRect(x: cap.midX - width / 2, y: cap.minY - height - 3, width: width, height: height)
        frame.origin.x = min(max(frame.origin.x, 1), bounds.width - width - 1)
        frame.origin.y = max(frame.origin.y, 1)
        sheet(frame, radius: 7)
        drawText(preview.text, size: 30, in: frame)
    }

    private func draw(_ choices: Choices) {
        sheet(choices.container, radius: 8)
        for (index, frame) in choices.frames.enumerated() where index < choices.items.count {
            if index == choices.selected {
                Palette.modifierCap.setFill()
                UIBezierPath(roundedRect: frame.insetBy(dx: 1.5, dy: 1.5), cornerRadius: 5).fill()
                Palette.prussian.setFill()
                let mark = CGRect(x: frame.midX - 7, y: frame.maxY - 7, width: 14, height: 2)
                UIBezierPath(roundedRect: mark, cornerRadius: 1).fill()
            }
            drawText(choices.items[index], size: 23, in: frame)
        }
    }

    private func drawText(_ text: String, size: CGFloat, in area: CGRect) {
        var font = UIFont.systemFont(ofSize: size, weight: .regular)
        var attributed = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: Palette.ink])
        var measured = attributed.size()
        let room = area.width - 6
        if measured.width > room, room > 0 {
            font = UIFont.systemFont(ofSize: max(size * room / measured.width, 8), weight: .regular)
            attributed = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: Palette.ink])
            measured = attributed.size()
        }
        attributed.draw(at: CGPoint(x: area.midX - measured.width / 2, y: area.midY - measured.height / 2))
    }
}
