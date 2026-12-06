package app.ownwing.adaptive

import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.expr.Evaluator
import app.ownwing.adaptive.live.LiveDocuments
import app.ownwing.adaptive.live.LiveMath
import app.ownwing.adaptive.live.LiveControl
import app.ownwing.adaptive.live.Noise
import app.ownwing.adaptive.live.NotificationStatus
import app.ownwing.adaptive.model.EnvStore
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Revision 4 (packages/contracts/ui/README.md § 17): the timer ring's vectors, the live document (§ 2.2) read leniently and
 * what the phone makes of it, `env.notifications`, `allowNotifications`, ambient screens (§ 2.3) and the focus sounds.
 */
class RevisionFourTest {
    private val contracts = File(System.getProperty("ownwing.contracts"))

    @Test fun ringVectors() {
        val ring = Json.parseToJsonElement(File(contracts, "ui/vectors.json").readText()).jsonObject["timers"]!!.jsonObject["ring"]!!.jsonObject["cases"]!!.jsonArray
        assertTrue(ring.size >= 20)
        val failures = ArrayList<String>()
        for (c in ring) {
            val o = c.jsonObject
            val s = o["spec"]!!.jsonObject
            val spec = TimerSpec(s["countdown"]!!.jsonPrimitive.boolean, s["at"]!!.jsonPrimitive.let { if (it.content == "null") null else it.double.toLong() }, s["running"]!!.jsonPrimitive.boolean, s["base"]!!.jsonPrimitive.double)
            val total = o["total"]?.jsonPrimitive?.let { if (it.content == "null") null else it.double }
            val show = o["show"]?.jsonPrimitive?.content
            val got = TimerMath.ringFraction(spec, o["now"]!!.jsonPrimitive.double.toLong(), total, show)
            val want = o["expect"]!!.jsonPrimitive.double
            if (Math.abs(got - want) > 1e-9) failures += "${o["name"]}: $got, expected $want"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    // --- the live document ---

    @Test fun theExampleLiveDocument() {
        val doc = LiveDocuments.parse(File(contracts, "ui/examples/live/live.json").readText())!!
        val a = doc.activity!!
        assertEquals("round-3f9a", a.id)
        assertEquals("Focus", a.title)
        assertEquals("Write the report", a.subtitle)
        assertEquals("#E5533D", a.color)
        assertEquals(1765012345000L, a.timer!!.until)
        assertTrue(a.timer!!.countdown)
        assertEquals(1500000.0, a.timer!!.total!!, 0.0)
        assertEquals(listOf("pause", "skip"), a.actions.map { it.id })
        assertEquals("POST", a.actions[0].method)
        assertEquals("/api/ui/timer", a.open)
        assertEquals("brown", a.sound)
        assertEquals(0.4, a.volume, 0.0)
        assertEquals(listOf("end-3f9a"), doc.alerts.map { it.id })
        assertTrue(doc.alerts[0].actions)
        assertEquals(1765012345000L, doc.refreshAt)
    }

    @Test fun whatIsNotALiveDocumentIsAFailedFetch() {
        assertNull(LiveDocuments.parse("not json"))
        assertNull(LiveDocuments.parse("[]"))
        assertNull(LiveDocuments.parse("""{"activity": null}"""))
        assertNull(LiveDocuments.parse("""{"version": 2, "activity": null}"""))
        // nothing running: the platform ends what it shows
        val none = LiveDocuments.parse("""{"version": 1, "activity": null}""")!!
        assertNull(none.activity)
        assertTrue(none.alerts.isEmpty())
    }

    @Test fun invalidPartsAreDropped() {
        val doc = LiveDocuments.parse("""
            {"version": 1, "extra": true,
             "activity": {"id": "r1", "title": "Focus", "icon": 7, "color": "red", "open": "https://elsewhere.example.com/x", "sound": "rain", "volume": 3,
               "timer": {"since": 1000, "until": 2000},
               "actions": [{"id": "pause", "label": "Pause", "path": "/api/p", "method": "get"},
                           {"id": "a", "label": "A", "path": "/a", "method": "patch", "body": {"x": 1}},
                           {"id": "b", "label": "", "path": "/b"},
                           {"id": "c", "label": "C", "path": "//evil.example.com/c"},
                           {"id": "d", "label": "D", "path": "/d"}, {"id": "e", "label": "E", "path": "/e"}, {"id": "f", "label": "F", "path": "/f"}]},
             "alerts": [{"id": "x", "at": 5, "title": "T"}, {"id": "x", "at": 6, "title": "dup"}, {"id": "y", "title": "no at"}, {"id": "bad id!", "at": 1, "title": "T"}, "nope"],
             "refreshAt": -4}
        """.trimIndent())!!
        val a = doc.activity!!
        assertEquals("timer", a.icon)
        assertNull(a.color)
        assertNull(a.open)
        assertNull(a.sound)
        assertEquals(1.0, a.volume, 0.0)
        // both `since` and `until`: no counter
        assertNull(a.timer)
        // `get` isn't a control's method; an empty label, another host are skipped; three at most
        assertEquals(listOf("a", "d", "e"), a.actions.map { it.id })
        assertEquals("PATCH", a.actions[0].method)
        assertEquals(mapOf("x" to 1.0), a.actions[0].body)
        assertEquals(listOf("x"), doc.alerts.map { it.id })
        assertEquals("T", doc.alerts[0].title)
        assertTrue(doc.alerts[0].sound)
        assertFalse(doc.alerts[0].actions)
        assertNull(doc.refreshAt)
    }

    @Test fun anActivityWithoutItsIdOrTitleOrTooLargeIsNone() {
        assertNull(LiveDocuments.parse("""{"version": 1, "activity": {"title": "Focus"}}""")!!.activity)
        assertNull(LiveDocuments.parse("""{"version": 1, "activity": {"id": "r1"}}""")!!.activity)
        assertNull(LiveDocuments.parse("""{"version": 1, "activity": {"id": "R1", "title": "Focus"}}""")!!.activity)
        val big = "x".repeat(5000)
        assertNull(LiveDocuments.parse("""{"version": 1, "activity": {"id": "r1", "title": "Focus", "subtitle": "$big"}}""")!!.activity)
        // a title beyond 80 characters is cut, by code points
        val long = "é".repeat(100)
        assertEquals(80, LiveDocuments.parse("""{"version": 1, "activity": {"id": "r1", "title": "$long"}}""")!!.activity!!.title.codePointCount(0, 80))
    }

    @Test fun aControlRidesInAnIntentAsJson() {
        val c = LiveDocuments.parse("""{"version": 1, "activity": {"id": "r1", "title": "F", "actions": [{"id": "skip", "label": "Skip", "icon": "skip", "path": "/api/timer/skip", "method": "PUT", "body": {"n": [1, "a"]}}]}}""")!!.activity!!.actions[0]
        assertEquals(c, LiveControl.fromJson(c.json()))
        assertNull(LiveControl.fromJson("{"))
    }

    @Test fun theCounterTheProgressAndTheSound() {
        val doc = LiveDocuments.parse(File(contracts, "ui/examples/live/live.json").readText())!!
        val a = doc.activity!!
        val t = a.timer!!
        val until = t.until!!
        // a running countdown counts down to `until`; 10 minutes left of 25: 60 % done
        assertEquals(until, LiveMath.chronometerWhen(t, until - 600_000))
        assertEquals(0.6, LiveMath.progress(t, until - 600_000)!!, 1e-9)
        assertEquals("brown", LiveMath.sound(a, until - 600_000))
        // it has ended: no chronometer (it would go below zero), 0 shown, silence
        assertNull(LiveMath.chronometerWhen(t, until + 1))
        assertEquals(0.0, LiveMath.shown(t, until + 1), 0.0)
        assertEquals(1.0, LiveMath.progress(t, until + 1)!!, 0.0)
        assertNull(LiveMath.sound(a, until + 1))
        // paused: the value as text, no sound
        val paused = t.copy(running = false, base = 90_500.0)
        assertNull(LiveMath.chronometerWhen(paused, 0))
        assertEquals(91_000.0, LiveMath.shown(paused, 0), 0.0)
        assertNull(LiveMath.sound(a.copy(timer = paused), 0))
        // a count up shows base + now - since: the chronometer counts from since - base
        val up = app.ownwing.adaptive.live.LiveTimer(since = 1_000_000, until = null, running = true, base = 5_000.0, total = 20_000.0)
        assertEquals(995_000L, LiveMath.chronometerWhen(up, 1_002_000))
        assertEquals(0.35, LiveMath.progress(up, 1_002_000)!!, 1e-9)
        assertNull(LiveMath.progress(up.copy(total = null), 1_002_000))
    }

    @Test fun alarms() {
        val doc = LiveDocuments.parse("""{"version": 1, "activity": {"id": "r1", "title": "F", "timer": {"until": 5000, "total": 10000}},
            "alerts": [{"id": "b", "at": 9000, "title": "B"}, {"id": "a", "at": 3000, "title": "A"}, {"id": "gone", "at": 500, "title": "G"}], "refreshAt": 8000}""")!!
        // one whose time has passed is skipped; the rest by time
        assertEquals(listOf("a", "b"), LiveMath.alerts(doc, 1000).map { it.id })
        // the countdown's end comes before `refreshAt`: fetch again then
        assertEquals(5000L, LiveMath.nextWake(doc, 1000))
        assertEquals(8000L, LiveMath.nextWake(doc, 6000))
        assertNull(LiveMath.nextWake(doc, 9000))
        // a paused countdown doesn't wake anything
        val paused = LiveDocuments.parse("""{"version": 1, "activity": {"id": "r1", "title": "F", "timer": {"until": 5000, "running": false}}}""")!!
        assertNull(LiveMath.nextWake(paused, 1000))
        assertEquals(LiveMath.code("live:sample"), LiveMath.code("live:sample"))
        assertTrue(LiveMath.code("live:sample") >= 0)
    }

    // --- notifications ---

    @Test fun notificationStatus() {
        assertEquals("granted", NotificationStatus.of(34, enabled = true, asked = false))
        assertEquals("default", NotificationStatus.of(34, enabled = false, asked = false))
        assertEquals("denied", NotificationStatus.of(34, enabled = false, asked = true))
        // before Android 13 there is nothing to ask: off means the person turned them off
        assertEquals("denied", NotificationStatus.of(32, enabled = false, asked = false))
        assertEquals("granted", NotificationStatus.of(26, enabled = true, asked = false))
        assertEquals("unsupported", NotificationStatus.of(34, enabled = false, asked = false, supported = false))
    }

    @Test fun envHeightOrientationNotifications() {
        val env = EnvStore(Fixtures.env).also { it.ticking = false }
        env.width.value = 411.0; env.height.value = 800.0
        assertEquals("portrait", Evaluator.evaluate("env.orientation", mapOf("env" to env), env).value)
        assertEquals(800.0, Evaluator.evaluate("env.height", mapOf("env" to env), env).value)
        env.width.value = 900.0; env.height.value = 380.0
        assertEquals("landscape", Evaluator.evaluate("env.orientation", mapOf("env" to env), env).value)
        assertEquals("regular", Evaluator.evaluate("env.sizeClass", mapOf("env" to env), env).value)
        env.notifications.value = "granted"
        assertEquals("granted", Evaluator.evaluate("env.notifications", mapOf("env" to env), env).value)
    }

    @Test fun allowNotificationsAnswersGranted() = runBlocking {
        val asked = object : LiveHost() { override suspend fun allowNotifications(): Boolean? = true }
        ActionRunner(asked) { v, extra -> ev(v, extra) }.run(JsonValues.parse("""{"do":"allowNotifications","then":{"do":"toast","message":"=str(result.body.granted)"}}"""))
        assertEquals(listOf("toast info true"), asked.log)
        val refused = object : LiveHost() { override suspend fun allowNotifications(): Boolean? = false }
        ActionRunner(refused) { v, extra -> ev(v, extra) }.run(JsonValues.parse("""{"do":"allowNotifications","then":{"do":"toast","message":"=str(result.status) + ' ' + str(result.body.granted)"}}"""))
        assertEquals(listOf("toast info 200 false"), refused.log)
        // the phone can't ask here: `catch`, else nothing
        val cannot = LiveHost()
        ActionRunner(cannot) { v, extra -> ev(v, extra) }.run(JsonValues.parse("""[{"do":"allowNotifications","then":{"do":"haptic"},"catch":{"do":"toast","message":"no"}},{"do":"allowNotifications","then":{"do":"haptic"}}]"""))
        assertEquals(listOf("toast info no"), cannot.log)
    }

    /** A screen's host that only logs; [allowNotifications] as each test says. */
    open class LiveHost : ActionHost {
        val log = ArrayList<String>()
        override val transport: app.ownwing.adaptive.net.Transport = FakeTransport(emptyMap())
        override val offline = false
        override fun setState(path: String, value: Any?, animate: Map<String, Any?>?) {}
        override fun setStates(values: Map<String, Any?>, animate: Map<String, Any?>?) {}
        override fun refresh(sources: List<String>?) {}
        override suspend fun more(source: String) {}
        override suspend fun navigate(to: String, present: String) {}
        override fun replaceScreen(documentJson: String) {}
        override fun back() {}
        override fun open(url: String) {}
        override fun share(title: String?, text: String?, url: String?) {}
        override fun copy(text: String) {}
        override fun haptic(style: String) { log += "haptic $style" }
        override fun toast(message: String, style: String, action: ToastAction?, durationMs: Long?) { log += "toast $style $message" }
        override fun wrote() {}
        override fun tempFile(): File = File.createTempFile("dlf", ".tmp")
        override suspend fun deliver(file: File, name: String, mime: String, mode: String) = true
        override suspend fun capture(field: String) {}
        override suspend fun confirm(title: String, message: String?, confirm: String?, cancel: String?, destructive: Boolean) = true
        override suspend fun stepUp(reason: String): String? = null
        override fun scrollTo(id: String, anchor: String, animate: Boolean) {}
    }

    private fun ev(x: Any?, extra: Map<String, Any?>): Any? = when (x) {
        is String -> if (x.startsWith("=")) Evaluator.evaluate(x.substring(1), extra + mapOf("env" to Fixtures.env), Fixtures.env).value else x
        is List<*> -> x.map { ev(it, extra) }
        is Map<*, *> -> x.entries.associate { it.key as String to ev(it.value, extra) }
        else -> x
    }

    // --- ambient screens ---

    @Test fun ambientSpec() {
        assertNull(AmbientSpec.of(null))
        assertNull(AmbientSpec.of(true))
        assertEquals(AmbientSpec(keepAwake = true, dimSeconds = 0, shift = true), AmbientSpec.of(emptyMap<String, Any?>()))
        assertEquals(AmbientSpec(false, 60, false), AmbientSpec.of(mapOf("keepAwake" to false, "dim" to 60.0, "shift" to false)))
        // `dim`: 0 never, else 10 to 3600 seconds
        assertEquals(10, AmbientSpec.of(mapOf("dim" to 3.0))!!.dimSeconds)
        assertEquals(3600, AmbientSpec.of(mapOf("dim" to 99999.0))!!.dimSeconds)
        assertEquals(0, AmbientSpec.of(mapOf("dim" to -5.0))!!.dimSeconds)
        assertEquals(0, AmbientSpec.of(mapOf("dim" to "=state.x"))!!.dimSeconds)
        // the example
        val ex = JsonValues.parse(File(contracts, "ui/examples/ambient.json").readText()) as Map<*, *>
        assertEquals(AmbientSpec(true, 60, true), AmbientSpec.of(ex["ambient"]))
    }

    @Test fun theBurnInShiftWalksEightStepsWithinSixPoints() {
        // the cycle every platform walks (README § 2.3): step k = minutes since the epoch % 8
        assertEquals(listOf(0.0 to 0.0, 4.0 to -4.0, 6.0 to 0.0, 4.0 to 4.0, 0.0 to 6.0, -4.0 to 4.0, -6.0 to 0.0, -4.0 to -4.0), (0L until 8L).map { AmbientShift.at(it * 60_000L) })
        assertEquals(4.0 to -4.0, AmbientShift.at(9 * 60_000L + 30_000L))
        val seen = (0 until 8).map { AmbientShift.at(1_800_000_000_000L + it * 60_000L) }
        assertEquals(8, seen.toSet().size)
        for ((x, y) in AmbientShift.steps) assertTrue(Math.hypot(x, y) <= 6.0)
        // the same minute, the same place; eight minutes later, the same again
        assertEquals(AmbientShift.at(1_800_000_000_000L), AmbientShift.at(1_800_000_059_999L))
        assertEquals(AmbientShift.at(1_800_000_000_000L), AmbientShift.at(1_800_000_000_000L + 8 * 60_000L))
        assertEquals(1_800_000_060_000L, AmbientShift.nextMove(1_800_000_000_001L))
    }

    // --- focus sounds ---

    private fun samples(kind: String, n: Int = 44_100, start: Long = 0): ShortArray = ShortArray(n).also { Noise(kind, 44_100, 7, start).fill(it) }

    private fun crossings(s: ShortArray) = (1 until s.size).count { (s[it - 1] < 0) != (s[it] < 0) }

    @Test fun noises() {
        val white = samples("white"); val pink = samples("pink"); val brown = samples("brown")
        for (s in listOf(white, pink, brown)) assertTrue(s.any { it != 0.toShort() })
        // the deeper the noise, the slower it swings
        assertTrue(crossings(white) > crossings(pink))
        assertTrue(crossings(pink) > crossings(brown))
        // an unknown kind is white noise rather than nothing
        assertNotNull(samples("rain").firstOrNull { it != 0.toShort() })
    }

    @Test fun theTickFallsOnWholeSeconds() {
        // started 250 ms into a second: silent until the next whole second, which clicks
        val s = samples("tick", 44_100, start = 1_800_000_000_250L)
        val firstSound = s.indexOfFirst { Math.abs(it.toInt()) > 50 }
        assertEquals(33_075.0, firstSound.toDouble(), 5.0)
        assertTrue(s.copyOfRange(firstSound + 2000, s.size).all { it == 0.toShort() })
    }
}
