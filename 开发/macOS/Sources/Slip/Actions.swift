import AppKit
import SlipCore

extension Workspace: NSSearchFieldDelegate {
    func controlTextDidChange(_ obj: Notification) {
        guard (search.currentEditor() as? NSTextView)?.hasMarkedText() != true else { return }
        searchWork?.cancel()
        let task = DispatchWorkItem { [weak self] in self?.applySearch() }
        searchWork = task
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1, execute: task)
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy selector: Selector) -> Bool {
        if selector == #selector(NSResponder.cancelOperation(_:)) && !textView.hasMarkedText() {
            escape()
            return true
        }
        return false
    }

    override func cancelOperation(_ sender: Any?) { escape() }

    func escape() {
        if searching || search.currentEditor() != nil {
            searchWork?.cancel()
            search.stringValue = ""
            applySearch()
            if !composer.isHidden { composer.focus() } else { window?.makeFirstResponder(nil) }
        } else if editing != nil {
            attempt {
                try flush()
                endEdit()
                table.reloadData()
            }
        } else if selection != nil {
            finishSelection()
        } else {
            window?.makeFirstResponder(nil)
        }
    }

    func applySearch() {
        attempt {
            try flush()
            selection = nil
            endEdit()
            if !searching {
                filterWeek = false
                filterPictures = false
            }
            filter.contentTintColor = filterWeek || filterPictures ? .mint : .quiet
            try reload()
        }
    }

    func filters(_ anchor: Button) {
        let menu = NSMenu()
        let week = Choice("本周新增", "calendar") {
            self.filterWeek.toggle()
            self.applySearch()
        }
        week.state = filterWeek ? .on : .off
        let pictures = Choice("含图片", "photo") {
            self.filterPictures.toggle()
            self.applySearch()
        }
        pictures.state = filterPictures ? .on : .off
        menu.addItem(week)
        menu.addItem(pictures)
        pop(menu, below: anchor)
    }

    func changeTheme() {
        attempt {
            try (night ? "light" : "dark").write(
                to: store.directory.appendingPathComponent("theme.txt"), atomically: true, encoding: .utf8)
            night.toggle()
            sidebar.toggle.night = night
            NSApp.appearance = NSAppearance(named: night ? .darkAqua : .aqua)
        }
    }

    func about() {
        let alert = NSAlert()
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "开发版"
        alert.messageText = "轻笺 · Slip   \(version)"
        alert.informativeText = "本地卡片笔记    ·    macOS\n\n本地显示名"
        let name = NSTextField(string: sidebar.name.stringValue)
        name.frame.size = NSSize(width: 280, height: 26)
        alert.accessoryView = name
        alert.addButton(withTitle: "完成")
        alert.addButton(withTitle: "取消")
        alert.addButton(withTitle: "选择数据目录…")
        alert.addButton(withTitle: "GitHub")
        switch alert.runModal() {
        case .alertFirstButtonReturn:
            if !name.stringValue.isEmpty {
                sidebar.name.stringValue = name.stringValue
                sidebar.name.toolTip = name.stringValue
                UserDefaults.standard.set(name.stringValue, forKey: "localName")
                sidebar.needsLayout = true
            }
        case .alertThirdButtonReturn:
            if let url = folder("选择下次启动的数据目录") {
                UserDefaults.standard.set(url.path, forKey: "dataDirectory")
                message("下次启动时生效", "原目录内容会保留。设置了 SLIP_DATA_DIR 时优先使用环境变量。")
            }
        case .alertSecondButtonReturn: break
        default: NSWorkspace.shared.open(URL(string: "https://github.com/Layoomiety-why/Slip")!)
        }
    }

    func message(_ title: String, _ details: String) {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = details
        alert.runModal()
    }

    func confirm(_ title: String, _ details: String, _ button: String) -> Bool {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = details
        alert.addButton(withTitle: button)
        alert.addButton(withTitle: "取消")
        return alert.runModal() == .alertFirstButtonReturn
    }

    func folder(_ title: String) -> URL? {
        let panel = NSOpenPanel()
        panel.message = title
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        return panel.runModal() == .OK ? panel.url : nil
    }

    func dataMenu(_ anchor: Button) {
        let menu = NSMenu()
        menu.addItem(Choice("查看数据目录", "folder") { NSWorkspace.shared.open(self.store.directory) })
        menu.addItem(
            Choice("本地备份…", "externaldrive") {
                guard let folder = self.folder("选择备份位置") else { return }
                attempt {
                    try self.flush()
                    let url = try self.store.backup(in: folder)
                    self.message("备份完成", url.path)
                }
            })
        menu.addItem(Choice("从备份恢复…", "arrow.counterclockwise") { self.restore() })
        menu.addItem(.separator())
        menu.addItem(
            Choice("导出全部 Markdown…", "square.and.arrow.up") {
                attempt { try self.export(self.store.ids()) }
            })
        pop(menu, below: anchor)
    }

    private func restore() {
        let panel = NSOpenPanel()
        panel.message = "选择轻笺 SQLite 备份"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        attempt {
            let info = try SQLiteStore.inspect(url)
            guard confirm("恢复 \(info.notes) 条笔记、\(info.images) 张图片？", "将替换当前库，包括回收站与草稿。恢复前会保留安全副本。", "恢复") else {
                return
            }
            try flush()
            let copy = try store.restore(url)
            previous = []
            pictures.clear()
            rendered.removeAllObjects()
            navigate(.all)
            refreshStats()
            message("已恢复备份", "原数据库的安全副本保存在\n\(copy.path)")
        }
    }

    func tagMenu(_ tag: String) -> NSMenu {
        let menu = NSMenu()
        menu.addItem(
            Choice(stats.favorites.contains(tag) ? "取消置顶" : "置顶标签", "pin") {
                attempt {
                    try self.store.favorite(tag)
                    self.refreshStats()
                }
            })
        menu.addItem(
            Choice("改名…", "pencil") {
                let alert = NSAlert()
                alert.messageText = "修改完整标签路径"
                alert.informativeText = "将同步更新子标签、正文和草稿。相同路径会合并。"
                let input = NSTextField(string: tag)
                input.frame.size = NSSize(width: 300, height: 26)
                alert.accessoryView = input
                alert.addButton(withTitle: "保存")
                alert.addButton(withTitle: "取消")
                guard alert.runModal() == .alertFirstButtonReturn else { return }
                attempt {
                    try self.flush()
                    try self.store.rename(tag, to: input.stringValue)
                    self.navigate(.tag(input.stringValue))
                    self.refreshStats()
                }
            })
        return menu
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    func cardMenu(_ note: Note, _ anchor: Button) {
        let menu = NSMenu()
        if section != .trash {
            menu.addItem(Choice("编辑", "pencil") { self.beginEdit(note) })
            menu.addItem(
                Choice(note.pinned ? "取消置顶" : "置顶", "pin") {
                    attempt {
                        try self.flush()
                        try self.store.pin(note.id)
                        self.endEdit()
                        try self.reload()
                    }
                })
        }
        menu.addItem(Choice("复制纯文本", "doc.on.doc") { self.copy(Render.body(Markdown(note.body)).string) })
        menu.addItem(Choice("复制 Markdown", "text.alignleft") { self.copy(note.body) })
        menu.addItem(.separator())
        if section != .trash {
            menu.addItem(
                Choice("多选", "checkmark.circle") {
                    attempt {
                        try self.flush()
                        self.endEdit()
                        self.selection = [note.id]
                        self.updateToolbar()
                    }
                })
        }
        menu.addItem(
            Choice(section == .trash ? "恢复笔记" : "移入回收站", section == .trash ? "arrow.uturn.backward" : "trash") {
                self.move([note.id])
            })
        pop(menu, below: anchor)
    }

    private func move(_ ids: [Int64]) {
        attempt {
            try flush()
            try store.trash(ids, restore: section == .trash)
            endEdit()
            selection = nil
            previous.removeAll { ids.contains($0) }
            refreshStats()
            try reload()
        }
    }

    func select(_ id: Int64) {
        if selection?.remove(id) == nil { selection?.insert(id) }
        updateToolbar()
    }

    private func finishSelection() {
        selection = nil
        table.reloadData()
        needsLayout = true
    }

    private func export(_ ids: [Int64]) throws {
        guard let folder = folder("选择 Markdown 导出位置") else { return }
        let file = try store.export(ids, in: folder)
        message("已导出 \(ids.count) 条笔记", file.path)
    }

    private func matching() throws -> [Int64] {
        section == .walk && !searching ? notes.map(\.id) : try store.ids(query)
    }

    private func selectedIDs() throws -> [Int64] {
        try matching().filter { selection?.contains($0) == true }
    }

    func updateToolbar() {
        toolbar.subviews.forEach { $0.removeFromSuperview() }
        toolbar.fill = .paper
        toolbar.radius = 10
        let count = selection?.count ?? 0
        let actions: [(String, () -> Void)] = [
            (
                "全选 (\(count))",
                { [weak self] in
                    guard let self else { return }
                    attempt {
                        let all = try Set(self.matching())
                        self.selection = self.selection == all ? [] : all
                        self.updateToolbar()
                    }
                }
            ),
            (
                "合并复制",
                { [weak self] in
                    guard let self else { return }
                    attempt {
                        try self.copy(
                            self.selectedIDs().map { try self.store.note($0).body }.joined(
                                separator: "\n\n---\n\n"))
                    }
                }
            ),
            (
                "导出",
                { [weak self] in
                    guard let self else { return }
                    attempt { try self.export(self.selectedIDs()) }
                }
            ),
            (
                "移入回收站",
                { [weak self] in
                    guard let self, let selection = self.selection,
                        self.confirm("将 \(count) 条笔记移入回收站？", "可在回收站恢复。", "移入回收站")
                    else { return }
                    self.move(Array(selection))
                }
            ),
            ("完成", { [weak self] in self?.finishSelection() }),
        ]
        var x: CGFloat = 12
        for (i, pair) in actions.enumerated() {
            let b = Button(pair.0, color: i == 3 ? .systemRed : .ink) { _ in pair.1() }
            b.isEnabled = i == 0 || i == 4 || count > 0
            let width = ceil(b.attributedTitle.size().width) + 8
            toolbar.put(b, x, 5, width, 32)
            x += width + 22
        }
        needsLayout = true
        table.reloadData()
    }
}
