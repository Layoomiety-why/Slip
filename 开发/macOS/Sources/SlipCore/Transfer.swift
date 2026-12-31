import Foundation
import SQLite3

extension Database {
    fileprivate static func checked(_ url: URL) throws -> Database {
        let source = try Database(url.path, readOnly: true)
        // Validate and copy the same read snapshot, including any committed WAL pages.
        try source.execute("BEGIN")
        try source.validate()
        return source
    }

    fileprivate func copy(into dest: Database) throws {
        guard let transfer = sqlite3_backup_init(dest.handle, "main", handle, "main") else { throw dest.error }
        let status = sqlite3_backup_step(transfer, -1)
        // Finishing an incomplete backup rolls back the destination transaction.
        let finished = sqlite3_backup_finish(transfer)
        guard status == SQLITE_DONE, finished == SQLITE_OK else { throw dest.error }
    }
}

extension SQLiteStore {
    package static func inspect(_ url: URL) throws -> (notes: Int64, images: Int64) {
        let src = try Database.checked(url)
        return try (
            src.scalar("SELECT count(*) FROM notes WHERE trash=0"), src.scalar("SELECT count(*) FROM images")
        )
    }

    package func backup(in folder: URL) throws -> URL {
        let files = FileManager.default
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        let dest = folder.appendingPathComponent(
            "Slip-\(Dates.day.string(from: Date()))-\(UUID().uuidString).sqlite3")
        let temp = dest.appendingPathExtension("pending")
        defer { try? files.removeItem(at: temp) }
        try db.copy(into: Database(temp.path))
        _ = try Database.checked(temp)
        try files.moveItem(at: temp, to: dest)
        return dest
    }

    package func restore(_ url: URL) throws -> URL {
        let current = directory.appendingPathComponent("slip.sqlite3")
        let sourceID = try FileManager.default.attributesOfItem(atPath: url.path)
        let destID = try FileManager.default.attributesOfItem(atPath: current.path)
        guard
            sourceID[.systemFileNumber] as? NSNumber != destID[.systemFileNumber] as? NSNumber
                || sourceID[.systemNumber] as? NSNumber != destID[.systemNumber] as? NSNumber
        else {
            throw SlipError("请选择当前数据库以外的备份")
        }
        let source = try Database.checked(url)
        let safety = try backup(in: directory.appendingPathComponent("Backups"))
        try source.copy(into: db)
        return safety
    }

    package func export(_ ids: [Int64], in folder: URL) throws -> URL {
        guard !ids.isEmpty else { throw SlipError("没有可导出的笔记") }
        let files = FileManager.default
        let name = "轻笺-\(Dates.day.string(from: Date()))-\(UUID().uuidString.prefix(8))"
        let temp = folder.appendingPathComponent("." + name)
        let root = folder.appendingPathComponent(name)
        try files.createDirectory(at: temp, withIntermediateDirectories: true)
        defer { try? files.removeItem(at: temp) }
        let file = temp.appendingPathComponent("笔记.md")
        try Data().write(to: file)
        let output = try FileHandle(forWritingTo: file)
        var written = Set<Int64>()
        for id in ids {
            let entry = try note(id)
            let text = NSMutableString(string: entry.body)
            for ref in Markdown(entry.body).images.reversed() {
                guard let key = Int64(ref.value) else { continue }
                let path = "images/\(key).png"
                if written.insert(key).inserted {
                    try files.createDirectory(
                        at: temp.appendingPathComponent("images"), withIntermediateDirectories: true)
                    try image(key).write(to: temp.appendingPathComponent(path))
                }
                let token = text.substring(with: ref.range)
                let value =
                    token.hasPrefix("!")
                    ? token.replacingOccurrences(of: "(slip:\(ref.value))", with: "(\(path))") : "![图片](\(path))"
                text.replaceCharacters(in: ref.range, with: value)
            }
            try output.write(contentsOf: Data("## \(entry.stamp)\n\n\(text)\n\n---\n\n".utf8))
        }
        try output.synchronize()
        try output.close()
        try files.moveItem(at: temp, to: root)
        return root.appendingPathComponent("笔记.md")
    }
}
