package app.ownwing.adaptive.model

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import app.ownwing.adaptive.doc.CachedScreen
import app.ownwing.adaptive.doc.Documents
import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.doc.Parsed
import app.ownwing.adaptive.doc.ScreenCache
import app.ownwing.adaptive.doc.ScreenDocument
import app.ownwing.adaptive.doc.SourceSpec
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.expr.Warning
import app.ownwing.adaptive.net.NotReachable
import app.ownwing.adaptive.net.Paths
import app.ownwing.adaptive.net.SignedOut
import app.ownwing.adaptive.net.TooLarge
import app.ownwing.adaptive.net.Transport
import app.ownwing.core.t
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import java.net.URLDecoder
import java.time.Instant

sealed interface Phase {
    data object Loading : Phase
    data class Ready(val doc: ScreenDocument) : Phase
    /** A document newer than this renderer (README § 13): the placeholder alone. */
    data class TooNew(val version: Int) : Phase
    data object TooLarge : Phase
    data class Failed(val message: String) : Phase
    /** The extension refused the session twice. */
    data object SignedOut : Phase
}

/** Where warnings go (README § 8.5): the log; a debug build could outline the block. */
object Warnings {
    @Volatile var sink: (String) -> Unit = { println("adaptive: $it") }
    fun log(where: String, ws: List<Warning>) { for (w in ws) sink("$where: ${w.code.code}: ${w.message}") }
}

/** Which extension this is: its id and look (the `env.app` root, the accent). */
class ExtensionInfo(val id: String, val name: String, val color: String?, val person: Map<String, Any?>)

/**
 * One screen of an extension in the navigation stack: its document, its state and its data
 * (README §§ 2, 6, 7). It fetches and refreshes the sources, holds the open event stream, keeps the
 * read-only offline copy ([cache]) and falls back to it when the server can't be reached.
 */
