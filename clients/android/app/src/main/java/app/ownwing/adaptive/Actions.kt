package app.ownwing.adaptive

import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.net.NotReachable
import app.ownwing.adaptive.net.Paths
import app.ownwing.adaptive.net.SignedOut
import app.ownwing.adaptive.net.Transport
import app.ownwing.core.t
import kotlinx.coroutines.CancellationException

/** What the actions need from the screen and the phone (README § 4.5). The renderer implements it; the tests fake it. */
interface ActionHost {
    val transport: Transport
    val offline: Boolean
    fun setState(path: String, value: Any?, animate: Map<String, Any?>?)
    fun setStates(values: Map<String, Any?>, animate: Map<String, Any?>?)
    fun refresh(sources: List<String>?)
    suspend fun more(source: String)
    suspend fun navigate(to: String, present: String)
    /** `replace: true`: the answer is a screen document, drawn in place of this one. */
    fun replaceScreen(documentJson: String)
    fun back()
    fun open(url: String)
    fun share(title: String?, text: String?, url: String?)
    fun copy(text: String)
    fun haptic(style: String)
    /** One toast at a time: a new one replaces the last. [action] is its one button ("Undo"); [durationMs] how long it stays (2,000 to 10,000). */
    fun toast(message: String, style: String, action: ToastAction? = null, durationMs: Long? = null)
    /** A write (an `http` other than `GET`) just succeeded: the extension's accessory refreshes (README § 2.1). */
    fun wrote()
    /** A file for a `download` action to stream into, deleted when the screen goes. */
    fun tempFile(): java.io.File
    /** Hands a downloaded [file] to the person: `save` asks where to keep it, `share` opens the share sheet. False when they cancel the save dialog. */
    suspend fun deliver(file: java.io.File, name: String, mime: String, mode: String): Boolean
    /** `capture`: opens the `photo` field named [field] (`"<form id>.<name>"` or its `bind` path); quietly nothing when no such field is on the screen. */
    suspend fun capture(field: String)
    suspend fun confirm(title: String, message: String?, confirm: String?, cancel: String?, destructive: Boolean): Boolean
    /** A fresh check of the person for the extension (the fingerprint); null when they back out. */
    suspend fun stepUp(reason: String): String?
    fun scrollTo(id: String, anchor: String, animate: Boolean)
    /**
     * Revision 4's `allowNotifications` (README § 4.5): asks the person to let the app show notifications, unless they
     * already decided; true when they show. Null: the phone can't ask from here (no screen to ask on).
     */
    suspend fun allowNotifications(): Boolean? = null
}

/** A toast's button: its label and what tapping it runs, in the context of the screen that showed the toast. */
class ToastAction(val label: String, val run: suspend () -> Unit)

/** The renderer's evaluation of values at the moment an action runs: [eval] reads state, data and the extra roots (`event`, `result`). */
fun interface ActionEval {
    fun eval(value: Any?, extra: Map<String, Any?>): Any?
}

/** An `http` action's answer (`result` in `then` and `catch`). */
class HttpResult(val status: Int, val body: Any?) {
    val ok: Boolean get() = status in 200..299
    fun asValue(): Map<String, Any?> = linkedMapOf("status" to status.toDouble(), "body" to body)
}

/** A failed action with nothing to `catch` it: the message for the toast, stops the list. */
class ActionFailed(override val message: String, val result: HttpResult? = null) : Exception(message)

/** The person backed out of a confirm or a step-up: stops the list quietly. */
class ActionCancelled : Exception()

class ActionRunner(private val host: ActionHost, private val evaluator: ActionEval) {
    /** Runs one action or a list, in order, each waiting for the one before; a failure without a `catch` becomes a toast. */
    suspend fun run(actions: Any?, extra: Map<String, Any?> = emptyMap()) {
        try {
            runList(actions, extra)
        } catch (e: ActionFailed) {
            host.toast(e.message, "error")
        } catch (_: ActionCancelled) {
        }
    }

