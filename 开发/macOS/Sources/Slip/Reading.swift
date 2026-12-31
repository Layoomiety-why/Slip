import AppKit
import ImageIO
import SlipCore

extension NSAttributedString.Key {
    static let slipTag = NSAttributedString.Key("SlipTag")
}

enum Render {
    static func body(_ md: Markdown) -> NSAttributedString {
        if md.source.isEmpty { return NSAttributedString(string: "") }
        // Common case: plain Chinese text with optional inline or leading tags.
        // TextKit can style the source ranges directly without a Markdown round trip.
        if md.images.isEmpty && md.blocks.isEmpty
            && !md.source.contains(where: { "*_~`[<>-+".contains($0) })
            && !md.source.contains("# ") && !md.source.contains("#\t")
        {
            let plain = NSMutableAttributedString(string: md.source, attributes: TypeStyle.normal)
            for tag in md.tags {
                plain.addAttributes([.slipTag: tag.value, .foregroundColor: NSColor.tagBlue], range: tag.range)
            }
            return plain
        }
        let raw = NSMutableAttributedString(string: md.source, attributes: TypeStyle.normal)
        for tag in md.tags { raw.addAttribute(.slipTag, value: tag.value, range: tag.range) }
        for code in md.blocks { raw.addAttribute(.backgroundColor, value: NSColor.dim, range: code) }
        for image in md.images.reversed() { raw.deleteCharacters(in: image.range) }
        let result = NSMutableAttributedString()
        let string = raw.string as NSString
        var cursor = 0
        while cursor < raw.length {
            let span = string.lineRange(for: NSRange(location: cursor, length: 0))
            let line = raw.attributedSubstring(from: span)
            cursor = NSMaxRange(span)
            let text = line.string.trimmingCharacters(in: .newlines)
            let length = text.utf16.count
            if length > 0, line.attribute(.backgroundColor, at: 0, effectiveRange: nil) != nil {
                if text.hasPrefix("```") || text.hasPrefix("~~~") { continue }
                var attrs = TypeStyle.normal
                attrs[.font] = NSFont.monospacedSystemFont(ofSize: 14, weight: .regular)
                attrs[.backgroundColor] = NSColor.dim
                result.append(NSAttributedString(string: line.string, attributes: attrs))
                continue
            }
            var display = text
            var quote = false
            var heading = false
            let prefixes = [
                (#"^\s*[-*+] \[[xX]\] "#, "☑  "), (#"^\s*[-*+] \[ \] "#, "☐  "),
                (#"^\s*[-*+] "#, "•  "), (#"^> ?"#, "▎ "), (#"^#{1,6} "#, ""),
            ]
            for (pattern, prefix) in prefixes where text.first.map({ "-*+># \t".contains($0) }) == true {
                if let range = text.range(of: pattern, options: .regularExpression) {
                    display = prefix + text[range.upperBound...]
                    quote = prefix == "▎ "
                    heading = prefix.isEmpty
                    break
                }
            }
            var tags: [String] = []
            line.enumerateAttribute(.slipTag, in: NSRange(location: 0, length: length)) { value, _, _ in
                if let value = value as? String { tags.append(value) }
            }
            let inline: AttributedString
            if display.contains(where: { "*_~`[<".contains($0) }) {
                inline =
                    (try? AttributedString(
                        markdown: display, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)))
                    ?? AttributedString(display)
            } else {
                inline = AttributedString(display)
            }
            var next = 0
            for run in inline.runs {
                let chars = String(inline[run.range].characters)
                var attrs = TypeStyle.normal
                let style = run.inlinePresentationIntent ?? []
                var traits: NSFontTraitMask = []
                if heading || style.contains(.stronglyEmphasized) { traits.insert(.boldFontMask) }
                if style.contains(.emphasized) {
                    traits.insert(.italicFontMask)
                    attrs[.obliqueness] = 0.12
                }
                if !traits.isEmpty {
                    attrs[.font] = NSFontManager.shared.convert(TypeStyle.font, toHaveTrait: traits)
                }
                if style.contains(.strikethrough) { attrs[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
                if quote { attrs[.foregroundColor] = NSColor.quiet }
                if style.contains(.code) {
                    attrs[.font] = NSFont.monospacedSystemFont(ofSize: 14, weight: .regular)
                    attrs[.backgroundColor] = NSColor.dim
                }
                if let link = run.link, ["https", "http", "mailto"].contains(link.scheme?.lowercased() ?? "") {
                    attrs[.link] = link
                }
                let part = NSMutableAttributedString(string: chars, attributes: attrs)
                if run.link == nil && !style.contains(.code) {
                    var start = 0
                    while next < tags.count {
                        let range = (chars as NSString).range(
                            of: "#" + tags[next], options: [],
                            range: NSRange(location: start, length: part.length - start))
                        if range.location == NSNotFound { break }
                        part.addAttributes(
                            [
                                .slipTag: tags[next], .foregroundColor: NSColor.tagBlue,
                            ], range: range)
                        start = NSMaxRange(range)
                        next += 1
                    }
                }
                result.append(part)
            }
            if cursor < raw.length {
                var attrs = TypeStyle.normal
                if text.isEmpty {
                    // Keep blank lines selectable but use a smaller gap between paragraphs.
                    attrs[.font] = NSFont.systemFont(ofSize: 5)
                }
                result.append(NSAttributedString(string: "\n", attributes: attrs))
            }
        }
        while result.string.hasSuffix("\n") {
            result.deleteCharacters(in: NSRange(location: result.length - 1, length: 1))
        }
        return result
    }
}

final class Reader: NSTextView {
    var edit: (() -> Void)?
    var selectTag: ((String) -> Void)?
    override func mouseDown(with event: NSEvent) {
        if event.clickCount == 2, let edit {
            edit()
            return
        }
        let point = convert(event.locationInWindow, from: nil)
        let index = characterIndexForInsertion(at: point)
        if index < string.utf16.count,
            let tag = textStorage?.attribute(.slipTag, at: index, effectiveRange: nil) as? String
        {
            let origin = event.locationInWindow
            super.mouseDown(with: event)
            if selectedRange().length == 0, abs((window?.mouseLocationOutsideOfEventStream.x ?? 0) - origin.x) < 4
            {
                selectTag?(tag)
            }
            return
        }
        super.mouseDown(with: event)
    }
    override func copy(_ sender: Any?) {
        guard selectedRange().length > 0 else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString((string as NSString).substring(with: selectedRange()), forType: .string)
    }
}

final class Pictures {
    let store: SQLiteStore
    private let cache = NSCache<NSNumber, NSImage>()
    init(_ store: SQLiteStore) {
        self.store = store
        cache.countLimit = 24
        cache.totalCostLimit = 4 * 1024 * 1024
    }
    func clear() { cache.removeAllObjects() }

    func thumbnail(_ key: Int64) -> NSImage? {
        if let old = cache.object(forKey: NSNumber(value: key)) { return old }
        guard let data = try? store.image(key),
            let source = CGImageSourceCreateWithData(data as CFData, nil),
            let bitmap = CGImageSourceCreateThumbnailAtIndex(
                source, 0,
                [
                    kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: 208,
                    kCGImageSourceCreateThumbnailWithTransform: true,
                ] as CFDictionary)
        else { return nil }
        let image = NSImage(cgImage: bitmap, size: .zero)
        cache.setObject(image, forKey: NSNumber(value: key), cost: bitmap.bytesPerRow * bitmap.height)
        return image
    }

    func strip(_ refs: [Token], removing: ((Token) -> Void)? = nil) -> NSScrollView {
        let scroll = NSScrollView()
        scroll.hasHorizontalScroller = true
        scroll.autohidesScrollers = true
        scroll.drawsBackground = false
        let bar = Plane(frame: NSRect(x: 0, y: 0, width: refs.count * 114, height: 85))
        scroll.documentView = bar
        for (i, ref) in refs.enumerated() {
            guard let id = Int64(ref.value) else { continue }
            let x = CGFloat(i * 114)
            let thumb = Button("", tip: "查看原图") { [weak self] _ in self?.preview(id) }
            thumb.image = thumbnail(id) ?? NSImage(systemSymbolName: "photo", accessibilityDescription: "图片缺失")
            thumb.imageScaling = .scaleProportionallyUpOrDown
            thumb.imagePosition = .imageOnly
            thumb.background = .dim
            bar.put(thumb, x, 0, 104, 80)
            if let removing {
                let remove = Button("", icon: "xmark.circle.fill", tip: "移除图片") { _ in removing(ref) }
                remove.background = .paper
                remove.radius = 11
                bar.put(remove, x + 82, 0, 22, 22)
            }
        }
        return scroll
    }

    func preview(_ id: Int64) {
        guard let data = try? store.image(id), let image = NSImage(data: data) else {
            report(SlipError("无法读取原图"))
            return
        }
        guard let parent = NSApp.mainWindow else { return }
        let screen = parent.screen?.visibleFrame.size ?? parent.frame.size
        let size = NSSize(
            width: min(screen.width * 0.8, max(480, image.size.width)),
            height: min(screen.height * 0.78, max(340, image.size.height)))
        let panel = PreviewPanel(
            contentRect: NSRect(origin: .zero, size: size), styleMask: [.titled, .closable, .resizable],
            backing: .buffered, defer: false)
        panel.title = "图片预览 · 双击缩放"
        let scroll = NSScrollView(frame: NSRect(origin: .zero, size: size))
        scroll.allowsMagnification = true
        scroll.minMagnification = 1
        scroll.maxMagnification = 8
        scroll.hasHorizontalScroller = true
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        let picture = ZoomImage(frame: scroll.bounds)
        picture.autoresizingMask = [.width, .height]
        picture.image = image
        picture.imageScaling = .scaleProportionallyUpOrDown
        scroll.documentView = picture
        panel.contentView = scroll
        parent.beginSheet(panel)
    }
}

private final class ZoomImage: NSImageView {
    override func mouseDown(with event: NSEvent) {
        guard event.clickCount == 2, let scroll = enclosingScrollView else { return }
        scroll.setMagnification(
            scroll.magnification > 1 ? 1 : 2, centeredAt: convert(event.locationInWindow, from: nil))
    }
}

private final class PreviewPanel: NSPanel {
    override func cancelOperation(_ sender: Any?) { sheetParent?.endSheet(self) }
    override func performClose(_ sender: Any?) { cancelOperation(sender) }
}
