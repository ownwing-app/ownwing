package app.ownwing.adaptive

import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.model.EnvStore
import app.ownwing.adaptive.model.ExtensionInfo
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.net.NotReachable
import app.ownwing.adaptive.net.Transport
import app.ownwing.adaptive.net.TransportResponse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.runBlocking
import java.io.File

/** A fake extension server: path (without its query) → answer; every call is recorded. */
class FakeTransport(private val routes: Map<String, String>, var down: Boolean = false) : Transport {
    /** What an image is answered with: path → its bytes. */
    var images: Map<String, ByteArray> = emptyMap()
    val calls = ArrayList<String>()
    val sent = ArrayList<Triple<String, String, Any?>>()
    val sentHeaders = ArrayList<Map<String, String>>()
    var sendAnswer: (String, String) -> TransportResponse = { _, _ -> TransportResponse(200, "{}") }

    override suspend fun get(path: String): TransportResponse {
        calls += path
        if (down) throw NotReachable("Couldn't reach the app.")
        val body = routes[path] ?: routes[path.substringBefore('?')]
        return if (body != null) TransportResponse(200, body) else TransportResponse(404, """{"error":"not here"}""")
    }

    override suspend fun send(method: String, path: String, body: Any?, multipart: Boolean, headers: Map<String, String>, onProgress: ((Double) -> Unit)?): TransportResponse {
        onProgress?.invoke(0.5); onProgress?.invoke(1.0)
        if (down) throw NotReachable("Couldn't reach the app.")
        sent += Triple(method, path, body); sentHeaders += HashMap(headers)
        return sendAnswer(method, path)
    }

    /** What a `download` is answered with: path → (status, type, filename, bytes). */
    val downloads = HashMap<String, Triple<Int, String?, ByteArray>>()
    val downloaded = ArrayList<String>()
    override suspend fun download(method: String, path: String, body: Any?, headers: Map<String, String>, dest: File, maxBytes: Long, onProgress: ((Double) -> Unit)?): app.ownwing.adaptive.net.DownloadAnswer {
        downloaded += "$method $path"
        if (down) throw NotReachable("Couldn't reach the app.")
        val d = downloads[path] ?: return app.ownwing.adaptive.net.DownloadAnswer(404, "", null, """{"error":"not here"}""")
        if (d.third.size > maxBytes) return app.ownwing.adaptive.net.DownloadAnswer(200, "", null, tooLarge = true)
        if (d.first !in 200..299) return app.ownwing.adaptive.net.DownloadAnswer(d.first, "application/json", null, String(d.third))
        dest.writeBytes(d.third); onProgress?.invoke(1.0)
        return app.ownwing.adaptive.net.DownloadAnswer(d.first, "application/pdf", d.second)
    }

    override fun events(path: String): Flow<String> = emptyFlow()
    override suspend fun bytes(path: String): ByteArray = images[path] ?: ByteArray(0)

    /** Files of the extension: path → (Content-Type, bytes). */
    val files = HashMap<String, Pair<String, ByteArray>>()
    override suspend fun file(path: String, accept: String, maxBytes: Long, method: String, body: Any?, headers: Map<String, String>): app.ownwing.adaptive.net.FileAnswer {
        calls += (if (method == "GET") "" else "$method ") + path + (if (body != null) " " + app.ownwing.adaptive.doc.JsonValues.stringify(body) else "")
        if (down) throw NotReachable("Couldn't reach the app.")
        val f = files[path.substringBefore('?')] ?: return app.ownwing.adaptive.net.FileAnswer(404, "", ByteArray(0))
        return if (f.second.size > maxBytes) app.ownwing.adaptive.net.FileAnswer(200, f.first, ByteArray(0), tooLarge = true) else app.ownwing.adaptive.net.FileAnswer(200, f.first, f.second)
    }
}

object Fixtures {
    val contracts = File(System.getProperty("ownwing.contracts"))
    fun example(name: String): String = File(contracts, "ui/examples/$name.json").readText()
    fun resource(name: String): String = File("src/test/resources/adaptive/$name").readText()

    /** The vectors' frozen moment: a Saturday in New York. */
    val env = linkedMapOf<String, Any?>(
        "locale" to "en-US", "timeZone" to "America/New_York", "now" to "2026-03-07T15:30:00Z", "firstWeekday" to 1.0, "hour12" to true, "platform" to "android",
        "app" to linkedMapOf("id" to "sample", "name" to "Sample", "color" to "#5B6CFF"), "person" to linkedMapOf("sub" to "u_1", "name" to "Alice", "username" to "alice"),
    )

    fun envStore() = EnvStore(env).also { it.ticking = false }

    /** The screens of the examples at their paths, and the data they read. */
    fun routes(): Map<String, String> = linkedMapOf(
        "/api/ui/tasks" to example("tasks"),
        "/api/ui/task" to example("task"),
        "/api/ui/tasks/new" to example("task-new"),
        "/api/ui/settings" to example("settings"),
        "/api/ui/overview" to example("overview"),
        "/api/ui/planner/month" to example("planner-month"),
        "/api/ui/planner/week" to example("planner-week"),
        "/api/tasks" to resource("tasks.json"),
        "/api/tasks/7" to resource("task.json"),
        "/api/lists" to resource("lists.json"),
        "/api/prefs" to resource("prefs.json"),
        "/api/me" to resource("me.json"),
        "/api/stats" to resource("stats.json"),
        "/api/expenses" to resource("expenses.json"),
        "/api/events" to resource("events.json"),
        "/api/ui/fitness/today" to example("fitness-today"),
        "/api/fitness/today" to resource("fitness-day.json"),
        "/api/ui/timer" to example("timer"),
        "/api/ui/document" to example("document"),
        "/api/ui/table" to example("table"),
        "/api/ui/richtext" to example("richtext"),
        "/api/ui/gradients" to example("gradients"),
        "/api/ui/charts" to example("charts"),
        "/api/ui/inputs" to example("inputs"),
        "/api/ui/actions" to example("actions"),
        "/api/ui/accessory" to example("accessory"),
        "/api/ui/scanner" to example("scanner"),
        "/api/invoices" to """{"items":[{"id":"i1","number":"INV-0042","client":"Sample Client Ltd","date":"2026-12-01","amount":1305,"status":"Sent"},{"id":"i2","number":"INV-0041","client":"Northwind Example","date":"2026-11-28","amount":585,"status":"Paid"},{"id":"i3","number":"INV-0040","client":"alpha Example","date":"2026-11-02","amount":90,"status":"Overdue"},{"id":"i4","number":"INV-0043","client":"Atelier Example","date":"2026-12-03","amount":2400,"status":"Draft"}]}""",
        "/api/inbox/summary" to """{"unread":3}""",
        "/api/timer/current" to """{"running":true,"id":"e41","project":"Website redesign","startedAt":"2026-03-07T14:24:51Z","counted":0}""",
        "/api/time/current" to resource("current.json"),
    )

    /** A screen opened to the end of its first fetches: for a still picture. */
    fun open(path: String, transport: Transport = FakeTransport(routes()), cache: app.ownwing.adaptive.doc.ScreenCache? = null, scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)): ScreenModel {
        val m = ScreenModel(path, ExtensionInfo("sample", "Sample", "#5B6CFF", emptyMap()), transport, cache, envStore(), scope)
        runBlocking {
            m.load()
            var waited = 0
            while (m.phase is app.ownwing.adaptive.model.Phase.Loading && waited < 5000) { kotlinx.coroutines.delay(20); waited += 20 }
            if (m.phase is app.ownwing.adaptive.model.Phase.Ready) m.awaitFirstValues()
        }
        return m
    }
}
