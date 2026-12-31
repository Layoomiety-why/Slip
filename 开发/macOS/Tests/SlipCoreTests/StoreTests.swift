import Foundation
import Testing

@testable import SlipCore

@Test func tags() {
    let md = Markdown(
        """
        # 标题
        #中国/读书 #中国/读书 #中国/写作/2-3_ok `#ignore` 🔆（#通勤）#不算 #a//b
        [网页 #ignore](https://test/#tag) ![图 #ignore](slip:12) [slip:13]
        ```swift
        #skip
        ```

            #ignore
        ~~~
        #skip
        ~~~
        """)
    #expect(md.hierarchy == ["中国", "中国/读书", "中国/写作", "中国/写作/2-3_ok", "通勤"])
    #expect(md.images.map(\.value) == ["12", "13"])
    #expect(Markdown("🙂 #中国/").completion(at: 7)?.value == "中国/")
    #expect(Markdown("`#hi`").completion(at: 4) == nil)
}

private func temporary(_ test: (URL) throws -> Void) throws {
    let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    try test(root)
}

@Test func pagingAndTrash() throws {
    try temporary { root in
        let db = try SQLiteStore(root)
        let now = Date()
        for i in 1...42 { try db.save("#计划/明天 #计划/今天 \(i)", now: now) }
        try db.pin(1)
        let rows = try [0, 20, 40].flatMap { try db.page(offset: $0) }
        #expect(rows.map(\.id) == [1] + Array((2...42).reversed()).map(Int64.init))
        #expect(try db.stats().tags["计划"] == 42)
        #expect(try db.stats().days == 1)
        #expect(try db.ids().count == 42)
        #expect(throws: SlipError.self) { try db.trash([1, 100]) }
        #expect(try db.ids().count == 42)
        try db.trash([1, 2])
        var trash = Query()
        trash.trash = true
        #expect(try db.ids(trash) == [1, 2])
        try db.trash([1], restore: true)
        #expect(try db.page().first?.id == 1)
    }
}

@Test func walk() throws {
    try temporary { root in
        let db = try SQLiteStore(root)
        #expect(try db.walk(seed: 2, avoiding: []).isEmpty)
        #expect(try db.db.scalar("SELECT review_rank(0,1)") == -2_152_535_657_050_944_081)
        for i in 1...8 { try db.save("第\(i)条") }
        try db.trash([8])
        let a = try db.walk(seed: 13, avoiding: []).map(\.id)
        #expect(a.count == 5)
        #expect(try db.walk(seed: 13, avoiding: []).map(\.id) == a)
        let b = try db.walk(seed: 17, avoiding: a).map(\.id)
        #expect(b.count == 2)
        #expect(Set(a + b) == Set(1...7))
        try db.trash(b)
        #expect(try db.walk(seed: 22, avoiding: a).isEmpty)
    }
}

@Test func renameAndSearch() throws {
    try temporary { root in
        let db = try SQLiteStore(root)
        let today = Dates.day.string(from: Date())
        let id = try db.save("Hello 世界 #项目/A #项目2 " + "`#项目` [看 #项目](file) ![截图](slip:1)")
        try db.save("hello #项目/A")
        try db.favorite("项目/A")
        try db.writeDraft("new:项目", "#项目 #项目/A")
        try db.rename("项目", to: "工作")
        #expect(try db.note(id).body == "Hello 世界 #工作/A #项目2 `#项目` [看 #项目](file) ![截图](slip:1)")
        #expect(try db.stats().favorites == ["工作/A"])
        #expect(try db.draft("new:工作") == "#工作 #工作/A")
        var q = Query()
        q.search = "#工作/a hello 世界 \(today)..2000-01-01"
        q.week = true
        q.photos = true
        #expect(try db.ids(q) == [id])
        q.tag = "其他"
        #expect(try db.ids(q).isEmpty)
        try db.writeDraft("new:目标", "别覆盖")
        #expect(throws: SlipError.self) { try db.rename("工作", to: "目标") }
        #expect(try db.draft("new:目标") == "别覆盖")
        #expect(try db.stats().tags["工作"] == 2)
    }
}

