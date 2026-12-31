import Foundation
import SQLite3

package struct Note: Identifiable, Equatable {
    package let id: Int64
    package let body: String
    package let created: Int64
    package let pinned: Bool
    package var stamp: String { Dates.stamp.string(from: Date(timeIntervalSince1970: Double(created) / 1000)) }
}

package struct Stats {
    package var count = 0, days = 0
    package var tags: [String: Int] = [:], heat: [String: Int] = [:]
    package var favorites: [String] = []
    package init() {}
}

package enum Dates {
    private static func format(_ pattern: String) -> DateFormatter {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = pattern
        return f
    }
    package static let day = format("yyyy-MM-dd")
    static let stamp = format("yyyy-MM-dd HH:mm")
    package static func millis(_ date: Date) -> Int64 { Int64(date.timeIntervalSince1970 * 1000) }
    static var monday: Int64 {
        var cal = Calendar(identifier: .gregorian)
        cal.firstWeekday = 2
        return millis(cal.dateInterval(of: .weekOfYear, for: Date())!.start)
    }
}

package struct Query {
    package var tag = "", day = "", search = ""
    package var trash = false, photos = false, week = false
    package var seed: Int64?
    package var exclude: [Int64] = []
    package init() {}

    func sql() -> (String, [Value]) {
        var sql = " FROM notes WHERE trash=?"
        var args: [Value] = [.int(trash ? 1 : 0)]
        let date = "date(created/1000,'unixepoch','localtime')"
        if !tag.isEmpty {
            sql += " AND id IN (SELECT note FROM tags WHERE tag=?)"
            args.append(.string(tag))
        }
        if !day.isEmpty {
            sql += " AND \(date)=?"
            args.append(.string(day))
        }
        if week {
            sql += " AND created>=?"
            args.append(.int(Dates.monday))
        }
        if photos { sql += " AND (instr(body,'](slip:')>0 OR instr(body,'[slip:')>0)" }
        for word in search.split(whereSeparator: \.isWhitespace).map(String.init) {
            let pair = word.components(separatedBy: "..")
            if word.hasPrefix("#"), word.count > 1 {
                sql += " AND id IN (SELECT note FROM tags WHERE tag=? COLLATE NOCASE)"
                args.append(.string(String(word.dropFirst())))
            } else if pair.count == 2,
                pair.allSatisfy({ s in
                    guard s.count == 10, let d = Dates.day.date(from: s) else { return false }
                    return Dates.day.string(from: d) == s
                })
            {
                sql += " AND \(date) BETWEEN ? AND ?"
                args += pair.sorted().map(Value.string)
            } else {
                sql += " AND instr(lower(body),lower(?))>0"
                args.append(.string(word))
            }
        }
        if !exclude.isEmpty {
            sql += " AND id NOT IN (" + Array(repeating: "?", count: exclude.count).joined(separator: ",") + ")"
            args += exclude.map(Value.int)
        }
        if let seed {
            sql += " ORDER BY review_rank(id,?),id"
            args.append(.int(seed))
        } else {
            sql += " ORDER BY pin DESC,created DESC,id DESC"
        }
        return (sql, args)
    }
}

private final class LibraryLock {
    let fd: Int32
    init(_ path: String) throws {
        fd = open(path, O_RDWR | O_CREAT | O_CLOEXEC, 0o600)
        guard fd >= 0 else { throw SlipError("数据目录不可写") }
        guard flock(fd, LOCK_EX | LOCK_NB) == 0 else {
            throw SlipError("笔记库正在使用中，请先关闭其他轻笺窗口")
        }
    }
    deinit { if fd >= 0 { close(fd) } }
}

