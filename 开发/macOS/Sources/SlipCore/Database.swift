import Foundation
import SQLite3

package struct SlipError: LocalizedError {
    package let errorDescription: String?
    package init(_ reason: String) { errorDescription = reason }
}

enum Value {
    case int(Int64)
    case string(String)
    case blob(Data)
}

struct Row {
    let stmt: OpaquePointer
    func number(_ i: Int32 = 0) -> Int64 { sqlite3_column_int64(stmt, i) }
    func text(_ i: Int32 = 0) -> String {
        guard let ptr = sqlite3_column_text(stmt, i) else { return "" }
        return String(
            decoding: UnsafeBufferPointer(start: ptr, count: Int(sqlite3_column_bytes(stmt, i))), as: UTF8.self)
    }
    func bytes(_ i: Int32 = 0) -> Data {
        guard let ptr = sqlite3_column_blob(stmt, i) else { return Data() }
        return Data(bytes: ptr, count: Int(sqlite3_column_bytes(stmt, i)))
    }
}

// SQLite stores the SQL text. The Windows backup reader compares it verbatim.
let schema = """
    CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY,body TEXT NOT NULL,created INTEGER NOT NULL,pin INTEGER NOT NULL DEFAULT 0,trash INTEGER NOT NULL DEFAULT 0);
    CREATE INDEX IF NOT EXISTS timeline ON notes(trash,pin DESC,created DESC,id DESC);
    CREATE TABLE IF NOT EXISTS tags(tag TEXT,note INTEGER REFERENCES notes(id),PRIMARY KEY(tag,note));
    CREATE INDEX IF NOT EXISTS by_note ON tags(note);
    CREATE TABLE IF NOT EXISTS images(id INTEGER PRIMARY KEY AUTOINCREMENT,png BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS drafts(name TEXT PRIMARY KEY,body TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS favorites(tag TEXT PRIMARY KEY);
    PRAGMA user_version=1; PRAGMA application_id=1397508432;
    """

final class Database {
    let handle: OpaquePointer
    var error: SlipError { SlipError(String(cString: sqlite3_errmsg(handle))) }

    init(_ path: String, readOnly: Bool = false) throws {
        var db: OpaquePointer?
        let flags = readOnly ? SQLITE_OPEN_READONLY : SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE
        guard sqlite3_open_v2(path, &db, flags, nil) == SQLITE_OK, let db else {
            let reason = String(cString: sqlite3_errmsg(db))
            sqlite3_close(db)
            throw SlipError("无法打开数据库 · " + reason)
        }
        handle = db
        sqlite3_busy_timeout(db, 2000)
        try execute("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")
        let rc = sqlite3_create_function_v2(
            db, "review_rank", 2, SQLITE_UTF8 | SQLITE_DETERMINISTIC, nil,
            { ctx, _, argv in
                guard let argv else { return }
                let seed = UInt64(bitPattern: sqlite3_value_int64(argv[1]))
                var x = UInt64(bitPattern: sqlite3_value_int64(argv[0])) &+ (seed &* 0x9e37_79b9_7f4a_7c15)
                x = (x ^ (x >> 30)) &* 0xbf58_476d_1ce4_e5b9
                x = (x ^ (x >> 27)) &* 0x94d0_49bb_1331_11eb
                sqlite3_result_int64(ctx, Int64(bitPattern: x ^ (x >> 31)))
            }, nil, nil, nil)
        guard rc == SQLITE_OK else { throw error }
    }

    deinit { sqlite3_close(handle) }

    func execute(_ sql: String) throws {
        guard sqlite3_exec(handle, sql, nil, nil, nil) == SQLITE_OK else { throw error }
    }

    func query<T>(_ sql: String, _ params: [Value] = [], _ transform: (Row) throws -> T) throws -> [T] {
        var raw: OpaquePointer?
        guard sqlite3_prepare_v2(handle, sql, -1, &raw, nil) == SQLITE_OK, let stmt = raw else { throw error }
        defer { sqlite3_finalize(stmt) }
        let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
        for (offset, param) in params.enumerated() {
            let i = Int32(offset + 1)
            let rc: Int32
            switch param {
            case .int(let n): rc = sqlite3_bind_int64(stmt, i, n)
            case .string(let s): rc = sqlite3_bind_text(stmt, i, s, Int32(s.utf8.count), transient)
            case .blob(let data):
                rc = data.withUnsafeBytes {
                    sqlite3_bind_blob64(stmt, i, $0.baseAddress, UInt64($0.count), transient)
                }
            }
            guard rc == SQLITE_OK else { throw error }
        }
        var result: [T] = []
        while true {
            switch sqlite3_step(stmt) {
            case SQLITE_ROW: result.append(try transform(Row(stmt: stmt)))
            case SQLITE_DONE: return result
            default: throw error
            }
        }
    }

    @discardableResult func run(_ sql: String, _ params: [Value] = []) throws -> Int {
        _ = try query(sql, params) { _ in () }
        return Int(sqlite3_changes(handle))
    }

    func scalar(_ sql: String, _ params: [Value] = []) throws -> Int64 {
        try query(sql, params) { $0.number() }.first ?? 0
    }

    func transaction<T>(_ work: () throws -> T) throws -> T {
        try execute("BEGIN IMMEDIATE")
        do {
            let result = try work()
            try execute("COMMIT")
            return result
        } catch {
            try? execute("ROLLBACK")
            throw error
        }
    }

    private func definition() throws -> [String] {
        try query("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY name")
        { $0.text() }
    }

    func validate(initialize: Bool = false) throws {
        let id = try scalar("PRAGMA application_id")
        let version = try scalar("PRAGMA user_version")
        if initialize, id == 0, version == 0, try scalar("SELECT count(*) FROM sqlite_master") == 0 {
            try transaction { try execute(schema) }
            return
        }
        guard id == 1_397_508_432, version == 1 else { throw SlipError("无法识别的轻笺数据库版本") }
        let model = try Database(":memory:")
        try model.execute(schema)
        guard try definition() == model.definition() else { throw SlipError("轻笺数据库结构不匹配") }
        if !initialize {
            guard try query("PRAGMA integrity_check", [], { $0.text() }) == ["ok"],
                try query("PRAGMA foreign_key_check", [], { $0.text() }).isEmpty
            else {
                throw SlipError("备份损坏或缺少关联数据")
            }
        }
    }
}
