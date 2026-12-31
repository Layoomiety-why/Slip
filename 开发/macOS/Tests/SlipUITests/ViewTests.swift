import AppKit
import SlipCore
import Testing

@testable import Slip

@Suite(.serialized) @MainActor
struct ViewTests {
    func window(_ run: (Workspace, NSWindow) throws -> Void) throws {
        _ = NSApplication.shared
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let db = try SQLiteStore(root)
        for i in 1...47 { try db.save("#春天/花 第\(i)条 **文字**") }
        let w = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1030, height: 700),
            styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        w.isReleasedWhenClosed = false
        defer { w.close() }
        let view = try Workspace(db, frame: w.contentView!.bounds)
        w.contentView = view
        view.start()
        view.refreshStats()
        w.layoutIfNeeded()
        try run(view, w)
    }

    @Test func inputAndCards() throws {
        try window { view, w in
            #expect(view.notes.count == Workspace.firstPage && view.morePages)
            #expect(view.stats.tags["春天"] == 47)
            #expect(w.firstResponder === view.composer.input)
            let field = view.composer!
            let key = try #require(
                NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: w.windowNumber,
                    context: nil, characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: false,
                    keyCode: 36))
            field.input.setMarkedText(
                "zhong", selectedRange: NSRange(location: 5, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: 0))
            #expect(field.input.hasMarkedText())
            field.input.keyDown(with: key)
            #expect(try view.store.stats().count == 47)
            field.input.unmarkText()
            field.load("")
            field.input.insertText("#春", replacementRange: field.input.selectedRange())
            field.input.keyDown(with: key)
            #expect(field.text == "#春天 ")
            #expect(try view.store.stats().count == 47)
            field.input.insertText("早", replacementRange: field.input.selectedRange())
            field.input.keyDown(with: key)
            #expect(try view.store.stats().count == 48)
            #expect(view.notes.first?.body == "#春天 早")
            view.navigate(.tag("春天/花"))
            #expect(field.text == "#春天/花\n\n")
            let original = view.notes[0]
            view.beginEdit(original)
            let edit = try #require(view.editor)
            edit.input.insertText("补记", replacementRange: edit.input.selectedRange())
            edit.save()
            let changed = try view.store.note(original.id)
            #expect(changed.created == original.created)
            #expect(changed.body.hasSuffix("补记"))
            #expect(try view.store.stats().count == 48)
            let row = try #require(view.table.view(atColumn: 0, row: 0, makeIfNecessary: true) as? Card)
            #expect(row.reader.isSelectable && !row.reader.isEditable)
            #expect(!row.reader.string.contains("**"))
            #expect(row.reader.string.contains("文字"))
        }
    }

    @Test func renderedText() {
        _ = NSApplication.shared
        let document = Render.body(
            Markdown("#读书 **粗体** *强调* ~~删除~~ [链接](https://example.org) `代码`\n- [x] 完成\n> 引用\n1. 列表\n- 项目"))
        #expect(document.string == "#读书 粗体 强调 删除 链接 代码\n☑  完成\n▎ 引用\n1. 列表\n•  项目")
        #expect(document.attribute(.slipTag, at: 0, effectiveRange: nil) as? String == "读书")
        let link = (document.string as NSString).range(of: "链接")
        if link.location != NSNotFound {
            #expect(document.attribute(.link, at: link.location, effectiveRange: nil) != nil)
        }
    }
}

extension ViewTests {
    @Test func picturesDraftThemeAndFilters() throws {
        try window { view, w in
            let field = view.composer!
            let image = try #require(
                NSImage(
                    data: Data(
                        base64Encoded:
                            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
                    )!))
            field.paste([image, image])
            let refs = Markdown(field.text).images
            #expect(refs.count == 2)
            #expect(view.pictures.thumbnail(1) != nil)
            let draft = field.text
            view.navigate(.tag("春天"))
            #expect(try view.store.draft("new:") == draft)
            view.newNote()
            view.navigate(.all)
            #expect(field.text == draft)
            field.save()
            #expect(try view.store.draft("new:") == nil)
            view.search.stringValue = "图片"
            view.filterPictures = true
            view.filterWeek = true
            view.applySearch()
            #expect(view.notes.count == 1)
            #expect(view.notes.first?.body.contains("slip:2") == true)
            view.escape()
            view.beginEdit(view.notes[0])
            let edit = try #require(view.editor)
            edit.input.insertText("新草稿", replacementRange: edit.input.selectedRange())
            view.escape()
            #expect(view.editor == nil)
            view.beginEdit(view.notes[0])
            #expect(view.editor?.text.hasSuffix("新草稿") == true)
            view.escape()
            view.changeTheme()
            #expect(view.night)
            let theme = view.store.directory.appendingPathComponent("theme.txt")
            #expect(try String(contentsOf: theme, encoding: .utf8) == "dark")
            let reopened = try Workspace(view.store, frame: w.contentView!.bounds)
            #expect(reopened.night)
            view.changeTheme()
        }
    }

    @Test func selectionAndWalk() throws {
        try window { view, w in
            view.navigate(.tag("春天"))
            view.selection = []
            view.updateToolbar()
            let all = try #require(view.toolbar.subviews.first as? Button)
            all.performClick(nil)
            #expect(view.selection?.count == 47)
            view.select(view.notes[0].id)
            #expect(view.selection?.count == 46)
            view.navigate(.walk)
            let ids = Set(view.notes.map(\.id))
            view.navigate(.walk, refresh: true)
            #expect(view.notes.count == 5)
            #expect(ids.isDisjoint(with: view.notes.map(\.id)))
            view.selection = []
            view.updateToolbar()
            (view.toolbar.subviews.first as? Button)?.performClick(nil)
            #expect(view.selection == Set(view.notes.map(\.id)))
            #expect(view.mayClose())
        }
    }
}

