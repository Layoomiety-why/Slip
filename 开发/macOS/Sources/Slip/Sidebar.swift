import AppKit
import SlipCore

final class Heatmap: Plane {
    var stats = Stats() { didSet { needsDisplay = true } }
    var selected = "" { didSet { needsDisplay = true } }
    var pick: (String) -> Void = { _ in }
    var grid: [(NSRect, String)] = []

    override func draw(_ rect: NSRect) {
        grid = []
        let calendar = Calendar(identifier: .gregorian)
        let today = calendar.startOfDay(for: Date())
        let step = bounds.width / 13
        let size = min(11, step - 4)
        var lastMonth = -1
        var lastLabel: CGFloat = -50
        for i in 0..<85 {
            let day = calendar.date(byAdding: .day, value: i - 84, to: today)!
            let key = Dates.day.string(from: day)
            let value = stats.heat[key] ?? 0
            let col = (i + 6) / 7
            let row = (i + 6) % 7
            let frame = NSRect(
                x: CGFloat(col) * step + (step - size) / 2, y: CGFloat(row) * 16 + 2, width: size, height: size)
            grid.append((frame, key))
            let path = NSBezierPath(roundedRect: frame, xRadius: 3, yRadius: 3)
            (value == 0
                ? NSColor.dim : NSColor.mint.withAlphaComponent(min(0.88, 0.18 + sqrt(CGFloat(value)) * 0.12)))
                .setFill()
            path.fill()
            if key == selected || i == 84 {
                (key == selected ? NSColor.mint : NSColor.quiet).setStroke()
                path.stroke()
            }
            let month = calendar.component(.month, from: day)
            if month != lastMonth && col < 12 && frame.minX - lastLabel > 37 {
                lastLabel = frame.minX
                let monthName = ["一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二"][month - 1] + "月"
                (monthName as NSString).draw(
                    at: NSPoint(x: min(frame.minX, bounds.width - 38), y: 115),
                    withAttributes: [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.quiet])
                lastMonth = month
            }
        }
    }
    override func resetCursorRects() { addCursorRect(bounds, cursor: .pointingHand) }
    override func mouseDown(with event: NSEvent) {
        let point = convert(event.locationInWindow, from: nil)
        if let match = grid.first(where: { $0.0.insetBy(dx: -2, dy: -2).contains(point) }) { pick(match.1) }
    }
}

final class Switch: NSButton {
    var night = false { didSet { needsDisplay = true } }
    override func draw(_ dirtyRect: NSRect) {
        (night ? NSColor(rgb: 0x434f62) : NSColor(rgb: 0xe6e8eb)).setFill()
        NSBezierPath(roundedRect: bounds, xRadius: 14, yRadius: 14).fill()
        NSColor.white.setFill()
        NSBezierPath(ovalIn: NSRect(x: night ? 35 : 3, y: 3, width: 22, height: 22)).fill()
        let glyph = NSImage(systemSymbolName: night ? "moon.fill" : "sun.max.fill", accessibilityDescription: nil)
        let rect = NSRect(x: night ? 9 : 36, y: 6, width: 16, height: 16)
        if let glyph {
            let symbol = glyph.withSymbolConfiguration(
                .init(paletteColors: [NSColor(rgb: night ? 0xd0d8e6 : 0x72777d)]))
            symbol?.draw(in: rect)
        }
    }
}

// Keep the data for the tree separate from the handful of rows AppKit displays.
private struct Destination {
    let section: Section
    let icon: String
    var depth = 0
    var branch = false
    var count: Int?

    var title: String {
        guard case .tag(let path) = section, icon != "pin" else { return section.title }
        return String(path.split(separator: "/").last ?? "")
    }
}

private final class NavigationRow: Plane {
    weak var sidebar: Sidebar?
    private var destination: Destination?
    private let title = label("", 13)
    private let count = label("", 11, .quiet)
    private let icon = NSImageView()
    private var item: Button!
    private var arrow: Button!
    private var more: Button!
    private var hovered = false
    private var selected = false

    init() {
        super.init(frame: .zero)
        identifier = .init("destination")
        item = Button("") { [weak self] _ in
            guard let self, let destination else { return }
            sidebar?.root?.navigate(destination.section)
        }
        arrow = Button("", color: .quiet, tip: "折叠或展开") { [weak self] _ in
            guard let self, let destination else { return }
            sidebar?.toggleBranch(destination.section.tag)
        }
        arrow.imagePosition = .imageOnly
        arrow.symbolConfiguration = .init(pointSize: 10, weight: .medium)
        more = Button("", icon: "ellipsis", color: .quiet, tip: "标签操作") { [weak self] b in
            if let menu = self?.tagMenu() { pop(menu, below: b) }
        }
        more.symbolConfiguration = .init(pointSize: 12, weight: .medium)
        count.alignment = .right
        addSubview(item)
        item.addSubview(title)
        item.addSubview(count)
        item.addSubview(icon)
        addSubview(arrow)
        addSubview(more)
        addTrackingArea(
            NSTrackingArea(
                rect: .zero, options: [.inVisibleRect, .mouseEnteredAndExited, .activeInKeyWindow], owner: self))
    }
    required init?(coder: NSCoder) { fatalError() }

