import AppKit
import SlipCore

enum Section: Equatable {
    case all, walk, trash
    case tag(String)
    case day(String)
    var title: String {
        switch self {
        case .all: return "全部笔记"
        case .walk: return "随机漫步"
        case .trash: return "回收站"
        case .tag(let path): return path.replacingOccurrences(of: "/", with: "  /  ")
        case .day(let day): return day
        }
    }
    var tag: String {
        if case .tag(let t) = self { return t }
        return ""
    }
    var compose: Bool { self == .all || !tag.isEmpty }
}

// Measure every visible width with one TextKit stack. Do not create a text view to size a row.
final class TextMeasurer {
    private let storage = NSTextStorage()
    private let container = NSTextContainer(size: .zero)
    private let manager = NSLayoutManager()
    init() {
        container.lineFragmentPadding = 0
        manager.addTextContainer(container)
        storage.addLayoutManager(manager)
    }
    func height(_ text: NSAttributedString, width: CGFloat) -> CGFloat {
        guard text.length > 0 else { return 0 }
        container.containerSize = NSSize(width: max(1, width), height: .greatestFiniteMagnitude)
        storage.setAttributedString(text)
        manager.ensureLayout(for: container)
        return ceil(manager.usedRect(for: container).height) + 3
    }
}

final class EntryLayout {
    let source: String
    let text: NSAttributedString
    let images: [Token]
    let headerTag: String?
    private var width: CGFloat = -1
    private var height: CGFloat = 0

    init(_ note: Note) {
        source = note.body
        let md = Markdown(source)
        images = md.images
        let body = Render.body(md)
        // Only a standalone first line may move into the header. Preserve inline tags,
        // tag-only notes and all original Markdown in the editor and on the clipboard.
        if let first = md.tags.first, first.range.location == 0,
            let newline = body.string.firstIndex(where: \.isNewline),
            body.string[..<newline] == "#" + first.value,
            let rest = body.string[newline...].firstIndex(where: { !$0.isNewline })
        {
            headerTag = first.value
            text = body.attributedSubstring(from: NSRange(rest..., in: body.string))
        } else {
            headerTag = nil
            text = body
        }
    }

    func measure(_ width: CGFloat, using measurer: TextMeasurer) -> CGFloat {
        if self.width != width {
            height = measurer.height(text, width: width)
            self.width = width
        }
        return height
    }
}

final class Card: Plane {
    weak var root: Workspace?
    var note: Note!
    var content: EntryLayout!
    let stamp = label("", 12, .quiet)
    let reader = Reader(frame: .zero)
    private(set) lazy var tagLink = Button("", color: .tagBlue) { [weak self] _ in
        guard let self, let tag = content.headerTag else { return }
        root?.navigate(.tag(tag))
    }
    var strip: NSScrollView?
    var more: Button!
    private var check: Button?

    init() {
        super.init(frame: .zero)
        identifier = .init("card")
        TypeStyle.configure(reader)
        reader.isEditable = false
        reader.isSelectable = true
        reader.isRichText = true
        reader.isVerticallyResizable = false
        reader.isHorizontallyResizable = false
        reader.textContainer?.widthTracksTextView = true
        reader.textContainer?.heightTracksTextView = false
        reader.textContainer?.containerSize = NSSize(width: 600, height: CGFloat.greatestFiniteMagnitude)
        reader.linkTextAttributes = [.foregroundColor: NSColor.tagBlue, .underlineStyle: 1]
        reader.selectTag = { [weak self] tag in self?.root?.navigate(.tag(tag)) }
        more = Button("", icon: "ellipsis", color: .quiet, tip: "笔记操作") { [weak self] b in
            guard let self else { return }
            self.root?.cardMenu(self.note, b)
        }
        addSubview(stamp)
        addSubview(reader)
        addSubview(more)
        fill = .paper
        radius = 10
    }
    required init?(coder: NSCoder) { fatalError() }
    func bind(_ root: Workspace, _ entry: Note, _ content: EntryLayout) {
        self.root = root
        note = entry
        if self.content?.headerTag != nil && content.headerTag == nil { tagLink.removeFromSuperview() }
        self.content = content
        stamp.stringValue = (entry.pinned ? "置顶   ·   " : "") + entry.stamp
        if let tag = content.headerTag {
            tagLink.attributedTitle = NSAttributedString(
                string: tag.replacingOccurrences(of: "/", with: " / "),
                attributes: [
                    .font: NSFont.systemFont(ofSize: 12, weight: .medium), .foregroundColor: NSColor.tagBlue,
                ])
            tagLink.toolTip = tag
            tagLink.setAccessibilityLabel(tag)
            tagLink.background = .wash
            tagLink.radius = 6
            tagLink.cell?.lineBreakMode = .byTruncatingMiddle
            if tagLink.superview == nil { addSubview(tagLink) }
        }
        reader.textStorage?.setAttributedString(content.text)
        reader.setSelectedRange(NSRange(location: 0, length: 0))
        reader.edit =
            root.section == .trash || root.selection != nil ? nil : { [weak root] in root?.beginEdit(entry) }
        strip?.removeFromSuperview()
        strip = content.images.isEmpty ? nil : root.pictures.strip(content.images)
        if let strip { addSubview(strip) }
        more.isHidden = root.selection != nil
        let selected = root.selection?.contains(entry.id) == true
        if root.selection != nil {
            if check == nil {
                let button = Button("", color: .mint, tip: "勾选笔记") { [weak self] _ in
                    guard let self else { return }
                    self.root?.select(self.note.id)
                }
                button.imagePosition = .imageOnly
                addSubview(button)
                check = button
            }
            check?.image = NSImage(
                systemSymbolName: selected ? "checkmark.square.fill" : "square", accessibilityDescription: nil)
        }
        check?.isHidden = root.selection == nil
        border = selected ? .mint : nil
        needsLayout = true
    }

