package app.ownwing.adaptive.doc

import java.io.File
import java.security.MessageDigest

/** What a screen kept for offline: its document, each source's last value, when. */
class CachedScreen(val doc: String, val data: Map<String, Any?>, val updatedAt: String)

interface ScreenCache {
    fun load(path: String): CachedScreen?
    fun save(path: String, screen: CachedScreen)
    fun has(path: String): Boolean
}

/**
 * The read-only offline cache (README § 12): one file per screen path, per person and extension, in
 * the app's private storage (encrypted at rest by the platform), at most [limit] bytes: the least
 * recently opened go first. Signing out deletes the person's folder ([clear]).
 */
class FileScreenCache(private val dir: File, private val limit: Long = 50L * 1024 * 1024) : ScreenCache {
    private fun file(path: String): File {
        val h = MessageDigest.getInstance("SHA-256").digest(path.toByteArray()).joinToString("") { "%02x".format(it) }
        return File(dir, "$h.json")
    }

    @Synchronized
    override fun load(path: String): CachedScreen? {
        val f = file(path)
        if (!f.exists()) return null
        return try {
            val m = JsonValues.parse(f.readText()) as Map<*, *>
            f.setLastModified(System.currentTimeMillis())
            @Suppress("UNCHECKED_CAST")
            CachedScreen(m["doc"] as String, (m["data"] as? Map<String, Any?>) ?: emptyMap(), m["updatedAt"] as? String ?: "")
        } catch (_: Exception) {
            f.delete()
            null
        }
    }

    override fun has(path: String) = file(path).exists()

    @Synchronized
    override fun save(path: String, screen: CachedScreen) {
        dir.mkdirs()
        val f = file(path)
        f.writeText(JsonValues.stringify(linkedMapOf("path" to path, "doc" to screen.doc, "data" to screen.data, "updatedAt" to screen.updatedAt)))
        trim()
    }

    private fun trim() {
        val files = dir.listFiles()?.sortedBy { it.lastModified() } ?: return
        var total = files.sumOf { it.length() }
        for (f in files) {
            if (total <= limit) break
            total -= f.length()
            f.delete()
        }
    }

    /** Everything this person kept (on sign-out). */
    @Synchronized
    fun clear() { dir.deleteRecursively() }
}

class MemoryScreenCache : ScreenCache {
    private val m = HashMap<String, CachedScreen>()
    override fun load(path: String) = m[path]
    override fun save(path: String, screen: CachedScreen) { m[path] = screen }
    override fun has(path: String) = path in m
}