    private func tagMenu() -> NSMenu? {
        guard let destination, destination.count != nil else { return nil }
        return sidebar?.root?.tagMenu(destination.section.tag)
    }

    override func rightMouseDown(with event: NSEvent) {
        if let menu = tagMenu() {
            NSMenu.popUpContextMenu(menu, with: event, for: self)
        } else {
            super.rightMouseDown(with: event)
        }
    }
    override func mouseEntered(with event: NSEvent) {
        hovered = true
        highlight()
    }
    override func mouseExited(with event: NSEvent) {
        hovered = false
        highlight()
    }
    private func highlight() {
        more.isHidden = !hovered || destination?.count == nil
        count.isHidden = !more.isHidden || destination?.count == nil
        item.background = selected ? .accentWash : hovered ? .dim : nil
        item.needsDisplay = true
    }

    func configure(_ dest: Destination, in sidebar: Sidebar) {
        self.sidebar = sidebar
        destination = dest
        hovered = false
        selected = dest.section == sidebar.root?.section
        let tag = dest.section.tag
        let color: NSColor = selected ? .accentInk : .quiet
        title.stringValue = dest.title
        title.font = .systemFont(ofSize: dest.count == nil ? 14 : 13, weight: selected ? .medium : .regular)
        title.textColor = selected ? color : .ink
        count.stringValue = dest.count.map(String.init) ?? ""
        count.textColor = color
        item.setAccessibilityLabel(dest.section.title)
        item.toolTip = tag.isEmpty ? nil : tag
        icon.isHidden = dest.branch
        icon.contentTintColor = color
        icon.symbolConfiguration = .init(pointSize: dest.count == nil ? 14 : 12, weight: .regular)
        icon.image = dest.branch ? nil : NSImage(systemSymbolName: dest.icon, accessibilityDescription: nil)
        arrow.isHidden = !dest.branch
        if dest.branch {
            arrow.contentTintColor = color
            arrow.image = NSImage(
                systemSymbolName: sidebar.folded.contains(tag) ? "chevron.right" : "chevron.down",
                accessibilityDescription: nil)
        }
        highlight()
        needsLayout = true
    }

    override func layout() {
        super.layout()
        guard let destination else { return }
        let w = bounds.width
        let h = bounds.height
        let x = CGFloat(min(4, destination.depth) * 15)
        put(item, 0, 1, w, h - 2)
        item.put(icon, x + 8, (h - 20) / 2, 18, 18)
        item.put(title, x + 33, (h - 22) / 2, w - x - (destination.count == nil ? 42 : 85), 20)
        item.put(count, w - 50, (h - 20) / 2, 40, 18)
        put(more, w - 34, 1, 31, h - 2)
        put(arrow, x + 3, 1, 28, h - 2)
    }
}

private final class Overview: Plane {
    let heat = Heatmap()
    let stats = (0..<3).map { _ in label("", 12) }
    func update(_ values: Stats) {
        for (field, (value, unit)) in zip(
            stats, [(values.count, "笔记"), (values.tags.count, "标签"), (values.days, "天")])
        {
            let string = NSMutableAttributedString(
                string: String(value),
                attributes: [
                    .font: NSFont.monospacedDigitSystemFont(ofSize: 14, weight: .medium),
                    .foregroundColor: NSColor.ink,
                ])
            string.append(
                NSAttributedString(
                    string: " " + unit,
                    attributes: [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.quiet]))
            field.attributedStringValue = string
            field.toolTip = string.string
        }
        heat.stats = values
        needsLayout = true
    }
    override func layout() {
        super.layout()
        let w = bounds.width
        let width = floor((w - 12) / 3)
        for i in stats.indices {
            let field = stats[i]
            field.alignment = [NSTextAlignment.left, .center, .right][i]
            put(field, 6 + CGFloat(i) * width, 5, width, 22)
        }
        put(heat, 4, 36, w - 8, 135)
    }
}

final class Sidebar: Plane, NSTableViewDataSource, NSTableViewDelegate {
    private enum Row {
        case overview
        case header(String)
        case target(Destination)
    }
    weak var root: Workspace?
    let scroll = NSScrollView()
    let table = NSTableView()
    private let column = NSTableColumn(identifier: .init("sidebar"))
    private let summary = Overview()
    private var rows: [Row] = []
    private var groups: [String: [String]] = [:]
    let toggle = Switch()
    private(set) var folded = Set<String>()
    var settings: Button!
    var collapse: Button!
    var more: Button!
    let name = label("轻笺", 17, .ink, .semibold)