private let pixel = Data(
    base64Encoded: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")!

@Test func windowsRoundTrip() throws {
    try temporary { root in
        let rust = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent(
            "../../../src/storage/mod.rs")
        let script = try String(contentsOf: rust, encoding: .utf8).components(
            separatedBy: "pub const SCHEMA:&str=\"")[1].components(separatedBy: "\";")[0]
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let url = root.appendingPathComponent("slip.sqlite3")
        do {
            let original = try Database(url.path)
            try original.execute(script)
            try original.execute("INSERT INTO notes VALUES(1,'原文',1700000000123,1,0)")
        }
        do {
            let db = try SQLiteStore(root)
            #expect(try db.db.scalar("PRAGMA foreign_keys") == 1)
            #expect(throws: SlipError.self) { _ = try SQLiteStore(root) }
            let key = try db.addImage(pixel)
            try db.writeDraft("edit:1", "原文修改")
            try db.save("#生活/随想\n![图片](slip:\(key))", id: 1, key: "edit:1")
            try db.favorite("生活")
            try db.trash([db.save("删除")])
            try db.writeDraft("new:", "保留草稿")
        }
        let db = try SQLiteStore(root)
        let backup = try db.backup(in: root)
        let sql = "SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY name"
        let model = try Database(":memory:")
        try model.execute(script)
        let empty = try SQLiteStore(root.appendingPathComponent("空目录"))
        #expect(try empty.db.query(sql, [], { $0.text() }) == model.query(sql, [], { $0.text() }))
        let safety = try empty.restore(backup)
        #expect(try SQLiteStore.inspect(safety).notes == 0)
        #expect(try empty.stats().favorites == ["生活"])
        #expect(try empty.draft("new:") == "保留草稿")
        #expect(try empty.draft("edit:1") == nil)
        #expect(try empty.image(1) == pixel)
        #expect(try empty.note(1).created == 1_700_000_000_123)
        #expect(try empty.note(1).pinned)
        #expect(try empty.ids() == [1])
        try empty.trash([2], restore: true)
        let md = try empty.export([1, 2], in: root)
        #expect(try String(contentsOf: md, encoding: .utf8).contains("![图片](images/1.png)"))
        #expect(
            try Data(contentsOf: md.deletingLastPathComponent().appendingPathComponent("images/1.png")) == pixel)
        let before = try empty.page()
        let bad = root.appendingPathComponent("bad")
        try Data("broken".utf8).write(to: bad)
        #expect(throws: SlipError.self) { _ = try empty.restore(bad) }
        #expect(throws: SlipError.self) {
            _ = try empty.restore(empty.directory.appendingPathComponent("slip.sqlite3"))
        }
        try Database(backup.path).execute("DROP INDEX timeline")
        #expect(throws: SlipError.self) { _ = try empty.restore(backup) }
        #expect(try empty.page() == before)
    }
}

@Test func rejectedLibrariesAndSafetyCopy() throws {
    try temporary { root in
        let db = try SQLiteStore(root)
        let first = try db.save("本地原文")
        let source = try db.backup(in: root)
        try db.save("保护这次编辑", id: first, key: "edit:1")
        try db.writeDraft("new:读书", "未提交")
        let safety = try db.restore(source)
        #expect(try db.note(first).body == "本地原文")
        _ = try db.restore(safety)
        #expect(try db.note(first).body == "保护这次编辑")
        #expect(try db.draft("new:读书") == "未提交")
        for sql in [
            "PRAGMA application_id=111", "PRAGMA user_version=2",
            "PRAGMA foreign_keys=OFF; INSERT INTO tags VALUES('失效',777)",
        ] {
            let bad = try db.backup(in: root)
            try Database(bad.path).execute(sql)
            #expect(throws: SlipError.self) { _ = try db.restore(bad) }
            #expect(try db.note(first).body == "保护这次编辑")
        }
        let other = root.appendingPathComponent("foreign")
        try FileManager.default.createDirectory(at: other, withIntermediateDirectories: true)
        let path = other.appendingPathComponent("slip.sqlite3").path
        try Database(path).execute("CREATE TABLE items(id TEXT)")
        #expect(throws: SlipError.self) { _ = try SQLiteStore(other) }
        #expect(try Database(path, readOnly: true).scalar("PRAGMA application_id") == 0)
    }
}

@Test func directoryPriorityAndTagBoundaries() throws {
    #expect(
        try SQLiteStore.location(environment: ["SLIP_DATA_DIR": "/tmp/one"], custom: "/tmp/two").path == "/tmp/one"
    )
    #expect(try SQLiteStore.location(environment: [:], custom: "/tmp/two").path == "/tmp/two")
    #expect(
        try SQLiteStore.location(environment: [:], custom: nil).path.hasSuffix("/Library/Application Support/Slip")
    )
    let doc = Markdown("**#甲/乙** __#甲/丙__，#中文 #bad/ /#bad abc#not\n`#代码`\n~~~\n#不改\n~~~\n[#不改](https://a/#x)")
    #expect(doc.hierarchy == ["甲", "甲/乙", "甲/丙", "中文"])
    #expect(doc.renamed(from: "甲", to: "新").contains("**#新/乙** __#新/丙__"))
}
