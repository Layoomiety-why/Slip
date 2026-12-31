import AppKit
import SlipCore

final class Workspace: Plane {
    let store: SQLiteStore
    let pictures: Pictures
    var stats = Stats()
    var section = Section.all
    var night: Bool
    var notes: [Note] = []
    var morePages = false
    var editing: Int64?
    var editor: Editor?
    var selection: Set<Int64>?
    var previous: [Int64] = []
    var filterWeek = false, filterPictures = false
    let table = NSTableView()
    let column = NSTableColumn(identifier: .init("notes"))
    let scroll = NSScrollView()
    let measurer = TextMeasurer()
    static let firstPage = 10
    static let nextBatch = 20
    let rendered = NSCache<NSNumber, EntryLayout>()
    let heading = label("", 16, .ink, .semibold)
    let empty = label("还没有笔记", 14, .quiet)
    let search = NSSearchField()
    let toolbar = Plane()
    var searchWork: DispatchWorkItem?
    var draftWork: DispatchWorkItem?
    var sidebar: Sidebar!
    var composer: Editor!
    var expand: Button!
    var home: Button!
    var batch: Button!
    var filter: Button!
    var dirty = false
    var tagList: [String] = []

    var searching: Bool { !search.stringValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    var query: Query {
        var q = Query()
        q.trash = section == .trash
        q.tag = section.tag
        if case .day(let d) = section { q.day = d }
        q.search = search.stringValue
        q.week = searching && filterWeek
        q.photos = searching && filterPictures
        return q
    }
    var initial: String { section.tag.isEmpty ? "" : "#\(section.tag)\n\n" }
    var draftKey: String { "new:" + section.tag }

    init(_ store: SQLiteStore, frame: NSRect) throws {
        self.store = store
        pictures = Pictures(store)
        night =
            (try? String(contentsOf: store.directory.appendingPathComponent("theme.txt"), encoding: .utf8))
            == "dark"
        super.init(frame: frame)
        NSApp.appearance = NSAppearance(named: night ? .darkAqua : .aqua)
        fill = .canvas
        configureFeed()
        sidebar = Sidebar(root: self)
        composer = Editor(pictures) { [weak self] in self?.tagList ?? [] }
        composer.save = { [weak self] in self?.save(edit: false) }
        composer.escape = { [weak self] in self?.escape() }
        composer.changed = { [weak self] in self?.draftChanged() }
        composer.resize = { [weak self] in self?.needsLayout = true }
        expand = Button("", icon: "sidebar.left", color: .quiet, tip: "展开侧栏  ⌘\\") { [weak self] _ in
            self?.toggleSidebar()
        }
        home = Button("", icon: "house", tip: "全部笔记") { [weak self] _ in self?.navigate(.all) }
        batch = Button("换一批", icon: "shuffle", color: .mint) { [weak self] _ in
            self?.navigate(.walk, refresh: true)
        }
        filter = Button("筛选", icon: "line.3.horizontal.decrease.circle", color: .quiet) { [weak self] b in
            self?.filters(b)
        }
        search.placeholderString = "搜索"
        search.controlSize = .regular
        search.delegate = self
        search.sendsSearchStringImmediately = true
        search.focusRingType = .none
        empty.alignment = .center
        for child in [
            sidebar!, composer!, expand!, home!, batch!, filter!, search, heading, scroll, empty, toolbar,
        ] as [NSView] { addSubview(child) }
        try loadComposer()
        // Set the actual feed width before NSTableView asks for the first row heights.
        needsLayout = true
        layoutSubtreeIfNeeded()
        try reload()
    }
    required init?(coder: NSCoder) { fatalError() }

    override var acceptsFirstResponder: Bool { true }

    func start() {
        layoutSubtreeIfNeeded()
        composer.focus()
        DispatchQueue.main.async { [weak self] in self?.refreshStats() }
    }

    override func layout() {
        super.layout()
        let h = bounds.height
        let x = sidebar.isHidden ? 18 : min(294, max(224, round(bounds.width * 0.235)))
        let w = bounds.width - x - 16
        put(sidebar, 0, 0, x, h)
        expand.isHidden = !sidebar.isHidden
        put(expand, x, 7, 30, 30)
        let left = x + (sidebar.isHidden ? 36 : 0)
        home.isHidden = section == .all && !searching
        put(home, left, 6, 24, 30)
        let sw = min(220, max(150, w * 0.29))
        put(search, x + w - sw, 7, sw, 28)
        let end = x + w - sw - 10
        batch.isHidden = section != .walk || searching || selection != nil
        filter.isHidden = !searching
        put(batch, end - 89, 6, 88, 30)
        put(filter, end - 70, 6, 68, 30)
        let titleX = left + (home.isHidden ? 1 : 31)
        let room = end - titleX - 6 - (searching ? 70 : batch.isHidden ? 0 : 90)
        put(heading, titleX, 9, room, 24)
        var top: CGFloat = 46
        composer.isHidden = !section.compose || searching || selection != nil
        if !composer.isHidden {
            put(composer, x, top, w, composer.height)
            top += composer.height + 5
        }
        toolbar.isHidden = selection == nil
        if !toolbar.isHidden {
            put(toolbar, x, top, w, 42)
            top += 48
        }
        put(scroll, x, top, w, h - top)
        if column.width != w {
            column.width = w
            table.noteHeightOfRows(withIndexesChanged: IndexSet(integersIn: notes.indices))
        }
        put(empty, x, top + 54, w, 28)
    }

    func refreshStats() {
        attempt {
            stats = try store.stats()
            tagList = stats.tags.keys.sorted()
            sidebar.refresh()
        }
    }

    func reload(reset: Bool = true, shuffle: Bool = false) throws {
        if section == .walk && !searching {
            let next =
                shuffle || previous.isEmpty
                ? try store.walk(seed: Int64.random(in: 1...Int64.max), avoiding: previous) : []
            if next.isEmpty {
                notes = try previous.map { try store.note($0) }
            } else {
                notes = next
                previous = next.map(\.id)
            }
            morePages = false
        } else {
            let rows = try store.page(query, limit: Self.firstPage + 1)
            notes = Array(rows.prefix(Self.firstPage))
            morePages = rows.count > Self.firstPage
        }
        let title =
            section == .walk && !searching && previous.count >= stats.count ? "随机漫步 · 已显示全部笔记" : section.title
        heading.stringValue = (searching ? "搜索 · " : "") + title
        heading.toolTip = heading.stringValue
        empty.isHidden = !notes.isEmpty
        empty.stringValue = searching ? "没有符合条件的笔记" : section == .trash ? "回收站为空" : "还没有笔记"
        table.reloadData()
        needsLayout = true
        layoutSubtreeIfNeeded()
        if reset { table.scroll(.zero) }
    }

    func navigate(_ dest: Section, refresh: Bool = false) {
        attempt {
            try flush()
            endEdit()
            selection = nil
            searchWork?.cancel()
            search.stringValue = ""
            filterWeek = false
            filterPictures = false
            let shuffle = dest == .walk && (section != .walk || refresh)
            section = dest
            try loadComposer()
            try reload(shuffle: shuffle)
            sidebar.selectCurrent()
            if section.compose { composer.focus() } else { window?.makeFirstResponder(self) }
        }
    }

    func loadComposer() throws {
        composer.load(section.compose ? try store.draft(draftKey) ?? initial : "")
    }

    func draftChanged() {
        dirty = true
        draftWork?.cancel()
        let task = DispatchWorkItem { [weak self] in
            guard let self else { return }
            guard !self.composer.input.hasMarkedText(), self.editor?.input.hasMarkedText() != true else { return }
            do { try self.flush() } catch { self.heading.stringValue = "草稿未保存 · " + error.localizedDescription }
        }
        draftWork = task
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25, execute: task)
    }