extension ViewTests {
    @Test func paginationAndNarrowWindow() throws {
        try window { view, w in
            w.setContentSize(NSSize(width: 780, height: 610))
            w.layoutIfNeeded()
            let name = view.sidebar.name
            #expect(name.frame.width >= 50)
            #expect(name.frame.maxX < view.sidebar.more.frame.minX)
            view.table.scrollRowToVisible(Workspace.firstPage - 1)
            view.table.layoutSubtreeIfNeeded()
            view.nextPage()
            #expect(view.notes.count == Workspace.firstPage + Workspace.nextBatch)
            view.table.scrollRowToVisible(view.notes.count - 1)
            view.table.layoutSubtreeIfNeeded()
            view.nextPage()
            #expect(view.notes.count == 47)
            #expect(Set(view.notes.map(\.id)).count == 47)
            view.search.stringValue = "第12条"
            view.applySearch()
            #expect(view.notes.count == 1)
            view.search.stringValue = "找不到的字"
            view.applySearch()
            #expect(view.notes.isEmpty)
            #expect(!view.empty.isHidden)
        }
    }
}

extension ViewTests {
    @Test func keyboardEditingAndDraftOnClose() throws {
        try window { view, w in
            let field = view.composer!
            let windowNumber = w.windowNumber
            func key(_ code: UInt16, _ text: String, _ flags: NSEvent.ModifierFlags) throws -> NSEvent {
                try #require(
                    NSEvent.keyEvent(
                        with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0,
                        windowNumber: windowNumber, context: nil, characters: text,
                        charactersIgnoringModifiers: text, isARepeat: false, keyCode: code))
            }
            field.input.setMarkedText(
                "zu", selectedRange: NSRange(location: 2, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: 0))
            let enter = try key(36, "\r", .command)
            #expect(field.input.performKeyEquivalent(with: enter))
            #expect(try view.store.stats().count == 47)
            field.input.unmarkText()
            field.load("春天")
            field.input.selectAll(nil)
            let bold = try key(11, "b", .command)
            #expect(field.input.performKeyEquivalent(with: bold))
            #expect(field.text == "**春天**")
            field.load("第一行\n第二行")
            field.input.selectAll(nil)
            let list = try key(26, "&", [.command, .shift])
            #expect(field.input.performKeyEquivalent(with: list))
            #expect(field.text == "1. 第一行\n2. 第二行")
            #expect(view.mayClose())
            #expect(try view.store.draft("new:") == field.text)
            let reopened = try Workspace(view.store, frame: view.frame)
            #expect(reopened.composer.text == field.text)
        }
    }
}

extension ViewTests {
    @Test func compactTagAndCardReuse() throws {
        try window { view, w in
            let body = "#春天/花\n\n雨后 **海棠** #散步"
            let id = try view.store.save(body)
            try view.reload()
            view.refreshStats()
            w.layoutIfNeeded()
            let card = try #require(view.table.view(atColumn: 0, row: 0, makeIfNecessary: true) as? Card)
            card.layoutSubtreeIfNeeded()
            #expect(card.frame.width > 300)
            #expect(card.tagLink.frame.width > 40)
            #expect(card.content.headerTag == "春天/花")
            #expect(card.reader.string == "雨后 海棠 #散步")
            #expect(card.tagLink.attributedTitle.string == "春天 / 花")
            #expect(card.tagLink.frame.minX >= card.stamp.frame.maxX)
            card.tagLink.performClick(nil)
            #expect(view.section == .tag("春天/花"))
            #expect(view.composer.text == "#春天/花\n\n")
            view.beginEdit(try view.store.note(id))
            #expect(view.editor?.text == body)
            view.escape()
            try view.store.save("新正文 #春天/花", id: id, key: "edit:\(id)")
            try view.reload()
            #expect(view.entry(0).headerTag == nil)
            #expect(view.entry(0).text.string == "新正文 #春天/花")
            card.bind(view, view.notes[0], view.entry(0))
            #expect(card.tagLink.superview == nil)
            try view.store.save("#春天/花", id: id, key: "edit:\(id)")
            try view.reload()
            #expect(view.entry(0).text.string == "#春天/花")
        }
    }

    @Test func largeTagTreeUsesVisibleRows() throws {
        try window { view, w in
            try view.store.save((1...1000).map { "#春天/分支\($0)" }.joined(separator: " "))
            view.refreshStats()
            w.layoutIfNeeded()
            let sidebar = view.sidebar!
            let table = sidebar.table
            let count = table.numberOfRows
            #expect(count > 1000)
            table.layoutSubtreeIfNeeded()
            let visible = table.rows(in: table.visibleRect)
            #expect(visible.length > 0 && visible.length < 60)
            for index in visible.location..<NSMaxRange(visible) {
                _ = table.view(atColumn: 0, row: index, makeIfNecessary: true)
            }
            var realized = 0
            table.enumerateAvailableRowViews { _, _ in realized += 1 }
            #expect(realized > 0 && realized < 60)
            sidebar.toggleBranch("春天")
            #expect(table.numberOfRows == count - 1001)
            sidebar.toggleBranch("春天")
            #expect(table.numberOfRows == count)
            view.navigate(.tag("春天"))
            #expect(view.stats.tags["春天"] == 48)
            #expect(view.notes.count == Workspace.firstPage)
            #expect(view.composer.height > 92)
            view.navigate(.all)
            #expect(view.composer.height == 92)
        }
    }
}
