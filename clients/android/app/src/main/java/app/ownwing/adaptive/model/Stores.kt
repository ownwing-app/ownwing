package app.ownwing.adaptive.model

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf

/**
 * A screen's state (README § 7): one Compose state per top-level key, so an expression that reads
 * `state.drag` is evaluated again when `drag` changes and not when `week` does (§ 16, "evaluate
 * incrementally": Compose records what each composition and layout pass read).
 */
class StateStore(initial: Map<String, Any?> = emptyMap()) : AbstractMap<String, Any?>() {
    private val states = HashMap<String, MutableState<Any?>>()
    private val keysVersion = mutableIntStateOf(0)

    init { for ((k, v) in initial) states[k] = mutableStateOf(v) }

    override fun get(key: String): Any? {
        states[key]?.let { return it.value }
        keysVersion.intValue
        return null
    }

    override fun containsKey(key: String): Boolean {
        if (states.containsKey(key)) return true
        keysVersion.intValue
        return false
    }

    override val entries: Set<Map.Entry<String, Any?>>
        get() { keysVersion.intValue; return states.entries.associate { it.key to it.value.value }.entries }

    /** Sets a state path (`drag`, `draft.start`): a key of a map, creating maps on the way. */
    fun set(path: String, value: Any?) {
        val parts = path.split('.')
        val head = parts[0]
        if (parts.size == 1) { put(head, value); return }
        put(head, setIn(states[head]?.value, parts.drop(1), value))
    }

    private fun put(key: String, value: Any?) {
        val s = states[key]
        if (s != null) s.value = value else { states[key] = mutableStateOf(value); keysVersion.intValue++ }
    }

    private fun setIn(cur: Any?, path: List<String>, value: Any?): Any? {
        val m = LinkedHashMap<String, Any?>()
        if (cur is Map<*, *>) for ((k, v) in cur) m[k as String] = v
        m[path[0]] = if (path.size == 1) value else setIn(m[path[0]], path.drop(1), value)
        return m
    }

    /** Whether a first key was declared (the validator warns about the others). */
    fun declared(key: String) = states.containsKey(key)

    fun snapshot(): Map<String, Any?> = states.mapValues { it.value.value }
}

/** One source's value and status (README § 6.1: `data.x`, `status.x`). */
class SourceState(
    val value: Any? = null,
    val loading: Boolean = true,
    val error: String? = null,
    val more: Boolean = false,
    val offline: Boolean = false,
    val updatedAt: String? = null,
) {
    fun status(): Map<String, Any?> = linkedMapOf("loading" to loading, "error" to error, "more" to more, "offline" to offline, "updatedAt" to updatedAt)
}

/** `data` or `status`, a view on the sources' states. */
class SourceView(private val states: Map<String, MutableState<SourceState>>, private val status: Boolean) : AbstractMap<String, Any?>() {
    override fun get(key: String): Any? = states[key]?.value?.let { if (status) it.status() else it.value }
    override fun containsKey(key: String) = states.containsKey(key)
    override val entries: Set<Map.Entry<String, Any?>> get() = states.entries.associate { it.key to (if (status) it.value.value.status() else it.value.value.value) }.entries
}

/** `env` (README § 8.3): fixed values and the ones that change (the minute, the width, offline). */
class EnvStore(private val fixed: Map<String, Any?>) : AbstractMap<String, Any?>() {
    val now = mutableStateOf(fixed["now"] as? String ?: "1970-01-01T00:00:00Z")
    val width = mutableStateOf(360.0)
    /** Revision 4: the height the screen's body gets (points); `orientation` follows from the two. */
    val height = mutableStateOf(640.0)
    /** Revision 4: `granted`, `denied`, `default` (not asked yet) or `unsupported` (README § 8.3), read again when the app returns. */
    val notifications = mutableStateOf("unsupported")
    val offline = mutableStateOf(false)
    val colorScheme = mutableStateOf("light")
    val reducedMotion = mutableStateOf(false)
    /** False in the tests: `now` stays what it was given. */
    var ticking = true
    private var screen = 360.0 to 640.0
    private var tabPage: Pair<Double, Double>? = null

    /** The space the screen's body gets (README § 5.6), in dp. */
    fun setScreen(width: Double, height: Double) { screen = width to height; resize() }

    /** A `tabs` body's page, without its navigation bar or rail: while one is drawn it is the body's space; null when it goes. */
    fun setTabPage(size: Pair<Double, Double>?) { tabPage = size; resize() }

    private fun resize() {
        val (w, h) = tabPage ?: screen
        if (width.value != w) width.value = w
        if (height.value != h) height.value = h
    }

    private fun dynamic(key: String): Any? = when (key) {
        "now" -> now.value
        "width" -> width.value
        "height" -> height.value
        "orientation" -> if (width.value > height.value) "landscape" else "portrait"
        "notifications" -> notifications.value
        "sizeClass" -> if (width.value < 600) "compact" else "regular"
        "offline" -> offline.value
        "colorScheme" -> colorScheme.value
        "reducedMotion" -> reducedMotion.value
        else -> fixed[key]
    }

    override fun get(key: String): Any? = dynamic(key)
    override fun containsKey(key: String) = key in DYNAMIC || fixed.containsKey(key)
    override val entries: Set<Map.Entry<String, Any?>> get() = (fixed.keys + DYNAMIC).associateWith { dynamic(it) }.entries

    companion object { val DYNAMIC = setOf("now", "width", "height", "orientation", "sizeClass", "offline", "colorScheme", "reducedMotion", "notifications") }
}

/** Names in scope: a chain of small maps (`item`, `index`, `form`, `box`, `event`, `result`) over the screen's roots. */
class Scope(val parent: Scope?, val vars: Map<String, Any?>) : AbstractMap<String, Any?>() {
    override fun get(key: String): Any? {
        var s: Scope? = this
        while (s != null) { if (s.vars.containsKey(key)) return s.vars[key]; s = s.parent }
        return null
    }

    override fun containsKey(key: String): Boolean {
        var s: Scope? = this
        while (s != null) { if (s.vars.containsKey(key)) return true; s = s.parent }
        return false
    }

    override val entries: Set<Map.Entry<String, Any?>>
        get() {
            val out = LinkedHashMap<String, Any?>()
            fun add(s: Scope?) { if (s == null) return; add(s.parent); out.putAll(s.vars) }
            add(this)
            return out.entries
        }

    fun with(vararg pairs: Pair<String, Any?>) = Scope(this, mapOf(*pairs))
    fun with(vars: Map<String, Any?>) = Scope(this, vars)
}
