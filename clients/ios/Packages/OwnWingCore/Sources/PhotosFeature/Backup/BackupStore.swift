#if os(iOS)
import Foundation
import SQLite3
import PhotosCore

/// What the phone remembers about its backup, in a small SQLite file in Application Support
/// (kept out of iCloud backups): one row per photo, one per chunk on its way, and a few values
/// (the PhotoKit change token, the device id). Readable from the background session's delegate,
/// whichever thread it calls on.
final class BackupStore: @unchecked Sendable {
    struct Item: Hashable, Sendable {
        var key: String
        var state: BackupItemState
        var kind: String
        var created: Double?
        /// The NAS has it but this phone didn't send it ("Already on Photos").
        var matched = false
        var checked = false
        var attempts = 0
        var nextTry: Double = 0
        var error: String?
        var bytes: Int64 = 0
        var serverAsset: Int64?
        var name: String?
        var updated: Double = 0
        /// Left out by the person (Needs a look › Don't back up this one): stays skipped.
        var ignored = false
        /// Sent as the original whatever the Edited setting says (Needs a look › Back up the original).
        var original = false
        /// Backed up, then deleted in Photos (the server's `gone`): "trash:<asset id>", "deleted" or "missing".
        var gone: String?
        /// "Back up again" after it was deleted in Photos: the next manifest says so.
        var again = false
    }

    struct Chunk: Hashable, Sendable {
        var upload: String
        var index: Int
        var key: String
        var file: String
        /// queued (file cut, task not started), sent (task running), done
        var state: String
    }

    private var db: OpaquePointer?
    private let lock = NSLock()
    let folder: URL

