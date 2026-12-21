// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The keyboard extension. It reads the boards and options the app saved,
// draws the board and types into the text field through the system's proxy.
// It has no network code, asks for no Full Access, and keeps nothing typed.

import UIKit

/// The keyboard's root view. Adopting the audio-feedback protocol is what
/// lets `UIDevice.playInputClick()` sound, under the system's own
/// Keyboard Clicks setting.
final class KeyboardInputView: UIInputView, UIInputViewAudioFeedback {
    var enableInputClicksWhenVisible: Bool { true }
}

final class KeyboardViewController: UIInputViewController {
    private var snapshot = Store.loadSnapshot()
    private var boardIndex = 0
    private lazy var engine = TypingEngine(board: snapshot.boards[0].board, options: snapshot.options)
    private lazy var keyboardView = KeyboardView(engine: engine)
    private lazy var target = ProxyTarget(controller: self)
    private var heightConstraint: NSLayoutConstraint?
    private var observesChanges = false

    /// Remembers which board was showing, in the keyboard's own preferences.
    private static let boardKey = "shownBoard"

    override func loadView() {
        let root = KeyboardInputView(frame: .zero, inputViewStyle: .keyboard)
        root.allowsSelfSizing = true
        // The keyboard is the case: the set's plate runs edge to edge under the caps.
        root.backgroundColor = Palette.caps(snapshot.options.keycaps).plate
        inputView = root
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        keyboardView.delegate = self
        keyboardView.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(keyboardView)
        NSLayoutConstraint.activate([
            keyboardView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            keyboardView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            keyboardView.topAnchor.constraint(equalTo: view.topAnchor),
            keyboardView.bottomAnchor.constraint(equalTo: view.bottomAnchor)
        ])
        let height = view.heightAnchor.constraint(equalToConstant: 222)
        height.priority = UILayoutPriority(999)
        height.isActive = true
        heightConstraint = height
        keyboardView.globeControl.addTarget(self, action: #selector(handleInputModeList(from:with:)), for: .allTouchEvents)
        if let saved = UserDefaults.standard.string(forKey: KeyboardViewController.boardKey),
           let index = snapshot.boards.firstIndex(where: { $0.id == saved }) {
            boardIndex = index
        }
        applyBoard()
        observeChanges()
    }

    deinit {
        if observesChanges {
            CFNotificationCenterRemoveEveryObserver(CFNotificationCenterGetDarwinNotifyCenter(),
                                                    Unmanaged.passUnretained(self).toOpaque())
        }
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        reloadSnapshot()
        engine.resetLayer()
        syncWithField()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        // The system delays touches at the screen edges for its own gestures,
        // which makes the outer keys feel late. The keyboard's window need not wait.
        view.window?.gestureRecognizers?.forEach { recogniser in
            recogniser.delaysTouchesBegan = false
        }
    }

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        updateEnvironment()
    }