class ScreenModel(
    val path: String,
    val ext: ExtensionInfo,
    val transport: Transport,
    private val cache: ScreenCache?,
    val env: EnvStore,
    private val scope: CoroutineScope,
    private val persist: PersistStore? = null,
) {
    var phase by mutableStateOf<Phase>(Phase.Loading)
        private set
    var offline by mutableStateOf(false)
        private set
    /** When the copy shown offline was taken. */
    var cachedAt by mutableStateOf<String?>(null)
        private set

    val params: Map<String, String> = queryParams(path)
    var state = StateStore()
        private set
    private val sources = LinkedHashMap<String, MutableState<SourceState>>()
    private val cursors = HashMap<String, String?>()
    private val loadingMore = HashSet<String>()
    private val jobs = HashMap<String, Job>()
    private var eventsJob: Job? = null
    private var firstValues = CompletableDeferred<Unit>()
    private var doc: ScreenDocument? = null
    private var saveJob: Job? = null

    /** The roots every expression of this screen sees. */
    val root: Scope get() = Scope(null, linkedMapOf("state" to state, "data" to SourceView(sources, false), "status" to SourceView(sources, true), "params" to params, "env" to env))

    private var started = false

    /** Revision 4: an event arrived on the screen's stream (the extension's live document is fetched again, README § 2.2). */
    var onEvent: ((String) -> Unit)? = null

    /** Opens the screen (once; [reload] tries again after a failure). */
    fun load() {
        if (started) return
        started = true
        fetchDocument()
    }

    fun reload() { stop(); started = true; phase = Phase.Loading; fetchDocument() }

    private fun fetchDocument() {
        scope.launch {
            try {
                val r = transport.get(path)
                if (r.status in 200..299) open(r.body, fromCache = null)
                else if (r.status == 401) phase = Phase.SignedOut
                else phase = Phase.Failed(errorMessage(r.body) ?: t("android.adaptive.went_wrong", "Something went wrong."))
            } catch (e: CancellationException) {
                throw e
            } catch (e: SignedOut) {
                phase = Phase.SignedOut
            } catch (e: NotReachable) {
                val c = cache?.load(path)
                if (c != null) open(c.doc, fromCache = c) else phase = Phase.Failed(e.message ?: t("android.adaptive.unreachable", "Couldn't reach the app."))
            } catch (e: TooLarge) {
                phase = Phase.TooLarge
            }
        }
    }

    private fun errorMessage(body: String) = (try { JsonValues.parse(body) } catch (_: Exception) { null } as? Map<*, *>)?.get("error") as? String

    private fun open(text: String, fromCache: CachedScreen?) {
        when (val p = Documents.parse(text)) {
            is Parsed.TooNew -> phase = Phase.TooNew(p.version)
            is Parsed.TooLarge -> phase = Phase.TooLarge
            is Parsed.Invalid -> phase = Phase.Failed(p.why)
            is Parsed.Ok -> start(p.doc, fromCache)
        }
    }

    /** `replace: true`: this screen is now the document the action's answer carried. */
    fun replace(text: String) { stop(); open(text, null) }

    private fun start(d: ScreenDocument, fromCache: CachedScreen?) {
        doc = d
        // state: first values; a string starting with "=" is evaluated once, with params and env (§ 7)
        val first = Scope(null, linkedMapOf("params" to params, "env" to env))
        val init = LinkedHashMap<String, Any?>()
        for ((k, v) in d.state) init[k] = if (v is String && v.startsWith("=")) evalOnce(v.substring(1), first) else v
        // persisted keys: the stored value replaces the first value before the first evaluation (§ 7)
        for ((k, where) in persistKeys(d)) if (persist != null && persist.has(where, path, k)) init[k] = persist.read(where, path, k)
        state = StateStore(init)
        watchPersist(d)
        sources.clear()
        firstValues = CompletableDeferred()
        for (s in d.data) sources[s.name] = mutableStateOf(SourceState(value = if (s.hasValue) s.value else null, loading = !s.hasValue))
        if (fromCache != null) {
            offline = true
            env.offline.value = true
            cachedAt = fromCache.updatedAt
            for (s in d.data) sources[s.name]!!.value = SourceState(value = fromCache.data[s.name], loading = false, offline = true, updatedAt = fromCache.updatedAt)
            phase = Phase.Ready(d)
            firstValues.complete(Unit)
            return
        }
        phase = Phase.Ready(d)
        val pending = java.util.concurrent.atomic.AtomicInteger(d.data.size)
        if (pending.get() == 0) firstValues.complete(Unit)
        for (s in d.data) {
            if (s.hasValue) { if (pending.decrementAndGet() == 0) firstValues.complete(Unit); continue }
            jobs[s.name] = scope.launch {
                var first = true
                snapshotFlow { urlOf(s) }.distinctUntilChanged().collectLatest { url ->
                    if (!first) delay(250)
                    fetch(s, url, replaceAll = true)
                    if (first) { first = false; if (pending.decrementAndGet() <= 0) firstValues.complete(Unit) }
                }
            }
            s.interval?.let { sec ->
                scope.launch { while (true) { delay((maxOf(15.0, sec) * 1000).toLong()); refresh(listOf(s.name), quiet = true) } }
            }
        }
        d.eventsUrl?.takeIf { Paths.valid(it) }?.let { watch(it, d) }
    }

    fun isLoading(): Boolean = sources.values.any { it.value.loading }

    /** Waits until every source has a first value (or failed): `onAppear` runs after it. */
    suspend fun awaitFirstValues() = firstValues.await()

    private fun urlOf(s: SourceSpec): String? {
        val u = s.url ?: return null
        val v = if (u is String && u.startsWith("=")) evalOnce(u.substring(1), root) else u
        return (v as? String)?.takeIf { Paths.valid(it) }
    }

    private fun evalOnce(src: String, scope: Scope): Any? {
        val r = Evaluator.evaluate(src, scope, env)
        Warnings.log(src, r.warnings)
        return r.value
    }

    private suspend fun fetch(s: SourceSpec, url: String?, replaceAll: Boolean, cursor: String? = null) {
        val st = sources[s.name] ?: return
        if (url == null) { st.value = SourceState(value = null, loading = false, updatedAt = st.value.updatedAt); return }
        st.value = SourceState(st.value.value, loading = true, error = null, more = st.value.more, offline = st.value.offline, updatedAt = st.value.updatedAt)
        try {
            val full = if (cursor != null && s.pageParam != null) url + (if (url.contains('?')) "&" else "?") + s.pageParam + "=" + java.net.URLEncoder.encode(cursor, "UTF-8") else url
            val r = transport.get(full)
            if (r.status !in 200..299) {
                st.value = SourceState(st.value.value, loading = false, error = errorMessage(r.body) ?: t("android.adaptive.went_wrong", "Something went wrong."), more = st.value.more, offline = st.value.offline, updatedAt = st.value.updatedAt)
                return
            }
            val parsed = JsonValues.parse(r.body)
            var value = select(parsed, s.select)
            var more = false
            if (s.paged) {
                val items = select(parsed, s.pageItems) as? List<*> ?: emptyList<Any?>()
                val next = select(parsed, s.pageNext) as? String
                cursors[s.name] = next
                more = next != null
                value = if (cursor != null && !replaceAll) ((st.value.value as? List<*>) ?: emptyList<Any?>()) + items else items
            }
            backOnline()
            st.value = SourceState(value, loading = false, more = more, updatedAt = Instant.now().toString())
            scheduleSave()
        } catch (e: CancellationException) {
            throw e
        } catch (e: NotReachable) {
            goOffline(s, st, e.message)
        } catch (e: TooLarge) {
            st.value = SourceState(st.value.value, loading = false, error = t("android.adaptive.too_large_source", "This is too large."), offline = st.value.offline, updatedAt = st.value.updatedAt)
        } catch (e: SignedOut) {
            phase = Phase.SignedOut
        } catch (e: Exception) {
            st.value = SourceState(st.value.value, loading = false, error = e.message ?: "error", offline = st.value.offline, updatedAt = st.value.updatedAt)
        }
    }

    private fun goOffline(s: SourceSpec, st: MutableState<SourceState>, message: String?) {
        val c = cache?.load(path)
        val keep = if (st.value.value == null && s.cache) c?.data?.get(s.name) else st.value.value
        if (!offline && c != null) { offline = true; env.offline.value = true; cachedAt = c.updatedAt }
        st.value = SourceState(keep, loading = false, error = message, more = st.value.more, offline = true, updatedAt = c?.updatedAt ?: st.value.updatedAt)
    }

    /** The next successful request: the banner goes (§ 12). */
    private fun backOnline() {
        if (!offline) return
        offline = false
        env.offline.value = false
        for (st in sources.values) if (st.value.offline) st.value = SourceState(st.value.value, loading = st.value.loading, error = null, more = st.value.more, offline = false, updatedAt = st.value.updatedAt)
        scope.launch { refresh(null, quiet = true) }
    }

    private fun select(v: Any?, path: String?): Any? {
        if (path.isNullOrEmpty()) return v
        var cur = v
        for (k in path.split('.')) cur = (cur as? Map<*, *>)?.get(k) ?: return null
        return cur
    }

    /** `refresh`: those sources (all by default) again, keeping their values meanwhile. */
    fun refresh(names: List<String>?, quiet: Boolean = false) {
        val d = doc ?: return
        if (phase !is Phase.Ready) return
        for (s in d.data) {
            if (names != null && s.name !in names) continue
            if (s.hasValue) continue
            scope.launch { fetch(s, urlOf(s), replaceAll = true) }
        }
    }

    /** Pull to refresh: the spinner is held until the sources are back. */
    suspend fun refreshAndWait(names: List<String>? = null) {
        val d = doc ?: return
        for (s in d.data) {
            if (names != null && s.name !in names) continue
            if (s.hasValue) continue
            fetch(s, urlOf(s), replaceAll = true)
        }
    }

    suspend fun more(name: String) {
        val s = doc?.data?.firstOrNull { it.name == name } ?: return
        val st = sources[name] ?: return
        val cursor = cursors[name] ?: return
        if (!st.value.more || st.value.loading || !loadingMore.add(name)) return
        try { fetch(s, urlOf(s), replaceAll = false, cursor = cursor) } finally { loadingMore.remove(name) }
    }

    private fun watch(url: String, d: ScreenDocument) {
        eventsJob = scope.launch {
            var wait = 2000L
            while (true) {
                var pendingRefresh: Job? = null
                try {
                    transport.events(url).collect { name ->
                        wait = 2000L
                        onEvent?.invoke(name)
                        val names = d.data.filter { name in it.on }.map { it.name }
                        if (names.isNotEmpty()) {
                            pendingRefresh?.cancel()
                            pendingRefresh = launch { delay(250); refresh(names) }
                        }
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) {
                }
                delay(wait)
                wait = minOf(wait * 2, 60000L)
            }
        }
    }

    /** Coming back to the screen (the app returns, a pushed screen is popped): every source, quietly. */
    fun comeBack() = refresh(null, quiet = true)

    private fun scheduleSave() {
        val d = doc ?: return
        if (cache == null || !d.cache) return
        saveJob?.cancel()
        saveJob = scope.launch {
            delay(500)
            val data = LinkedHashMap<String, Any?>()
            for (s in d.data) if (s.cache && !s.hasValue) data[s.name] = sources[s.name]?.value?.value
            cache.save(path, CachedScreen(d.text, data, Instant.now().toString()))
        }
    }

    private var persistJob: Job? = null

    /** The document's `persist` without a key bound to a `secret` field: a secret is never kept (§ 4.12.1). */
    private fun persistKeys(d: ScreenDocument): Map<String, String> {
        val keys = d.persist
        if (keys.isEmpty()) return keys
        val secret = HashSet<String>()
        fun walk(x: Any?) {
            when (x) {
                is Map<*, *> -> { if (x["type"] == "field" && x["kind"] == "secret") (x["bind"] as? String)?.let { secret += it.substringBefore('.') }; x.values.forEach { walk(it) } }
                is List<*> -> x.forEach { walk(it) }
            }
        }
        walk(d.raw["body"])
        return keys.filterKeys { it !in secret }
    }

    /** A persisted key is written 500 ms after its last change. */
    private fun watchPersist(d: ScreenDocument) {
        persistJob?.cancel(); persistJob = null
        val keys = persistKeys(d)
        if (persist == null || keys.isEmpty()) return
        val st = state
        persistJob = scope.launch {
            snapshotFlow { keys.keys.associateWith { st[it] } }.distinctUntilChanged().drop(1).collectLatest { values ->
                delay(500)
                for (where in listOf("screen", "app")) {
                    val part = values.filterKeys { keys[it] == where }
                    if (part.isNotEmpty()) persist.write(where, path, part)
                }
            }
        }
    }

    fun stop() {
        persistJob?.cancel(); persistJob = null
        jobs.values.forEach { it.cancel() }; jobs.clear()
        eventsJob?.cancel(); eventsJob = null
    }

    companion object {
        fun queryParams(path: String): Map<String, String> {
            val q = path.substringAfter('?', "")
            if (q.isEmpty()) return emptyMap()
            val m = LinkedHashMap<String, String>()
            for (part in q.split('&')) {
                if (part.isEmpty()) continue
                val k = URLDecoder.decode(part.substringBefore('='), "UTF-8")
                m[k] = URLDecoder.decode(part.substringAfter('=', ""), "UTF-8")
            }
            return m
        }
    }
}