    init(root: Workspace) {
        self.root = root
        super.init(frame: .zero)
        name.stringValue = UserDefaults.standard.string(forKey: "localName") ?? "轻笺"
        name.toolTip = name.stringValue
        collapse = Button("", icon: "sidebar.left", color: .quiet, tip: "收起侧栏  ⌘\\") { [weak root] _ in
            root?.toggleSidebar()
        }
        more = Button("", icon: "ellipsis", color: .quiet, tip: "数据与备份") { [weak root] b in root?.dataMenu(b) }
        settings = Button("", icon: "gearshape", color: .quiet, tip: "设置与关于") { [weak root] _ in root?.about() }
        toggle.isBordered = false
        toggle.target = self
        toggle.action = #selector(switchMode)
        toggle.toolTip = "切换日夜外观"
        toggle.setAccessibilityLabel("切换日夜外观")
        toggle.night = root.night
        summary.heat.pick = { [weak root] day in root?.navigate(.day(day)) }
        table.headerView = nil
        table.style = .plain
        table.selectionHighlightStyle = .none
        table.focusRingType = .none
        table.intercellSpacing = .zero
        table.backgroundColor = .clear
        table.columnAutoresizingStyle = .noColumnAutoresizing
        table.addTableColumn(column)
        table.delegate = self
        table.dataSource = self
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.documentView = table
        for child in [name, collapse!, more!, scroll, settings!, toggle] as [NSView] { addSubview(child) }
    }
    required init?(coder: NSCoder) { fatalError() }
    @objc func switchMode() { root?.changeTheme() }
    override func layout() {
        super.layout()
        let w = bounds.width
        let h = bounds.height
        put(name, 19, 10, w - 105, 26)
        put(more, w - 77, 6, 30, 30)
        put(collapse, w - 43, 6, 30, 30)
        put(scroll, 12, 46, w - 24, h - 101)
        if column.width != scroll.contentSize.width { column.width = scroll.contentSize.width }
        put(settings, 13, h - 44, 32, 30)
        put(toggle, w - 79, h - 43, 60, 28)
    }

    func refresh() {
        guard let root else { return }
        summary.update(root.stats)
        groups = Dictionary(grouping: root.tagList) { $0.split(separator: "/").dropLast().joined(separator: "/") }
        rebuild()
    }

    func selectCurrent() {
        summary.heat.selected = root?.query.day ?? ""
        // Selection changes never require rebuilding the hierarchy.
        let visible = table.rows(in: table.visibleRect)
        if visible.length > 0 {
            table.reloadData(
                forRowIndexes: IndexSet(integersIn: visible.location..<NSMaxRange(visible)),
                columnIndexes: IndexSet(integer: 0))
        }
    }

    func toggleBranch(_ tag: String) {
        if folded.remove(tag) == nil { folded.insert(tag) }
        rebuild()
    }

    private func rebuild() {
        guard let root else { return }
        let stats = root.stats
        var items: [Row] = [
            .overview, .target(Destination(section: .all, icon: "square.grid.2x2")),
            .target(Destination(section: .walk, icon: "shuffle")),
            .target(Destination(section: .trash, icon: "trash")),
        ]
        let pinned = stats.favorites.filter { stats.tags[$0] != nil }
        if !pinned.isEmpty { items.append(.header("置顶标签")) }
        for t in pinned { items.append(.target(Destination(section: .tag(t), icon: "pin", count: stats.tags[t]))) }
        if !groups.isEmpty { items.append(.header("全部标签")) }
        func branch(_ parent: String, depth: Int) {
            for tag in groups[parent] ?? [] where !tag.isEmpty && tag != parent {
                items.append(
                    .target(
                        Destination(
                            section: .tag(tag), icon: "tag", depth: depth, branch: groups[tag] != nil,
                            count: stats.tags[tag])))
                if !folded.contains(tag) { branch(tag, depth: depth + 1) }
            }
        }
        branch("", depth: 0)
        rows = items
        summary.heat.selected = root.query.day
        table.reloadData()
    }
    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }
    func tableView(_ tableView: NSTableView, shouldSelectRow row: Int) -> Bool { false }
    func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat {
        guard rows.indices.contains(row) else { return 30 }
        switch rows[row] {
        case .overview: return 181
        case .header: return 38
        case .target(let entry): return entry.count == nil ? 33 : 30
        }
    }
    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        guard rows.indices.contains(row) else { return nil }
        switch rows[row] {
        case .overview: return summary
        case .header(let title):
            let container = Plane()
            let heading = container.put(label(title, 11, .quiet, .medium), 8, 15, column.width - 16, 18)
            heading.autoresizingMask = [.width]
            return container
        case .target(let entry):
            let cell =
                table.makeView(withIdentifier: .init("destination"), owner: self) as? NavigationRow
                ?? NavigationRow()
            cell.configure(entry, in: self)
            return cell
        }
    }
}