    func flush() throws {
        draftWork?.cancel()
        if composer.input.hasMarkedText() || editor?.input.hasMarkedText() == true {
            throw SlipError("请先完成输入法选词")
        }
        guard dirty else { return }
        if section.compose { try store.writeDraft(draftKey, composer.text == initial ? "" : composer.text) }
        if let editor, let id = editing {
            let original = notes.first { $0.id == id }?.body
            try store.writeDraft("edit:\(id)", editor.text == original ? "" : editor.text)
        }
        dirty = false
    }

    func mayClose() -> Bool {
        do {
            try flush()
            composer.hide()
            editor?.hide()
            return true
        } catch {
            report(error)
            return false
        }
    }

    func save(edit: Bool) {
        attempt {
            let value = edit ? editor?.text ?? "" : composer.text
            let cleaned = value.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !cleaned.isEmpty, edit || cleaned != initial.trimmingCharacters(in: .whitespacesAndNewlines)
            else { return }
            try flush()
            let id = edit ? editing : nil
            try store.save(value, id: id, key: id.map { "edit:\($0)" } ?? draftKey)
            endEdit()
            if !edit { try loadComposer() }
            refreshStats()
            if edit, let id, section != .walk {
                // Keep the edited row in view even when it belongs to a later page.
                let oldCount = notes.count
                try reload(reset: false)
                while morePages && notes.count < oldCount {
                    let page = try store.page(query, limit: Self.nextBatch + 1, offset: notes.count)
                    morePages = page.count > Self.nextBatch
                    notes += page.prefix(Self.nextBatch)
                }
                table.reloadData()
                if let row = notes.firstIndex(where: { $0.id == id }) { table.scrollRowToVisible(row) }
            } else {
                try reload(reset: !edit)
            }
            if !composer.isHidden { composer.focus() }
        }
    }

    func beginEdit(_ note: Note) {
        guard let row = notes.firstIndex(where: { $0.id == note.id }) else { return }
        attempt {
            try flush()
            endEdit()
            selection = nil
            let field = Editor(pictures, editing: true) { [weak self] in self?.tagList ?? [] }
            field.load(try store.draft("edit:\(note.id)") ?? note.body)
            editing = note.id
            editor = field
            field.save = { [weak self] in self?.save(edit: true) }
            field.escape = { [weak self] in self?.escape() }
            field.changed = { [weak self] in self?.draftChanged() }
            field.resize = { [weak self] in
                self?.table.noteHeightOfRows(withIndexesChanged: IndexSet(integer: row))
            }
            table.reloadData()
            table.scrollRowToVisible(row)
            table.layoutSubtreeIfNeeded()
            field.focus()
        }
    }

    func endEdit() {
        editor?.hide()
        editor = nil
        editing = nil
    }

    func toggleSidebar() {
        sidebar.isHidden.toggle()
        needsLayout = true
    }
    func newNote() {
        navigate(section.compose ? section : .all)
    }
    func find() {
        window?.makeFirstResponder(search)
        search.selectText(nil)
    }
}