    override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        syncWithField()
    }

    override func selectionDidChange(_ textInput: UITextInput?) {
        super.selectionDidChange(textInput)
        engine.contextChanged(target: target)
        keyboardView.refresh()
    }

    // MARK: Boards and options

    /// The app tells the keyboard that it saved something. The note carries no data.
    private func observeChanges() {
        let callback: CFNotificationCallback = { _, observer, _, _, _ in
            guard let observer else { return }
            let controller = Unmanaged<KeyboardViewController>.fromOpaque(observer).takeUnretainedValue()
            DispatchQueue.main.async { controller.reloadSnapshot() }
        }
        CFNotificationCenterAddObserver(CFNotificationCenterGetDarwinNotifyCenter(),
                                        Unmanaged.passUnretained(self).toOpaque(), callback,
                                        Store.changedNotification as CFString, nil, .deliverImmediately)
        observesChanges = true
    }

    private func reloadSnapshot() {
        let fresh = Store.loadSnapshot()
        guard fresh != snapshot else { return }
        let shown = snapshot.boards.indices.contains(boardIndex) ? snapshot.boards[boardIndex].id : nil
        snapshot = fresh
        boardIndex = snapshot.boards.firstIndex { $0.id == shown } ?? 0
        applyBoard()
    }

    private func applyBoard() {
        guard !snapshot.boards.isEmpty else { return }
        boardIndex = min(boardIndex, snapshot.boards.count - 1)
        engine.options = snapshot.options
        inputView?.backgroundColor = Palette.caps(snapshot.options.keycaps).plate
        engine.board = snapshot.boards[boardIndex].board
        engine.spaceLabel = snapshot.boards.count > 1 ? snapshot.boards[boardIndex].board.name : nil
        keyboardView.oneHandedSide = nil
        updateEnvironment(force: true)
    }

    private func updateEnvironment(force: Bool = false) {
        var environment = KeyboardEnvironment()
        environment.isPad = traitCollection.userInterfaceIdiom == .pad
        if let screen = view.window?.windowScene?.screen {
            environment.landscape = screen.bounds.width > screen.bounds.height
        } else {
            environment.landscape = traitCollection.verticalSizeClass == .compact
        }
        environment.needsGlobe = needsInputModeSwitchKey
        environment.multipleBoards = snapshot.boards.count > 1
        if force || environment != keyboardView.environment {
            keyboardView.environment = environment
            if force { keyboardView.reload() }
        }
        let width = view.bounds.width > 0 ? view.bounds.width : (view.window?.bounds.width ?? 390)
        var height = BoardLayout.height(board: engine.board, width: width, options: engine.options, env: environment)
        if let screen = view.window?.windowScene?.screen {
            height = min(height, (screen.bounds.height * 0.62).rounded())
        }
        if heightConstraint?.constant != height {
            heightConstraint?.constant = height
        }
    }

    /// Reads what the text field asks for: capitals, the return key's word, a dark keyboard.
    private func syncWithField() {
        let proxy = textDocumentProxy
        switch proxy.autocapitalizationType ?? .sentences {
        case .none: engine.capitalMode = .none
        case .words: engine.capitalMode = .words
        case .allCharacters: engine.capitalMode = .all
        default: engine.capitalMode = .sentences
        }
        switch proxy.returnKeyType ?? .default {
        case .go: engine.returnLabel = "go"
        case .search, .google, .yahoo: engine.returnLabel = "search"
        case .send: engine.returnLabel = "send"
        case .done: engine.returnLabel = "done"
        case .next: engine.returnLabel = "next"
        case .join: engine.returnLabel = "join"
        case .continue: engine.returnLabel = "continue"
        case .route: engine.returnLabel = "route"
        default: engine.returnLabel = nil
        }
        overrideUserInterfaceStyle = proxy.keyboardAppearance == .dark ? .dark : .unspecified
        engine.contextChanged(target: target)
        keyboardView.refresh()
    }

    private func perform(_ request: EngineRequest) {
        switch request {
        case .nothing:
            break
        case .dismiss:
            dismissKeyboard()
        case .nextBoard:
            guard snapshot.boards.count > 1 else { break }
            boardIndex = (boardIndex + 1) % snapshot.boards.count
            UserDefaults.standard.set(snapshot.boards[boardIndex].id, forKey: KeyboardViewController.boardKey)
            engine.resetLayer()
            applyBoard()
            engine.contextChanged(target: target)
        }
    }
}

extension KeyboardViewController: KeyboardViewDelegate {
    func keyboardViewDidTouchKey(_ view: KeyboardView) {
        if engine.options.click { UIDevice.current.playInputClick() }
    }

    func keyboardView(_ view: KeyboardView, press key: BoardKey) {
        let request = engine.press(key, target: target, now: ProcessInfo.processInfo.systemUptime)
        perform(request)
        view.refresh()
    }

    func keyboardView(_ view: KeyboardView, type text: String) {
        engine.type(text, target: target)
        view.refresh()
    }

    func keyboardViewDeleteWord(_ view: KeyboardView) {
        engine.deleteWord(target: target)
        view.refresh()
    }

    func keyboardView(_ view: KeyboardView, moveCursor steps: Int) {
        engine.moveCursor(steps: steps, target: target)
        view.refresh()
    }

    func keyboardViewFlipSide(_ view: KeyboardView) {
        let current = view.oneHandedSide ?? engine.options.oneHanded
        view.oneHandedSide = current == .left ? .right : .left
    }
}

/// The text field, as the system lets a keyboard see it.
private final class ProxyTarget: TextTarget {
    private unowned let controller: UIInputViewController

    init(controller: UIInputViewController) {
        self.controller = controller
    }

    var before: String { controller.textDocumentProxy.documentContextBeforeInput ?? "" }
    var after: String { controller.textDocumentProxy.documentContextAfterInput ?? "" }
    var hasSelection: Bool { !(controller.textDocumentProxy.selectedText ?? "").isEmpty }

    func insert(_ text: String) {
        controller.textDocumentProxy.insertText(text)
    }

    func deleteBackward() {
        controller.textDocumentProxy.deleteBackward()
    }

    func move(byUTF16 offset: Int) {
        controller.textDocumentProxy.adjustTextPosition(byCharacterOffset: offset)
    }
}
