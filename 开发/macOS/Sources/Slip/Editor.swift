import AppKit
import SlipCore

final class Input: NSTextView {
    weak var owner: Editor?
    private let history = UndoManager()
    override var undoManager: UndoManager? { history }
    override func drawInsertionPoint(in rect: NSRect, color: NSColor, turnedOn flag: Bool) {
        let caret = NSRect(x: rect.minX, y: rect.midY - 9.5, width: 2, height: 19)
        super.drawInsertionPoint(in: caret, color: insertionPointColor, turnedOn: flag)
    }

    override func keyDown(with event: NSEvent) {
        if hasMarkedText() {
            super.keyDown(with: event)
            return
        }
        if owner?.command(event) == true { return }
        super.keyDown(with: event)
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if event.modifierFlags.contains(.command), window?.firstResponder === self {
            if hasMarkedText() {
                if [36, 76].contains(event.keyCode) {
                    super.keyDown(with: event)
                    return true
                }
            } else if owner?.command(event) == true {
                return true
            }
        }
        return super.performKeyEquivalent(with: event)
    }

    override func paste(_ sender: Any?) {
        let board = NSPasteboard.general
        if let pictures = board.readObjects(forClasses: [NSImage.self]) as? [NSImage], !pictures.isEmpty {
            owner?.paste(pictures)
        } else if let text = board.string(forType: .string) {
            insertText(text, replacementRange: selectedRange())
        }
    }
}

final class Editor: Plane, NSTextViewDelegate {
    let input = Input(frame: .zero)
    let scroll = NSScrollView()
    private let hint = label("现在的想法是…", 15, .quiet)
    private let pictures: Pictures
    private var gallery: NSScrollView?
    private var references: [Token] = []
    private var choices: [String] = []
    private var selection = 0
    private var prefix: Token?
    private var panel: NSPanel?
    private var tags: () -> [String]
    private var saveButton: Button!
    private var dismissButton: Button?
    var changed: () -> Void = {}
    var save: () -> Void = {}
    var escape: () -> Void = {}
    var resize: () -> Void = {}
    private var composeHeight: CGFloat = 92
    var height: CGFloat { (dismissButton == nil ? composeHeight : 186) + (gallery == nil ? 0 : 92) }
    var text: String { input.string }

