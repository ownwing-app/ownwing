package app.ownwing.adaptive

import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.net.Transport
import app.ownwing.adaptive.net.TransportResponse
import app.ownwing.adaptive.model.Scope
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The actions of README § 4.5 against a fake host: order, `if`, results, errors, offline, step-up. */
class ActionsTest {
    class Host(val t: FakeTransport = FakeTransport(emptyMap())) : ActionHost {
        val log = ArrayList<String>()
        val state = LinkedHashMap<String, Any?>()
        var confirmAnswer = true
        var stepUpToken: String? = "tok"
        override val transport: Transport get() = t
        override var offline = false
        override fun setState(path: String, value: Any?, animate: Map<String, Any?>?) { state[path] = value; log += "set $path" }
        override fun setStates(values: Map<String, Any?>, animate: Map<String, Any?>?) { state.putAll(values); log += "sets ${values.keys}" }
        override fun refresh(sources: List<String>?) { log += "refresh $sources" }
        override suspend fun more(source: String) { log += "more $source" }
        override suspend fun navigate(to: String, present: String) { log += "navigate $to $present" }
        override fun replaceScreen(documentJson: String) { log += "replace" }
        override fun back() { log += "back" }
        override fun open(url: String) { log += "open $url" }
        override fun share(title: String?, text: String?, url: String?) { log += "share" }
        override fun copy(text: String) { log += "copy $text" }
        override fun haptic(style: String) { log += "haptic $style" }
        var toastAction: ToastAction? = null
        var toastMs: Long? = null
        var delivered: String? = null
        var deliverAnswer = true
        override fun toast(message: String, style: String, action: ToastAction?, durationMs: Long?) { log += "toast $style $message"; toastAction = action; toastMs = durationMs }
        var writes = 0
        override fun wrote() { writes++ }
        override fun tempFile(): java.io.File = java.io.File.createTempFile("dlf", ".tmp")
        override suspend fun deliver(file: java.io.File, name: String, mime: String, mode: String): Boolean { delivered = "$mode $name $mime ${file.length()}"; return deliverAnswer }
        override suspend fun capture(field: String) { log += "capture $field" }
        override suspend fun confirm(title: String, message: String?, confirm: String?, cancel: String?, destructive: Boolean): Boolean { log += "confirm $title"; return confirmAnswer }
        override suspend fun stepUp(reason: String): String? { log += "stepUp $reason"; return stepUpToken }
        override fun scrollTo(id: String, anchor: String, animate: Boolean) { log += "scroll $id" }
    }

    private fun runner(h: Host, vars: Map<String, Any?> = mapOf("state" to mapOf("n" to 2.0), "env" to Fixtures.env)) = ActionRunner(h) { v, extra ->
        fun ev(x: Any?): Any? = when (x) {
            is String -> if (x.startsWith("=")) Evaluator.evaluate(x.substring(1), vars + extra, Fixtures.env).value else x
            is List<*> -> x.map { ev(it) }
            is Map<*, *> -> x.entries.associate { it.key as String to ev(it.value) }
            else -> x
        }
        ev(v)
    }

    private fun actions(json: String) = JsonValues.parse(json)

    @Test fun inOrderAndWithIf() = runBlocking {
        val h = Host()
        runner(h).run(actions("""[{"do":"set","state":"a","value":"=state.n + 1"},{"do":"haptic","style":"success"},{"do":"back","if":"=false"},{"do":"copy","text":"hi","toast":"Copied"}]"""))
        assertEquals(listOf("set a", "haptic success", "copy hi", "toast info Copied"), h.log)
        assertEquals(3.0, h.state["a"])
    }

    @Test fun httpSendsTheEvaluatedBodyThenRefreshesAndRunsThenWithTheResult() = runBlocking {
        val t = FakeTransport(emptyMap()).also { it.sendAnswer = { _, _ -> TransportResponse(200, """{"id":"9"}""") } }
        val h = Host(t)
        runner(h).run(actions("""{"do":"http","method":"PATCH","path":"/api/tasks/9","body":{"done":"=not false","n":"=state.n"},"refresh":["tasks"],"then":{"do":"toast","message":"='saved ' + result.body.id"}}"""))
        assertEquals(Triple("PATCH", "/api/tasks/9", linkedMapOf("done" to true, "n" to 2.0)), t.sent[0])
        assertEquals(listOf("refresh [tasks]", "toast info saved 9"), h.log)
        assertEquals(1, h.writes)
    }

    @Test fun aFailureRunsCatchOrBecomesAToastAndStopsTheList() = runBlocking {
        val t = FakeTransport(emptyMap()).also { it.sendAnswer = { _, _ -> TransportResponse(422, """{"error":"Too long"}""") } }
        val h = Host(t)
        runner(h).run(actions("""[{"do":"http","path":"/api/x"},{"do":"haptic"}]"""))
        assertEquals(listOf("toast error Too long"), h.log)
        val h2 = Host(t)
        runner(h2).run(actions("""{"do":"http","path":"/api/x","catch":{"do":"toast","message":"=result.status + ' ' + result.body.error","style":"error"}}"""))
        assertEquals(listOf("toast error 422 Too long"), h2.log)
    }

    @Test fun offlineSendsNothing() = runBlocking {
        val h = Host().also { it.offline = true }
        runner(h).run(actions("""{"do":"http","method":"POST","path":"/api/x"}"""))
        assertTrue(h.t.sent.isEmpty())
        assertTrue(h.log.single().startsWith("toast error"))
    }