    private suspend fun runList(actions: Any?, extra: Map<String, Any?>) {
        val list = when (actions) { null -> emptyList(); is List<*> -> actions; else -> listOf(actions) }
        for (a in list) {
            val m = a as? Map<*, *> ?: continue
            @Suppress("UNCHECKED_CAST") runOne(m as Map<String, Any?>, extra)
        }
    }

    private fun ev(v: Any?, extra: Map<String, Any?>) = evaluator.eval(v, extra)

    private suspend fun runOne(a: Map<String, Any?>, extra: Map<String, Any?>) {
        if (a.containsKey("if") && !app.ownwing.adaptive.expr.Values.truthy(ev(a["if"], extra))) return
        when (a["do"]) {
            "http" -> http(a, extra)
            "navigate" -> {
                val to = ev(a["to"], extra) as? String ?: return
                if (!Paths.valid(to)) { println("adaptive: refused a path that leaves the extension: $to"); return }
                host.navigate(to, ev(a["present"], extra) as? String ?: "push")
            }
            "back" -> host.back()
            "set" -> {
                val animate = (ev(a["animate"], extra) as? Map<*, *>)?.let { @Suppress("UNCHECKED_CAST") (it as Map<String, Any?>) }
                if (a["values"] is Map<*, *>) {
                    val vs = LinkedHashMap<String, Any?>()
                    for ((k, v) in a["values"] as Map<*, *>) vs[k as String] = ev(v, extra)
                    host.setStates(vs, animate)
                } else (a["state"] as? String)?.let { host.setState(it, ev(a["value"], extra), animate) }
            }
            "refresh" -> host.refresh((ev(a["sources"], extra) as? List<*>)?.filterIsInstance<String>())
            "more" -> (a["source"] as? String)?.let { host.more(it) }
            "open" -> (ev(a["url"], extra) as? String)?.takeIf { it.startsWith("https://") }?.let { host.open(it) }
            "share" -> host.share(ev(a["title"], extra) as? String, ev(a["text"], extra) as? String, ev(a["url"], extra) as? String)
            "copy" -> {
                host.copy(ev(a["text"], extra)?.let { app.ownwing.adaptive.expr.Values.str(it) } ?: "")
                (ev(a["toast"], extra) as? String)?.let { host.toast(it, "info") }
            }
            "haptic" -> host.haptic(ev(a["style"], extra) as? String ?: "selection")
            "confirm" -> confirm(a, extra)
            "toast" -> {
                val act = a["action"] as? Map<*, *>
                val label = act?.let { ev(it["label"], extra) as? String }
                val toastAction = if (act != null && !label.isNullOrEmpty()) ToastAction(label) { runList(act["action"], extra) } else null
                val ms = (ev(a["duration"], extra) as? Double)?.toLong()?.coerceIn(2000L, 10000L)
                host.toast(ev(a["message"], extra)?.let { app.ownwing.adaptive.expr.Values.str(it) } ?: "", ev(a["style"], extra) as? String ?: "info", toastAction, ms)
            }
            "download" -> download(a, extra)
            "capture" -> (ev(a["field"], extra) as? String)?.let { host.capture(it) }
            "scroll" -> (a["to"] as? String)?.let { host.scrollTo(it, ev(a["anchor"], extra) as? String ?: "start", a["animate"] != false) }
            "allowNotifications" -> allowNotifications(a, extra)
            else -> println("adaptive: an action this version doesn't know: ${a["do"]}")
        }
    }