    init(_ pictures: Pictures, editing: Bool = false, tags: @escaping () -> [String]) {
        self.pictures = pictures
        self.tags = tags
        super.init(frame: .zero)
        fill = .paper
        border = .edge
        radius = 11
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.scrollerStyle = .overlay
        input.isRichText = false
        input.allowsUndo = true
        input.isAutomaticQuoteSubstitutionEnabled = false
        input.isAutomaticDashSubstitutionEnabled = false
        input.isAutomaticTextReplacementEnabled = false
        input.isAutomaticSpellingCorrectionEnabled = false
        input.isContinuousSpellCheckingEnabled = false
        input.isVerticallyResizable = true
        input.isHorizontallyResizable = false
        input.autoresizingMask = [.width]
        input.minSize = .zero
        input.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        input.textContainer?.containerSize = input.maxSize
        input.textContainer?.widthTracksTextView = true
        TypeStyle.configure(input)
        input.owner = self
        input.delegate = self
        scroll.documentView = input
        addSubview(hint)
        addSubview(scroll)
        saveButton = Button("", icon: "arrow.up", color: .white, tip: "保存  ↩") { [weak self] _ in
            guard let self, !self.input.hasMarkedText() else { return }
            self.hide()
            self.save()
        }
        saveButton.background = .mint
        saveButton.radius = 14
        if editing {
            dismissButton = Button("取消", color: .quiet) { [weak self] _ in self?.escape() }
        }
        addSubview(saveButton)
        if let dismissButton { addSubview(dismissButton) }
    }
    required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        let w = bounds.width
        let h = bounds.height
        put(scroll, 16, 13, w - 32, h - 49 - (gallery == nil ? 0 : 92))
        input.minSize = scroll.contentSize
        if input.frame.height < scroll.contentSize.height { input.setFrameSize(scroll.contentSize) }
        put(hint, 14, 14, w - 32, 23)
        put(saveButton, w - 40, h - 38, 28, 28)
        if let dismissButton { put(dismissButton, w - 99, h - 38, 52, 27) }
        if let gallery { put(gallery, 18, h - 131, w - 36, 88) }
    }

    func load(_ value: String) {
        hide()
        input.undoManager?.removeAllActions()
        input.string = value
        input.setSelectedRange(NSRange(location: value.utf16.count, length: 0))
        update(suggest: false)
    }

    func focus() {
        layoutSubtreeIfNeeded()
        window?.makeFirstResponder(input)
        input.scrollRangeToVisible(input.selectedRange())
    }

    func textDidEndEditing(_ notification: Notification) { hide() }

    func textDidChange(_ notification: Notification) {
        hint.isHidden = !text.isEmpty
        guard !input.hasMarkedText() else {
            hide()
            return
        }
        update(suggest: true)
        changed()
    }

    func textViewDidChangeSelection(_ notification: Notification) {
        if let prefix,
            NSMaxRange(prefix.range) != input.selectedRange().location || input.selectedRange().length > 0
        {
            hide()
        }
    }

    func update(suggest: Bool) {
        hint.isHidden = !text.isEmpty
        if dismissButton == nil {
            let lines = text.lazy.filter(\.isNewline).prefix(5).count
            let desired = 92 + CGFloat(max(0, lines - 1)) * 27
            if desired != composeHeight {
                composeHeight = desired
                resize()
            }
        }
        let md = Markdown(text)
        if let layout = input.layoutManager {
            layout.removeTemporaryAttribute(
                .foregroundColor, forCharacterRange: NSRange(location: 0, length: text.utf16.count))
            for tag in md.tags {
                layout.addTemporaryAttribute(
                    .foregroundColor, value: NSColor.tagBlue, forCharacterRange: tag.range)
            }
        }
        if md.images != references {
            let oldHeight = height
            references = md.images
            gallery?.removeFromSuperview()
            gallery =
                references.isEmpty
                ? nil
                : pictures.strip(references) { [weak self] ref in
                    self?.input.insertText("", replacementRange: ref.range)
                }
            needsLayout = true
            if height != oldHeight { resize() }
        }
        hide()
        guard suggest, input.selectedRange().length == 0,
            let token = md.completion(at: input.selectedRange().location)
        else { return }
        prefix = token
        choices = Array(
            tags().lazy.filter { token.value.isEmpty || $0.localizedCaseInsensitiveContains(token.value) }.prefix(
                8))
        selection = 0
        if !choices.isEmpty { show() }
    }

    func paste(_ images: [NSImage]) {
        attempt {
            var tokens: [String] = []
            for image in images {
                guard let tiff = image.tiffRepresentation, let bitmap = NSBitmapImageRep(data: tiff),
                    let data = bitmap.representation(using: .png, properties: [:])
                else { throw SlipError("无法将剪贴板图片转换为 PNG") }
                tokens.append("![图片](slip:\(try pictures.store.addImage(data)))")
            }
            input.insertText("\n" + tokens.joined(separator: "\n") + "\n", replacementRange: input.selectedRange())
        }
    }

    func hide() {
        if let panel {
            panel.parent?.removeChildWindow(panel)
            panel.orderOut(nil)
            self.panel = nil
        }
        prefix = nil
    }

    private func show() {
        guard let window else { return }
        let caret = input.firstRect(forCharacterRange: input.selectedRange(), actualRange: nil)
        let screen = window.screen?.visibleFrame ?? window.frame
        let h = CGFloat(choices.count * 28 + 8)
        let frame = NSRect(
            x: min(max(caret.minX, screen.minX), screen.maxX - 245),
            y: caret.minY - h > screen.minY ? caret.minY - h : caret.maxY, width: 240, height: h)
        let panel =
            self.panel
            ?? NSPanel(
                contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false
            )
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.hidesOnDeactivate = true
        let menu = Plane(frame: NSRect(origin: .zero, size: frame.size))
        menu.radius = 10
        menu.fill = .paper
        menu.border = .edge
        for (i, name) in choices.enumerated() {
            let item = Button(
                "  " + name.replacingOccurrences(of: "/", with: " / "), color: i == selection ? .accentInk : .ink
            ) { [weak self] _ in
                self?.complete(i)
            }
            item.alignment = .left
            if i == selection { item.background = .accentWash }
            menu.put(item, 4, 4 + CGFloat(i) * 28, 232, 28)
        }
        panel.contentView = menu
        if self.panel == nil {
            self.panel = panel
            window.addChildWindow(panel, ordered: .above)
            panel.orderFront(nil)
        }
    }

    private func complete(_ i: Int) {
        guard let prefix else { return }
        let value = "#" + choices[i] + " "
        hide()
        input.insertText(value, replacementRange: prefix.range)
        focus()
    }

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if newWindow == nil { hide() }
        super.viewWillMove(toWindow: newWindow)
    }

    func command(_ e: NSEvent) -> Bool {
        let key = e.keyCode
        if panel != nil && !(e.modifierFlags.contains(.shift) && [36, 76].contains(key)) {
            switch key {
            case 53:
                hide()
                return true
            case 125, 126:
                selection = (selection + (key == 125 ? 1 : -1) + choices.count) % choices.count
                show()
                return true
            case 36, 76, 48:
                complete(selection)
                return true
            default: break
            }
        }
        if key == 53 {
            escape()
            return true
        }
        if key == 36 || key == 76 {
            if e.modifierFlags.contains(.shift) { input.insertNewline(nil) } else { save() }
            return true
        }
        guard e.modifierFlags.contains(.command) else { return false }
        let selection = input.selectedRange()
        let raw = text as NSString
        let char = e.charactersIgnoringModifiers?.lowercased()
        if char == "b" || char == "i" {
            let mark = char == "b" ? "**" : "*"
            input.insertText(mark + raw.substring(with: selection) + mark, replacementRange: selection)
            input.setSelectedRange(NSRange(location: selection.location + mark.count, length: selection.length))
            return true
        }
        if e.modifierFlags.contains(.shift), [26, 28, 25].contains(key) {
            let range = raw.lineRange(for: selection)
            let lines = raw.substring(with: range).components(separatedBy: "\n")
            let value = lines.enumerated().map { index, line -> String in
                if index > 0 && index == lines.count - 1 && line.isEmpty { return "" }
                return (key == 26 ? "\(index+1). " : key == 28 ? "- " : "> ") + line
            }.joined(separator: "\n")
            input.insertText(value, replacementRange: range)
            return true
        }
        return false
    }
}