    static func defaultFolder() -> URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("PhotosBackup", isDirectory: true)
    }

    init(folder: URL = BackupStore.defaultFolder()) {
        self.folder = folder
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var u = folder
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? u.setResourceValues(values)
        let path = folder.appendingPathComponent("backup.sqlite").path
        if sqlite3_open_v2(path, &db, SQLITE_OPEN_CREATE | SQLITE_OPEN_READWRITE | SQLITE_OPEN_FULLMUTEX, nil) != SQLITE_OK { db = nil }
        exec("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")
        exec("""
        CREATE TABLE IF NOT EXISTS item (
          key TEXT PRIMARY KEY, state TEXT NOT NULL, kind TEXT NOT NULL, created REAL, matched INTEGER NOT NULL DEFAULT 0,
          checked INTEGER NOT NULL DEFAULT 0, attempts INTEGER NOT NULL DEFAULT 0, next_try REAL NOT NULL DEFAULT 0,
          error TEXT, bytes INTEGER NOT NULL DEFAULT 0, server_asset INTEGER, name TEXT, updated REAL NOT NULL DEFAULT 0);
        CREATE INDEX IF NOT EXISTS item_state ON item(state, created);
        CREATE TABLE IF NOT EXISTS chunk (
          upload TEXT NOT NULL, idx INTEGER NOT NULL, key TEXT NOT NULL, file TEXT NOT NULL, state TEXT NOT NULL,
          PRIMARY KEY (upload, idx));
        CREATE INDEX IF NOT EXISTS chunk_key ON chunk(key);
        CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v BLOB);
        CREATE TABLE IF NOT EXISTS hash (
          key TEXT NOT NULL, resource TEXT NOT NULL, modified REAL, size INTEGER NOT NULL, sha256 TEXT NOT NULL,
          PRIMARY KEY (key, resource));
        """)
        // added with Needs a look's fixes (fails harmlessly once the columns exist)
        exec("ALTER TABLE item ADD COLUMN ignored INTEGER NOT NULL DEFAULT 0")
        exec("ALTER TABLE item ADD COLUMN original INTEGER NOT NULL DEFAULT 0")
        // added with "Deleted in Photos"
        exec("ALTER TABLE item ADD COLUMN gone TEXT")
        exec("ALTER TABLE item ADD COLUMN again INTEGER NOT NULL DEFAULT 0")
    }

    deinit { sqlite3_close(db) }

    /// Where exported files and cut chunks wait.
    var staging: URL {
        let u = folder.appendingPathComponent("staging", isDirectory: true)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }

    // MARK: low level

    @discardableResult
    private func exec(_ sql: String) -> Bool {
        lock.lock(); defer { lock.unlock() }
        return sqlite3_exec(db, sql, nil, nil, nil) == SQLITE_OK
    }

    private enum Arg { case text(String?), int(Int64?), real(Double?), blob(Data?) }

    private static let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

    private func bind(_ st: OpaquePointer?, _ args: [Arg]) {
        for (i, a) in args.enumerated() {
            let n = Int32(i + 1)
            switch a {
            case .text(let s): if let s { sqlite3_bind_text(st, n, s, -1, BackupStore.transient) } else { sqlite3_bind_null(st, n) }
            case .int(let v): if let v { sqlite3_bind_int64(st, n, v) } else { sqlite3_bind_null(st, n) }
            case .real(let v): if let v { sqlite3_bind_double(st, n, v) } else { sqlite3_bind_null(st, n) }
            case .blob(let d):
                if let d { _ = d.withUnsafeBytes { sqlite3_bind_blob(st, n, $0.baseAddress, Int32(d.count), BackupStore.transient) } } else { sqlite3_bind_null(st, n) }
            }
        }
    }

    @discardableResult
    private func run(_ sql: String, _ args: [Arg] = []) -> Int {
        lock.lock(); defer { lock.unlock() }
        var st: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &st, nil) == SQLITE_OK else { return 0 }
        defer { sqlite3_finalize(st) }
        bind(st, args)
        _ = sqlite3_step(st)
        return Int(sqlite3_changes(db))
    }

    private func rows<T>(_ sql: String, _ args: [Arg] = [], _ read: (OpaquePointer?) -> T) -> [T] {
        lock.lock(); defer { lock.unlock() }
        var st: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &st, nil) == SQLITE_OK else { return [] }
        defer { sqlite3_finalize(st) }
        bind(st, args)
        var out: [T] = []
        while sqlite3_step(st) == SQLITE_ROW { out.append(read(st)) }
        return out
    }

    private static func text(_ st: OpaquePointer?, _ i: Int32) -> String? {
        guard sqlite3_column_type(st, i) != SQLITE_NULL, let c = sqlite3_column_text(st, i) else { return nil }
        return String(cString: c)
    }
    private static func int(_ st: OpaquePointer?, _ i: Int32) -> Int64? {
        sqlite3_column_type(st, i) == SQLITE_NULL ? nil : sqlite3_column_int64(st, i)
    }
    private static func real(_ st: OpaquePointer?, _ i: Int32) -> Double? {
        sqlite3_column_type(st, i) == SQLITE_NULL ? nil : sqlite3_column_double(st, i)
    }

    private static let itemColumns = "key, state, kind, created, matched, checked, attempts, next_try, error, bytes, server_asset, name, updated, ignored, original, gone, again"
    private static func readItem(_ st: OpaquePointer?) -> Item {
        Item(key: text(st, 0) ?? "", state: BackupItemState(rawValue: text(st, 1) ?? "") ?? .queued, kind: text(st, 2) ?? "photo",
             created: real(st, 3), matched: int(st, 4) == 1, checked: int(st, 5) == 1, attempts: Int(int(st, 6) ?? 0),
             nextTry: real(st, 7) ?? 0, error: text(st, 8), bytes: int(st, 9) ?? 0, serverAsset: int(st, 10), name: text(st, 11), updated: real(st, 12) ?? 0,
             ignored: int(st, 13) == 1, original: int(st, 14) == 1, gone: text(st, 15), again: int(st, 16) == 1)
    }

    // MARK: values

    func value(_ k: String) -> Data? {
        rows("SELECT v FROM kv WHERE k=?1", [.text(k)]) { st -> Data? in
            guard let p = sqlite3_column_blob(st, 0) else { return nil }
            return Data(bytes: p, count: Int(sqlite3_column_bytes(st, 0)))
        }.first ?? nil
    }
    func setValue(_ d: Data?, _ k: String) {
        if let d { run("INSERT INTO kv(k, v) VALUES(?1, ?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [.text(k), .blob(d)]) } else { run("DELETE FROM kv WHERE k=?1", [.text(k)]) }
    }
    func string(_ k: String) -> String? { value(k).flatMap { String(data: $0, encoding: .utf8) } }
    func setString(_ s: String?, _ k: String) { setValue(s.map { Data($0.utf8) }, k) }

    // MARK: items

    /// New photos join the queue; known ones keep their state.
    func add(_ assets: [(key: String, kind: String, created: Date?)]) {
        exec("BEGIN")
        for a in assets {
            run("INSERT OR IGNORE INTO item(key, state, kind, created, updated) VALUES(?1, 'queued', ?2, ?3, ?4)",
                [.text(a.key), .text(a.kind), .real(a.created?.timeIntervalSince1970), .real(Date().timeIntervalSince1970)])
        }
        exec("COMMIT")
    }

    func remove(_ keys: [String]) {
        exec("BEGIN")
        for k in keys {
            run("DELETE FROM item WHERE key=?1 AND state != 'uploading' AND state != 'verifying'", [.text(k)])
            run("DELETE FROM hash WHERE key=?1", [.text(k)])
        }
        exec("COMMIT")
    }

    // MARK: hashes (Free up space)

    /// The SHA-256 of one of a photo's files as read from the phone, and the photo's modification
    /// date then: good only while the date is the same (Free up space compares them).
    func hash(_ key: String, _ r: LocalAsset.Resource) -> FileHash? {
        rows("SELECT modified, size, sha256 FROM hash WHERE key=?1 AND resource=?2", [.text(key), .text(r.rawValue)]) { st in
            FileHash(size: Self.int(st, 1) ?? 0, sha256: Self.text(st, 2) ?? "", modified: Self.real(st, 0).map { Date(timeIntervalSince1970: $0) })
        }.first
    }

    func setHash(_ key: String, _ r: LocalAsset.Resource, _ h: FileHash) {
        run("INSERT OR REPLACE INTO hash(key, resource, modified, size, sha256) VALUES(?1,?2,?3,?4,?5)",
            [.text(key), .text(r.rawValue), .real(h.modified?.timeIntervalSince1970), .int(h.size), .text(h.sha256)])
    }

    func item(_ key: String) -> Item? {
        rows("SELECT \(Self.itemColumns) FROM item WHERE key=?1", [.text(key)], Self.readItem).first
    }

    func save(_ i: Item) {
        run("""
            INSERT INTO item(\(Self.itemColumns)) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
            ON CONFLICT(key) DO UPDATE SET state=excluded.state, kind=excluded.kind, created=excluded.created, matched=excluded.matched,
              checked=excluded.checked, attempts=excluded.attempts, next_try=excluded.next_try, error=excluded.error, bytes=excluded.bytes,
              server_asset=excluded.server_asset, name=excluded.name, updated=excluded.updated, ignored=excluded.ignored, original=excluded.original,
              gone=excluded.gone, again=excluded.again
            """,
            [.text(i.key), .text(i.state.rawValue), .text(i.kind), .real(i.created), .int(i.matched ? 1 : 0), .int(i.checked ? 1 : 0),
             .int(Int64(i.attempts)), .real(i.nextTry), .text(i.error), .int(i.bytes), .int(i.serverAsset), .text(i.name), .real(Date().timeIntervalSince1970),
             .int(i.ignored ? 1 : 0), .int(i.original ? 1 : 0), .text(i.gone), .int(i.again ? 1 : 0)])
    }

    func update(_ key: String, _ change: (inout Item) -> Void) {
        guard var i = item(key) else { return }
        change(&i)
        save(i)
    }

    /// Queued photos not checked with the NAS yet, newest first.
    func unchecked(limit: Int) -> [Item] {
        rows("SELECT \(Self.itemColumns) FROM item WHERE state='queued' AND checked=0 ORDER BY created DESC LIMIT ?1", [.int(Int64(limit))], Self.readItem)
    }

    /// Photos to send now (checked, or failed and due again), newest first.
    func due(limit: Int, now: Date = Date()) -> [Item] {
        rows("""
            SELECT \(Self.itemColumns) FROM item WHERE (state='queued' AND checked=1) OR (state='failed' AND next_try <= ?2)
            ORDER BY created DESC LIMIT ?1
            """, [.int(Int64(limit)), .real(now.timeIntervalSince1970)], Self.readItem)
    }

    // MARK: deleted in Photos

    /// The server's list replaces the last one: a photo restored in Photos is backed up again.
    func setGone(_ gone: [String: String]) {
        exec("BEGIN")
        run("UPDATE item SET gone=NULL WHERE gone IS NOT NULL")
        for (k, why) in gone { run("UPDATE item SET gone=?2 WHERE key=?1", [.text(k), .text(why)]) }
        exec("COMMIT")
    }

    /// Backed up, then deleted in Photos (only those the phone still counts as backed up).
    func goneItems(limit: Int = 100_000) -> [Item] {
        rows("SELECT \(Self.itemColumns) FROM item WHERE state='done' AND gone IS NOT NULL ORDER BY created DESC LIMIT ?1", [.int(Int64(limit))], Self.readItem)
    }

    /// Left out by the person, newest first.
    func ignoredItems(limit: Int = 500) -> [Item] {
        rows("SELECT \(Self.itemColumns) FROM item WHERE ignored=1 ORDER BY updated DESC LIMIT ?1", [.int(Int64(limit))], Self.readItem)
    }

    func inState(_ s: BackupItemState, limit: Int = 10_000) -> [Item] {
        rows("SELECT \(Self.itemColumns) FROM item WHERE state=?1 ORDER BY updated DESC LIMIT ?2", [.text(s.rawValue), .int(Int64(limit))], Self.readItem)
    }

    func counts() -> BackupCounts {
        var c = BackupCounts()
        for (state, gone, n, bytes) in rows("SELECT state, gone IS NOT NULL, count(*), coalesce(sum(bytes), 0) FROM item GROUP BY 1, 2", [], { st in
            (Self.text(st, 0) ?? "", Self.int(st, 1) == 1, Int(Self.int(st, 2) ?? 0), Self.int(st, 3) ?? 0)
        }) {
            switch BackupItemState(rawValue: state) {
            case .done where gone: c.gone += n
            case .done: c.done += n
            case .failed: c.failed += n
            case .queued, .uploading, .verifying: c.pending += n; c.pendingBytes += bytes
            case .skipped, nil: break
            }
        }
        return c
    }

    /// Item states by key, for the "On this iPhone" badges.
    func states(_ keys: [String]) -> [String: BackupItemState] {
        guard !keys.isEmpty else { return [:] }
        var out: [String: BackupItemState] = [:]
        for chunk in stride(from: 0, to: keys.count, by: 500) {
            let part = Array(keys[chunk..<min(chunk + 500, keys.count)])
            let marks = part.indices.map { "?\($0 + 1)" }.joined(separator: ",")
            for (k, s) in rows("SELECT key, state FROM item WHERE key IN (\(marks))", part.map { .text($0) }, { st in (Self.text(st, 0) ?? "", Self.text(st, 1) ?? "") }) {
                out[k] = BackupItemState(rawValue: s)
            }
        }
        return out
    }

    /// Of these keys, the ones deleted in Photos since they were backed up.
    func goneKeys(_ keys: [String]) -> Set<String> {
        var out = Set<String>()
        for chunk in stride(from: 0, to: keys.count, by: 500) {
            let part = Array(keys[chunk..<min(chunk + 500, keys.count)])
            let marks = part.indices.map { "?\($0 + 1)" }.joined(separator: ",")
            for k in rows("SELECT key FROM item WHERE gone IS NOT NULL AND state='done' AND key IN (\(marks))", part.map { .text($0) }, { Self.text($0, 0) ?? "" }) { out.insert(k) }
        }
        return out
    }

    /// Forget every answer from the NAS (Recheck everything): photos are asked about again; nothing
    /// is sent twice because the NAS remembers what it has.
    func resetChecks() {
        run("UPDATE item SET state='queued', checked=0, matched=0, attempts=0, next_try=0, error=NULL WHERE state IN ('done','failed','skipped') AND ignored=0")
    }

    func forgetAll() {
        exec("DELETE FROM item; DELETE FROM chunk; DELETE FROM kv; DELETE FROM hash;")
        try? FileManager.default.removeItem(at: staging)
    }

    // MARK: chunks

    func addChunk(_ c: Chunk) {
        run("INSERT OR REPLACE INTO chunk(upload, idx, key, file, state) VALUES(?1,?2,?3,?4,?5)", [.text(c.upload), .int(Int64(c.index)), .text(c.key), .text(c.file), .text(c.state)])
    }
    func setChunk(_ upload: String, _ index: Int, state: String) {
        run("UPDATE chunk SET state=?3 WHERE upload=?1 AND idx=?2", [.text(upload), .int(Int64(index)), .text(state)])
    }
    func chunks(for key: String) -> [Chunk] {
        rows("SELECT upload, idx, key, file, state FROM chunk WHERE key=?1", [.text(key)]) { st in
            Chunk(upload: Self.text(st, 0) ?? "", index: Int(Self.int(st, 1) ?? 0), key: Self.text(st, 2) ?? "", file: Self.text(st, 3) ?? "", state: Self.text(st, 4) ?? "")
        }
    }
    func chunks(state: String) -> [Chunk] {
        rows("SELECT upload, idx, key, file, state FROM chunk WHERE state=?1", [.text(state)]) { st in
            Chunk(upload: Self.text(st, 0) ?? "", index: Int(Self.int(st, 1) ?? 0), key: Self.text(st, 2) ?? "", file: Self.text(st, 3) ?? "", state: Self.text(st, 4) ?? "")
        }
    }
    func clearChunks(for key: String) {
        for c in chunks(for: key) { try? FileManager.default.removeItem(at: staging.appendingPathComponent(c.file)) }
        run("DELETE FROM chunk WHERE key=?1", [.text(key)])
    }
}
#endif
