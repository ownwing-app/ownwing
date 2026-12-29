package app.ownwing.photos.backup

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import app.ownwing.photos.BackupItemState

/** What this phone remembers about each photo it has looked at (the iPhone's `BackupStore`). */
data class BackupItem(
    val key: String,
    val state: BackupItemState,
    val attempts: Int = 0,
    val nextTry: Long = 0,
    val error: String? = null,
    /** the hash of the file as of [size] and [modified] */
    val sha256: String? = null,
    val size: Long = 0,
    val modified: Long? = null,
    val name: String? = null,
    /** the server's upload record while the photo is on its way */
    val serverAsset: Long? = null,
    val gone: String? = null,
)

class BackupStore(context: Context, name: String = "photos-backup.db") : SQLiteOpenHelper(context, name, null, 1) {
    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL("CREATE TABLE items(key TEXT PRIMARY KEY, state TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, next_try INTEGER NOT NULL DEFAULT 0, error TEXT, sha TEXT, size INTEGER NOT NULL DEFAULT 0, modified INTEGER, name TEXT, server_asset INTEGER, gone TEXT)")
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {}

    @Synchronized
    fun get(key: String): BackupItem? = readableDatabase.query("items", null, "key=?", arrayOf(key), null, null, null).use { c ->
        if (c.moveToFirst()) read(c) else null
    }

    @Synchronized
    fun all(): Map<String, BackupItem> = readableDatabase.query("items", null, null, null, null, null, null).use { c ->
        buildMap { while (c.moveToNext()) read(c).let { put(it.key, it) } }
    }

    @Synchronized
    fun put(i: BackupItem) {
        val v = ContentValues().apply {
            put("key", i.key); put("state", i.state.name); put("attempts", i.attempts); put("next_try", i.nextTry)
            put("error", i.error); put("sha", i.sha256); put("size", i.size); put("modified", i.modified); put("name", i.name)
            put("server_asset", i.serverAsset); put("gone", i.gone)
        }
        writableDatabase.insertWithOnConflict("items", null, v, SQLiteDatabase.CONFLICT_REPLACE)
    }

    fun update(key: String, block: (BackupItem) -> BackupItem) {
        val cur = get(key) ?: BackupItem(key, BackupItemState.QUEUED)
        put(block(cur))
    }

    @Synchronized
    fun remove(key: String) { writableDatabase.delete("items", "key=?", arrayOf(key)) }

    @Synchronized
    fun clear() { writableDatabase.delete("items", null, null) }

    /** Every photo is asked about again; what the server has is not sent twice. */
    fun recheck() {
        for (i in all().values) if (i.state != BackupItemState.SKIPPED) put(i.copy(state = BackupItemState.QUEUED, attempts = 0, nextTry = 0, error = null, serverAsset = null))
    }

    /** done, failed, uploading+verifying, queued counts. */
    fun counts(): Map<BackupItemState, Int> = readableDatabase.rawQuery("SELECT state, COUNT(*) FROM items GROUP BY state", null).use { c ->
        buildMap { while (c.moveToNext()) put(BackupItemState.valueOf(c.getString(0)), c.getInt(1)) }
    }

    private fun read(c: android.database.Cursor) = BackupItem(
        key = c.getString(c.getColumnIndexOrThrow("key")),
        state = runCatching { BackupItemState.valueOf(c.getString(c.getColumnIndexOrThrow("state"))) }.getOrDefault(BackupItemState.QUEUED),
        attempts = c.getInt(c.getColumnIndexOrThrow("attempts")),
        nextTry = c.getLong(c.getColumnIndexOrThrow("next_try")),
        error = c.getString(c.getColumnIndexOrThrow("error")),
        sha256 = c.getString(c.getColumnIndexOrThrow("sha")),
        size = c.getLong(c.getColumnIndexOrThrow("size")),
        modified = c.getColumnIndexOrThrow("modified").let { if (c.isNull(it)) null else c.getLong(it) },
        name = c.getString(c.getColumnIndexOrThrow("name")),
        serverAsset = c.getColumnIndexOrThrow("server_asset").let { if (c.isNull(it)) null else c.getLong(it) },
        gone = c.getString(c.getColumnIndexOrThrow("gone")),
    )
}
