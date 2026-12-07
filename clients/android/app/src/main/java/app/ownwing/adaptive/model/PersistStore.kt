package app.ownwing.adaptive.model

import app.ownwing.adaptive.doc.JsonValues
import java.io.File

/**
 * Persisted state (README § 7): the keys a document lists in `persist`, kept on this device for this person and extension,
 * `"screen"` ones per screen path (without its query), `"app"` ones shared by the extension's screens. At most [LIMIT]
 * bytes; a write beyond it is dropped. Lives beside the offline cache, so signing out deletes it with the person's folder.
 */
class PersistStore(private val file: File) {
    private var loaded: MutableMap<String, Any?>? = null

    @Synchronized
    private fun data(): MutableMap<String, Any?> {
        loaded?.let { return it }
        val m = LinkedHashMap<String, Any?>()
        try {
            if (file.exists()) (JsonValues.parse(file.readText()) as? Map<*, *>)?.forEach { (k, v) -> m[k as String] = v }
        } catch (_: Exception) {
            file.delete()
        }
        loaded = m
        return m
    }

    private fun bucket(m: MutableMap<String, Any?>, scope: String, path: String): MutableMap<String, Any?> {
        @Suppress("UNCHECKED_CAST")
        val root = (m.getOrPut(if (scope == "app") "app" else "screens") { LinkedHashMap<String, Any?>() }) as MutableMap<String, Any?>
        if (scope == "app") return root
        @Suppress("UNCHECKED_CAST")
        return root.getOrPut(path.substringBefore('?')) { LinkedHashMap<String, Any?>() } as MutableMap<String, Any?>
    }

    @Synchronized
    fun has(scope: String, path: String, key: String): Boolean = bucket(data(), scope, path).containsKey(key)

    @Synchronized
    fun read(scope: String, path: String, key: String): Any? = bucket(data(), scope, path)[key]

    /** Writes [values] (key → value) of [scope]; false when the file would pass the limit (nothing is written). */
    @Synchronized
    fun write(scope: String, path: String, values: Map<String, Any?>): Boolean {
        val m = data()
        val b = bucket(m, scope, path)
        val before = LinkedHashMap(b)
        b.putAll(values)
        val text = JsonValues.stringify(m)
        if (text.toByteArray().size > LIMIT) { b.clear(); b.putAll(before); println("adaptive: persisted state beyond 64 KiB, a write was dropped"); return false }
        file.parentFile?.mkdirs()
        val tmp = File(file.path + ".tmp")
        tmp.writeText(text)
        tmp.renameTo(file)
        return true
    }

    companion object { const val LIMIT = 64 * 1024 }
}