    /** `download` (README § 4.5): fetch, stream to a temporary file, hand it to the person; failures as `http`'s. */
    private suspend fun download(a: Map<String, Any?>, extra: Map<String, Any?>) {
        val method = (ev(a["method"], extra) as? String ?: "GET").uppercase()
        val path = ev(a["path"], extra) as? String
        if (path == null || !Paths.valid(path)) throw ActionFailed(t("android.adaptive.bad_path", "Something went wrong."))
        val body = if (a.containsKey("body")) ev(a["body"], extra) else null
        val progress = a["progress"] as? String
        val mode = if (ev(a["mode"], extra) == "share") "share" else "save"
        if (host.offline) throw ActionFailed(t("android.adaptive.offline_action", "You're offline."))
        val file = host.tempFile()
        val result: DownloadResult
        try {
            val headers = HashMap<String, String>()
            (extra[STEP_UP] as? String)?.let { headers["X-OwnWing-Step-Up"] = it }
            if (a["stepUp"] == true && !headers.containsKey("X-OwnWing-Step-Up")) headers["X-OwnWing-Step-Up"] = host.stepUp(ev(a["reason"], extra) as? String ?: "") ?: throw ActionCancelled()
            progress?.let { host.setState(it, 0.0, null) }
            var last = -1.0
            val report: (Double) -> Unit = { v -> if (progress != null && v - last >= 0.01) { last = v; host.setState(progress, v, null) } }
            suspend fun go() = try { host.transport.download(method, path, body, headers, file, MAX_DOWNLOAD, report) } catch (e: CancellationException) { throw e } catch (e: SignedOut) { throw e } catch (e: NotReachable) { app.ownwing.adaptive.net.DownloadAnswer(0, "", null, """{"error":${JsonValues.stringify(e.message ?: "")}}""") }
            var r = go()
            if (r.status == 403 && !headers.containsKey("X-OwnWing-Step-Up") && (try { (JsonValues.parse(r.error) as? Map<*, *>)?.get("stepUp") == true } catch (_: Exception) { false })) {
                headers["X-OwnWing-Step-Up"] = host.stepUp(ev(a["reason"], extra) as? String ?: "") ?: throw ActionCancelled()
                r = go()
            }
            result = DownloadResult(r)
        } finally {
            progress?.let { host.setState(it, null, null) }
        }
        val r = result.answer
        if (r.tooLarge) { file.delete(); throw ActionFailed(t("android.adaptive.download_too_large", "Too large")) }
        if (!r.ok) {
            file.delete()
            val parsed = r.error.takeIf { it.isNotBlank() }?.let { try { JsonValues.parse(it) } catch (_: Exception) { null } }
            val failed = HttpResult(r.status, parsed)
            if (a["catch"] != null) runList(a["catch"], extra + mapOf("result" to failed.asValue())) else throw ActionFailed(failureMessage(failed), failed)
            return
        }
        val name = r.filename ?: (ev(a["filename"], extra) as? String)?.takeIf { it.isNotBlank() } ?: path.substringBefore('?').substringAfterLast('/').ifEmpty { "download" }
        val done = host.deliver(file, name, r.contentType.substringBefore(';').ifBlank { "application/octet-stream" }, mode)
        if (!done) throw ActionCancelled()
        runList(a["then"], extra + mapOf("result" to HttpResult(r.status, linkedMapOf("filename" to name)).asValue()))
    }

    private class DownloadResult(val answer: app.ownwing.adaptive.net.DownloadAnswer)

    private suspend fun confirm(a: Map<String, Any?>, extra: Map<String, Any?>) {
        val ok = host.confirm(
            ev(a["title"], extra)?.toString() ?: "", ev(a["message"], extra) as? String,
            ev(a["confirm"], extra) as? String, ev(a["cancel"], extra) as? String, ev(a["role"], extra) == "destructive",
        )
        if (!ok) throw ActionCancelled()
        if (a["stepUp"] == true) {
            // the fresh check serves the http actions in its `then` (README § 4.5.2)
            val token = host.stepUp(ev(a["reason"], extra) as? String ?: "") ?: throw ActionCancelled()
            runList(a["then"], extra + mapOf(STEP_UP to token))
        } else runList(a["then"], extra)
    }

