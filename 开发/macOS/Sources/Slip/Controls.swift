import AppKit
import SlipCore

extension NSColor {
    convenience init(rgb: Int) {
        self.init(
            srgbRed: CGFloat((rgb >> 16) & 255) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
            blue: CGFloat(rgb & 255) / 255, alpha: 1)
    }
    static func pair(_ day: Int, _ night: Int) -> NSColor {
        NSColor(name: nil) { NSColor(rgb: $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? night : day) }
    }
    static let canvas = pair(0xf5f6f7, 0x191b1e)
    static let paper = pair(0xffffff, 0x24272b)
    static let ink = pair(0x292d35, 0xeff2f6)
    static let quiet = pair(0x81858c, 0xa7afbd)
    static let accentInk = pair(0x087947, 0x71dcac)
    static let accentWash = pair(0xdff3e9, 0x203d33)
    static let mint = pair(0x2dcc80, 0x219b69)
    static let tagBlue = pair(0x386abe, 0x99beff)
    static let wash = pair(0xeef4fd, 0x2a394d)
    static let dim = pair(0xeceeef, 0x343941)
    static let edge = pair(0xdfe2e5, 0x464e5a)
}

class Plane: NSView {
    override var isFlipped: Bool { true }
    var fill: NSColor? { didSet { needsDisplay = true } }
    var border: NSColor? { didSet { needsDisplay = true } }
    var radius: CGFloat = 0
    override func draw(_ rect: NSRect) {
        let path = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: radius, yRadius: radius)
        if let fill {
            fill.setFill()
            path.fill()
        }
        if let border {
            border.setStroke()
            path.stroke()
        }
    }
}

extension NSView {
    @discardableResult func put<T: NSView>(_ view: T, _ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> T
    {
        if view.superview !== self { addSubview(view) }
        view.frame = NSRect(x: x, y: y, width: max(w, 0), height: max(h, 0))
        return view
    }
}

func label(_ text: String, _ size: CGFloat = 13, _ color: NSColor = .ink, _ weight: NSFont.Weight = .regular)
    -> NSTextField
{
    let v = NSTextField(labelWithString: text)
    v.font = .systemFont(ofSize: size, weight: weight)
    v.textColor = color
    v.lineBreakMode = .byTruncatingTail
    return v
}

final class Button: NSButton {
    private var handler: (Button) -> Void = { _ in }
    var background: NSColor?
    var radius: CGFloat = 8
    init(
        _ title: String, icon: String? = nil, color: NSColor = .ink, tip: String? = nil,
        run: @escaping (Button) -> Void
    ) {
        super.init(frame: .zero)
        isBordered = false
        focusRingType = .none
        font = .systemFont(ofSize: 14)
        self.title = title
        if let icon {
            image = NSImage(systemSymbolName: icon, accessibilityDescription: tip ?? title)
            imagePosition = title.isEmpty ? .imageOnly : .imageLeading
            symbolConfiguration = .init(pointSize: 15, weight: .medium)
        }
        contentTintColor = color
        attributedTitle = NSAttributedString(string: title, attributes: [.foregroundColor: color, .font: font!])
        toolTip = tip
        setAccessibilityLabel(tip ?? title)
        target = self
        action = #selector(pressed)
        handler = run
    }
    required init?(coder: NSCoder) { fatalError() }
    @objc private func pressed() { handler(self) }
    override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .pointingHand) }
    override func draw(_ dirtyRect: NSRect) {
        if let background {
            background.setFill()
            NSBezierPath(roundedRect: bounds, xRadius: radius, yRadius: radius).fill()
        }
        super.draw(dirtyRect)
    }
}

final class Choice: NSMenuItem {
    private var handler: () -> Void = {}
    init(_ title: String, _ icon: String? = nil, run: @escaping () -> Void) {
        super.init(title: title, action: #selector(pressed), keyEquivalent: "")
        self.target = self
        self.handler = run
        if let icon { image = NSImage(systemSymbolName: icon, accessibilityDescription: nil) }
    }
    @objc private func pressed() { handler() }
    required init(coder: NSCoder) { fatalError() }
}

func pop(_ menu: NSMenu, below button: NSView) {
    menu.popUp(
        positioning: nil, at: NSPoint(x: 0, y: button.isFlipped ? button.bounds.height + 4 : -4), in: button)
}

func report(_ error: Error) {
    let alert = NSAlert()
    alert.messageText = "轻笺"
    alert.informativeText = error.localizedDescription
    alert.runModal()
}

func attempt(_ work: () throws -> Void) {
    do { try work() } catch { report(error) }
}

enum TypeStyle {
    static let font = NSFont.systemFont(ofSize: 15)
    static let paragraph: NSParagraphStyle = {
        let p = NSMutableParagraphStyle()
        p.lineHeightMultiple = 1.25
        p.paragraphSpacing = 5
        return p
    }()
    static var normal: [NSAttributedString.Key: Any] {
        [.font: font, .foregroundColor: NSColor.ink, .paragraphStyle: paragraph]
    }

    static func configure(_ view: NSTextView) {
        view.drawsBackground = false
        view.textContainerInset = .zero
        view.textContainer?.lineFragmentPadding = 0
        view.font = font
        view.textColor = .ink
        view.defaultParagraphStyle = paragraph
        view.typingAttributes = normal
        view.selectedTextAttributes = [.backgroundColor: NSColor(rgb: 0x3367d1), .foregroundColor: NSColor.white]
        view.insertionPointColor = NSColor(rgb: 0x18c37a)
    }
}