package final class SQLiteStore {
    package let directory: URL
    private let lock: LibraryLock
    let db: Database

    package static func location(
        environment: [String: String] = ProcessInfo.processInfo.environment,
        custom: String? = UserDefaults.standard.string(forKey: "dataDirectory")
    ) throws -> URL {
        if let path = [environment["SLIP_DATA_DIR"], custom].compactMap({ $0 }).first(where: { !$0.isEmpty }) {
            let expanded = (path as NSString).expandingTildeInPath
            guard expanded.hasPrefix("/") else { throw SlipError("请使用数据目录的绝对路径") }
            return URL(fileURLWithPath: expanded, isDirectory: true)
        }
        return FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(
            "Library/Application Support/Slip")
    }

    package init(_ directory: URL) throws {
        self.directory = directory
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        lock = try LibraryLock(directory.appendingPathComponent("slip.lock").path)
        db = try Database(directory.appendingPathComponent("slip.sqlite3").path)
        try db.validate(initialize: true)
    }

    package func page(_ q: Query = Query(), limit: Int = 20, offset: Int = 0) throws -> [Note] {
        let (sql, args) = q.sql()
        return try db.query(
            "SELECT id,body,created,pin" + sql + " LIMIT ? OFFSET ?",
            args + [.int(Int64(limit)), .int(Int64(offset))]
        ) {
            Note(id: $0.number(), body: $0.text(1), created: $0.number(2), pinned: $0.number(3) != 0)
        }
    }

    package func ids(_ q: Query = Query()) throws -> [Int64] {
        let (sql, args) = q.sql()
        return try db.query("SELECT id" + sql, args) { $0.number() }
    }

    package func walk(seed: Int64, avoiding previous: [Int64]) throws -> [Note] {
        var q = Query()
        q.seed = seed
        q.exclude = previous
        return try page(q, limit: 5)
    }

    package func note(_ id: Int64) throws -> Note {
        guard
            let note = try db.query(
                "SELECT body,created,pin FROM notes WHERE id=?", [.int(id)],
                {
                    Note(id: id, body: $0.text(), created: $0.number(1), pinned: $0.number(2) != 0)
                }
            ).first
        else { throw SlipError("笔记不存在") }
        return note
    }

    @discardableResult package func save(
        _ body: String, id: Int64? = nil, key: String = "new:", now: Date = Date()
    ) throws -> Int64 {
        let content = body.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !content.isEmpty else { throw SlipError("请输入内容") }
        return try db.transaction {
            let target: Int64
            if let id {
                guard
                    try db.run("UPDATE notes SET body=? WHERE id=? AND trash=0", [.string(content), .int(id)]) == 1
                else { throw SlipError("原笔记不存在或已删除") }
                target = id
            } else {
                try db.run(
                    "INSERT INTO notes(body,created) VALUES(?,?)", [.string(content), .int(Dates.millis(now))])
                target = sqlite3_last_insert_rowid(db.handle)
            }
            try index(target, content)
            try writeDraft(key, "")
            return target
        }
    }

    private func index(_ id: Int64, _ body: String) throws {
        try db.run("DELETE FROM tags WHERE note=?", [.int(id)])
        for tag in Markdown(body).hierarchy {
            try db.run("INSERT INTO tags VALUES(?,?)", [.string(tag), .int(id)])
        }
    }

    package func writeDraft(_ key: String, _ text: String) throws {
        if text.isEmpty {
            try db.run("DELETE FROM drafts WHERE name=?", [.string(key)])
        } else {
            try db.run("INSERT OR REPLACE INTO drafts VALUES(?,?)", [.string(key), .string(text)])
        }
    }

    package func draft(_ key: String) throws -> String? {
        try db.query("SELECT body FROM drafts WHERE name=?", [.string(key)]) { $0.text() }.first
    }

    package func addImage(_ png: Data) throws -> Int64 {
        try db.run("INSERT INTO images(png) VALUES(?)", [.blob(png)])
        return sqlite3_last_insert_rowid(db.handle)
    }

    package func image(_ id: Int64) throws -> Data {
        guard let data = try db.query("SELECT png FROM images WHERE id=?", [.int(id)], { $0.bytes() }).first else {
            throw SlipError("找不到图片 \(id)")
        }
        return data
    }

    package func pin(_ id: Int64) throws { try db.run("UPDATE notes SET pin=1-pin WHERE id=?", [.int(id)]) }

    package func trash(_ ids: [Int64], restore: Bool = false) throws {
        try db.transaction {
            for id in ids {
                guard
                    try db.run(
                        "UPDATE notes SET trash=1-trash WHERE id=? AND trash=?", [.int(id), .int(restore ? 1 : 0)])
                        == 1
                else {
                    throw SlipError("笔记已变化，本次未修改任何笔记")
                }
            }
        }
    }

    package func favorite(_ tag: String) throws {
        try db.transaction {
            if try db.run("DELETE FROM favorites WHERE tag=?", [.string(tag)]) == 0 {
                try db.run("INSERT INTO favorites VALUES(?)", [.string(tag)])
            }
        }
    }

    package func rename(_ old: String, to new: String) throws {
        guard Markdown.valid(new) else { throw SlipError("请填写完整标签路径，不含井号和空格") }
        guard old != new else { return }
        func renamed(_ path: String) -> String { Markdown.rename(path, from: old, to: new) }
        try db.transaction {
            let notes = try db.query("SELECT id,body FROM notes JOIN tags ON note=id WHERE tag=?", [.string(old)])
            { ($0.number(), $0.text(1)) }
            for (id, body) in notes {
                let result = Markdown(body).renamed(from: old, to: new)
                try db.run("UPDATE notes SET body=? WHERE id=?", [.string(result), .int(id)])
                try index(id, result)
            }
            let favorites = try db.query("SELECT tag FROM favorites") { $0.text() }
            try db.run("DELETE FROM favorites")
            for tag in Set(favorites.map(renamed)) {
                try db.run("INSERT INTO favorites VALUES(?)", [.string(tag)])
            }
            let drafts = try db.query("SELECT name,body FROM drafts") { ($0.text(), $0.text(1)) }
            try db.run("DELETE FROM drafts")
            for (key, body) in drafts {
                let dest = key.hasPrefix("new:") ? "new:" + renamed(String(key.dropFirst(4))) : key
                guard try draft(dest) == nil else { throw SlipError("目标标签也有草稿，请先整理草稿再改名") }
                try writeDraft(dest, Markdown(body).renamed(from: old, to: new))
            }
        }
    }

    package func stats() throws -> Stats {
        var s = Stats()
        let cal = Calendar(identifier: .gregorian)
        let today = cal.startOfDay(for: Date())
        let (count, first) = try db.query("SELECT count(*),min(created) FROM notes WHERE trash=0") {
            (Int($0.number()), $0.number(1))
        }[0]
        s.count = count
        if count > 0 {
            let day = cal.startOfDay(for: Date(timeIntervalSince1970: Double(first) / 1000))
            s.days = max(1, (cal.dateComponents([.day], from: day, to: today).day ?? 0) + 1)
        }
        _ = try db.query("SELECT tag,count(*) FROM tags JOIN notes ON id=note WHERE trash=0 GROUP BY tag") {
            s.tags[$0.text()] = Int($0.number(1))
        }
        let start = cal.date(byAdding: .day, value: -84, to: today)!
        _ = try db.query(
            "SELECT date(created/1000,'unixepoch','localtime'),count(*) FROM notes WHERE trash=0 AND created>=? GROUP BY 1",
            [.int(Dates.millis(start))]
        ) { s.heat[$0.text()] = Int($0.number(1)) }
        s.favorites = try db.query("SELECT tag FROM favorites ORDER BY tag") { $0.text() }
        return s
    }
}