    private suspend fun http(a: Map<String, Any?>, extra: Map<String, Any?>) {
        val method = (ev(a["method"], extra) as? String ?: "POST").uppercase()
        val path = ev(a["path"], extra) as? String
        if (path == null || !Paths.valid(path)) throw ActionFailed(t("android.adaptive.bad_path", "Something went wrong."))
        val body = if (a.containsKey("body")) ev(a["body"], extra) else null
        val multipart = ev(a["encoding"], extra) == "multipart"
        val busy = a["busy"] as? String
        if (method != "GET" && host.offline) throw ActionFailed(t("android.adaptive.offline_action", "You're offline."))
        busy?.let { host.setState(it, true, null) }
        var result: HttpResult
        try {
            val headers = HashMap<String, String>()
            (extra[STEP_UP] as? String)?.let { headers["X-OwnWing-Step-Up"] = it }
            if (a["stepUp"] == true && !headers.containsKey("X-OwnWing-Step-Up")) {
                headers["X-OwnWing-Step-Up"] = host.stepUp(ev(a["reason"], extra) as? String ?: "") ?: throw ActionCancelled()
            }
            val progress = (a["progress"] as? String)?.takeIf { multipart }
            var last = -1.0
            val report: ((Double) -> Unit)? = progress?.let { p -> { v -> if (v - last >= 0.01 || v >= 1.0) { last = v; host.setState(p, v, null) } } }
            progress?.let { host.setState(it, 0.0, null) }
            try {
                result = call(method, path, body, multipart, headers, report)
                if (result.status == 403 && needsStepUp(result) && !headers.containsKey("X-OwnWing-Step-Up")) {
                    headers["X-OwnWing-Step-Up"] = host.stepUp(ev(a["reason"], extra) as? String ?: "") ?: throw ActionCancelled()
                    last = -1.0
                    result = call(method, path, body, multipart, headers, report)
                }
            } finally {
                progress?.let { host.setState(it, null, null) }
            }
        } finally {
            busy?.let { host.setState(it, false, null) }
        }
        val withResult = extra + mapOf("result" to result.asValue())
        if (result.ok) {
            if (method != "GET") host.wrote()
            if (a["replace"] == true && result.body is Map<*, *>) host.replaceScreen(JsonValues.stringify(result.body))
            when (val r = a["refresh"]) { true -> host.refresh(null); is List<*> -> host.refresh(r.filterIsInstance<String>()) }
            runList(a["then"], withResult)
        } else {
            if (a["catch"] != null) runList(a["catch"], withResult)
            else throw ActionFailed(failureMessage(result), result)
        }
    }

    /** `allowNotifications`: `then` with `result: {status: 200, body: {granted}}`; `catch` (or nothing) when the phone couldn't ask. */
    private suspend fun allowNotifications(a: Map<String, Any?>, extra: Map<String, Any?>) {
        val granted = host.allowNotifications()
        if (granted == null) {
            runList(a["catch"], extra + mapOf("result" to HttpResult(0, linkedMapOf("error" to null)).asValue()))
            return
        }
        runList(a["then"], extra + mapOf("result" to HttpResult(200, linkedMapOf("granted" to granted)).asValue()))
    }

    private fun needsStepUp(r: HttpResult) = (r.body as? Map<*, *>)?.get("stepUp") == true

    private fun failureMessage(r: HttpResult): String {
        val err = (r.body as? Map<*, *>)?.get("error")
        if (err is String && err.isNotBlank()) return err
        return if (r.status == 0) t("android.adaptive.unreachable", "Couldn't reach the app.") else t("android.adaptive.went_wrong", "Something went wrong.")
    }

    private suspend fun call(method: String, path: String, body: Any?, multipart: Boolean, headers: Map<String, String>, onProgress: ((Double) -> Unit)? = null): HttpResult = try {
        val r = host.transport.send(method, path, body, multipart, headers, onProgress)
        val parsed = r.body.takeIf { it.isNotBlank() }?.let { try { JsonValues.parse(it) } catch (_: Exception) { null } }
        HttpResult(r.status, parsed)
    } catch (e: CancellationException) {
        throw e
    } catch (e: SignedOut) {
        throw e
    } catch (e: NotReachable) {
        HttpResult(0, linkedMapOf("error" to (e.message ?: "")))
    }

    companion object {
        /** The step-up token a `confirm` got, carried to the `http` actions in its `then`. */
        const val STEP_UP = "\u0000stepUp"
        /** A download is at most 200 MiB (README § 15). */
        const val MAX_DOWNLOAD = 200L * 1024 * 1024
    }
}