    @Test fun aPathOnAnotherHostIsRefused() = runBlocking {
        val h = Host()
        runner(h).run(actions("""[{"do":"navigate","to":"https://evil.example/x"},{"do":"http","path":"//evil.example/x"}]"""))
        assertTrue(h.t.sent.isEmpty())
        assertTrue(h.log.none { it.startsWith("navigate") })
    }

    @Test fun confirmCancelledStopsQuietlyAndStepUpGoesWithTheThenHttp() = runBlocking {
        val h = Host().also { it.confirmAnswer = false }
        runner(h).run(actions("""{"do":"confirm","title":"Delete?","stepUp":true,"then":{"do":"http","method":"DELETE","path":"/api/x"}}"""))
        assertEquals(listOf("confirm Delete?"), h.log)
        val h2 = Host()
        runner(h2).run(actions("""{"do":"confirm","title":"Delete?","stepUp":true,"reason":"Delete all","then":{"do":"http","method":"DELETE","path":"/api/x"}}"""))
        assertEquals(listOf("confirm Delete?", "stepUp Delete all"), h2.log)
        assertEquals("tok", h2.t.sentHeaders.single()["X-OwnWing-Step-Up"])
    }

    @Test fun a403AskingForStepUpIsRepeatedOnceWithIt() = runBlocking {
        var n = 0
        val t = FakeTransport(emptyMap()).also { it.sendAnswer = { _, _ -> if (n++ == 0) TransportResponse(403, """{"stepUp":true}""") else TransportResponse(200, "{}") } }
        val h = Host(t)
        runner(h).run(actions("""{"do":"http","method":"DELETE","path":"/api/x","reason":"Because"}"""))
        assertEquals(2, t.sent.size)
        assertNull(t.sentHeaders[0]["X-OwnWing-Step-Up"])
        assertEquals("tok", t.sentHeaders[1]["X-OwnWing-Step-Up"])
    }

    @Test fun aBackedOutStepUpCancelsQuietly() = runBlocking {
        val h = Host().also { it.stepUpToken = null }
        runner(h).run(actions("""{"do":"http","method":"DELETE","path":"/api/x","stepUp":true}"""))
        assertTrue(h.t.sent.isEmpty())
        assertTrue(h.log.none { it.startsWith("toast") })
    }

    @Test fun busyIsSetWhileItRuns() = runBlocking {
        val h = Host()
        runner(h).run(actions("""{"do":"http","path":"/api/x","busy":"saving"}"""))
        assertEquals(listOf("set saving", "set saving"), h.log)
        assertEquals(false, h.state["saving"])
    }

    @Test fun anUnknownActionDoesNothing() = runBlocking {
        val h = Host()
        runner(h).run(actions("""[{"do":"teleport"},{"do":"haptic"}]"""))
        assertEquals(listOf("haptic selection"), h.log)
    }

    // --- revision 3 ---

    @Test fun aToastKeepsItsButtonAndDuration() = runBlocking {
        val h = Host()
        runner(h).run(actions("""{"do":"toast","message":"Deleted","action":{"label":"Undo","action":{"do":"set","state":"undone","value":true}},"duration":99999}"""))
        assertEquals("Undo", h.toastAction!!.label)
        assertEquals(10000L, h.toastMs)
        h.toastAction!!.run()
        assertEquals(true, h.state["undone"])
        runner(h).run(actions("""{"do":"toast","message":"Hi","duration":10}"""))
        assertNull(h.toastAction); assertEquals(2000L, h.toastMs)
    }

    @Test fun aDownloadIsStreamedThenHandedOver() = runBlocking {
        val h = Host()
        h.t.downloads["/api/report.pdf"] = Triple(200, "march.pdf", ByteArray(5000))
        runner(h).run(actions("""{"do":"download","path":"/api/report.pdf","progress":"p","mode":"share","then":{"do":"toast","message":"='saved ' + result.body.filename"}}"""))
        assertEquals("share march.pdf application/pdf 5000", h.delivered)
        assertEquals(listOf("GET /api/report.pdf"), h.t.downloaded)
        assertEquals(null, h.state["p"])
        assertTrue(h.log.contains("toast info saved march.pdf"))
    }

    @Test fun aDownloadFailsLikeHttpAndACancelStopsQuietly() = runBlocking {
        val h = Host()
        h.t.downloads["/api/x"] = Triple(422, null, """{"error":"No data"}""".toByteArray())
        runner(h).run(actions("""{"do":"download","path":"/api/x"}"""))
        assertEquals("toast error No data", h.log.last())
        val h2 = Host()
        h2.t.downloads["/api/y"] = Triple(200, null, ByteArray(10)); h2.deliverAnswer = false
        runner(h2).run(actions("""{"do":"download","path":"/api/y","then":{"do":"haptic"}}"""))
        assertTrue(h2.log.none { it.startsWith("toast") || it.startsWith("haptic") })
        val h3 = Host(); h3.offline = true
        runner(h3).run(actions("""{"do":"download","path":"/api/y"}"""))
        assertEquals("toast error You're offline.", h3.log.last())
    }

    @Test fun aMultipartHttpReportsItsProgress() = runBlocking {
        val h = Host()
        runner(h).run(actions("""{"do":"http","path":"/api/up","encoding":"multipart","body":{"a":"b"},"progress":"up"}"""))
        assertEquals(null, h.state["up"])
        assertTrue(h.log.count { it == "set up" } >= 2)
    }

    @Test fun captureNamesAField() = runBlocking {
        val h = Host()
        runner(h).run(actions("""{"do":"capture","field":"receipt.photo"}"""))
        assertEquals(listOf("capture receipt.photo"), h.log)
    }
}