    override func layout() {
        super.layout()
        guard let content, let root else { return }
        let w = bounds.width
        let dateWidth = ceil(stamp.intrinsicContentSize.width) + 4
        put(stamp, 15, 12, dateWidth, 18)
        if content.headerTag != nil {
            let x = stamp.frame.maxX + 8
            put(tagLink, x, 10, min(ceil(tagLink.attributedTitle.size().width) + 16, w - x - 50), 20)
        }
        put(more, w - 42, 6, 32, 28)
        if let check { put(check, w - 42, 6, 32, 28) }
        let h = content.measure(w - 32, using: root.measurer)
        put(reader, 16, 37, w - 32, h)
        if let strip { put(strip, 16, 41 + h, w - 32, 88) }
    }

    override func hitTest(_ point: NSPoint) -> NSView? {
        let result = super.hitTest(point)
        return result != nil && root?.selection != nil ? self : result
    }
    override func mouseDown(with event: NSEvent) {
        if root?.selection != nil { root?.select(note.id) } else if event.clickCount == 2 { reader.edit?() }
    }
}

extension Workspace: NSTableViewDataSource, NSTableViewDelegate {
    func numberOfRows(in tableView: NSTableView) -> Int { notes.count }

    func entry(_ row: Int) -> EntryLayout {
        let note = notes[row]
        if let found = rendered.object(forKey: NSNumber(value: note.id)),
            found.source.utf8.elementsEqual(note.body.utf8)
        {
            return found
        }
        let content = EntryLayout(note)
        rendered.setObject(
            content, forKey: NSNumber(value: note.id), cost: content.source.utf8.count + 2 * content.text.length)
        return content
    }

    func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat {
        guard notes.indices.contains(row) else { return tableView.rowHeight }
        if notes[row].id == editing, let editor { return editor.height }
        let content = entry(row)
        return content.measure(column.width - 32, using: measurer) + 49 + (content.images.isEmpty ? 0 : 96)
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        guard notes.indices.contains(row) else { return nil }
        if row >= notes.count - 3, morePages {
            DispatchQueue.main.async { [weak self] in self?.nextPage() }
        }
        if notes[row].id == editing, let editor { return editor }
        let card = tableView.makeView(withIdentifier: .init("card"), owner: self) as? Card ?? Card()
        card.bind(self, notes[row], entry(row))
        return card
    }

    func tableView(_ tableView: NSTableView, shouldSelectRow row: Int) -> Bool { false }

    func configureFeed() {
        rendered.countLimit = 48
        rendered.totalCostLimit = 1024 * 1024
        table.addTableColumn(column)
        table.delegate = self
        table.dataSource = self
        table.headerView = nil
        table.intercellSpacing = .init(width: 0, height: 8)
        table.style = .plain
        table.backgroundColor = .clear
        table.selectionHighlightStyle = .none
        table.columnAutoresizingStyle = .noColumnAutoresizing
        table.focusRingType = .none
        scroll.hasVerticalScroller = true
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.drawsBackground = false
        scroll.documentView = table
    }

    func nextPage() {
        guard morePages, let last = notes.indices.last else { return }
        let visible = table.rows(in: table.visibleRect)
        guard NSMaxRange(visible) >= last - 2 else { return }
        attempt {
            let page = try store.page(query, limit: Self.nextBatch + 1, offset: notes.count)
            morePages = page.count > Self.nextBatch
            let start = notes.count
            notes += page.prefix(Self.nextBatch)
            table.insertRows(at: IndexSet(integersIn: start..<notes.count), withAnimation: [])
        }
    }
}
