package app.ownwing.adaptive

import app.ownwing.adaptive.doc.Documents
import app.ownwing.adaptive.doc.FileScreenCache
import app.ownwing.adaptive.doc.CachedScreen
import app.ownwing.adaptive.doc.Parsed
import app.ownwing.adaptive.model.Phase
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.model.StateStore
import app.ownwing.adaptive.net.Paths
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The documents of packages/contracts/ui/examples/ decode; the limits and versions of README § 13 and § 15. */
class DocumentTest {
    @Test fun everyExampleDecodes() {
        for (n in listOf("tasks", "task", "task-new", "settings", "overview", "planner-month", "planner-week")) {
            val p = Documents.parse(Fixtures.example(n))
            assertTrue("$n: $p", p is Parsed.Ok)
            val d = (p as Parsed.Ok).doc
            assertEquals(1, d.version)
            assertNotNull(d.body.type)
        }
    }

    @Test fun theWeekViewKeepsItsStateSourcesAndToolbar() {
        val d = (Documents.parse(Fixtures.example("planner-week")) as Parsed.Ok).doc
        assertEquals(listOf("week", "scale", "gutter", "drag", "adding", "draft"), d.state.keys.toList())
        assertEquals(listOf("events"), d.data.map { it.name })
        assertEquals("items", d.data[0].select)
        assertEquals(listOf("events"), d.data[0].on)
        assertEquals("/api/ui/events", d.eventsUrl)
        assertEquals(3, d.toolbar.size)
        assertEquals("vstack", d.body.type)
    }

    @Test fun aNewerVersionIsThePlaceholderAlone() {
        assertEquals(Parsed.TooNew(2), Documents.parse("""{"version": 2, "body": {"type": "vstack"}}"""))
    }

    @Test fun anUnknownBlockAndPropertyStillDecode() {
        val p = Documents.parse("""{"version": 1, "body": {"type": "hologram", "glow": 3, "fallback": {"type": "text", "text": "hi"}}}""")
        assertTrue(p is Parsed.Ok)
        assertEquals("hologram", (p as Parsed.Ok).doc.body.type)
        assertEquals("text", p.doc.body.block("fallback")?.type)
    }

    @Test fun limitsAreEnforced() {
        val deep = (1..60).fold("""{"type":"text","text":"x"}""") { inner, _ -> """{"type":"vstack","children":[$inner]}""" }
        assertEquals(Parsed.TooLarge, Documents.parse("""{"version":1,"body":$deep}"""))
        val many = (1..5001).joinToString(",") { """{"type":"spacer"}""" }
        assertEquals(Parsed.TooLarge, Documents.parse("""{"version":1,"body":{"type":"vstack","children":[$many]}}"""))
        val big = "x".repeat(520 * 1024)
        assertEquals(Parsed.TooLarge, Documents.parse("""{"version":1,"body":{"type":"text","text":"$big"}}"""))
        assertTrue(Documents.parse("not json") is Parsed.Invalid)
    }

    @Test fun pathsStayOnTheExtension() {
        assertTrue(Paths.valid("/api/ui/home?x=1"))
        assertFalse(Paths.valid("https://evil.example/api"))
        assertFalse(Paths.valid("//evil.example/api"))
        assertFalse(Paths.valid("api/ui"))
    }

    @Test fun aStatePathSetsAKeyOfAMapCreatingMapsOnTheWay() {
        val s = StateStore(mapOf("drag" to null))
        s.set("draft.start", "2026-03-09T10:00")
        s.set("draft.minutes", 60.0)
        assertEquals(linkedMapOf("start" to "2026-03-09T10:00", "minutes" to 60.0), s["draft"])
        s.set("undeclared", 1.0)
        assertTrue(s.containsKey("undeclared"))
    }

    @Test fun aScreenOpensWithItsStateAndDataAndIsKeptOffline() {
        val dir = File.createTempFile("cache", "").let { it.delete(); it.mkdirs(); it }
        val cache = FileScreenCache(dir)
        val t = FakeTransport(Fixtures.routes())
        val m = Fixtures.open("/api/ui/planner/week", t, cache)
        assertTrue(m.phase is Phase.Ready)
        // state "=" strings are evaluated once, with params and env
        assertEquals("2026-03-02", m.state["week"])
        assertEquals(0.8, m.state["scale"])
        Thread.sleep(900)
        assertTrue(cache.has("/api/ui/planner/week"))
        // the server goes away: the same screen comes back from the cache, marked offline
        t.down = true
        val off = Fixtures.open("/api/ui/planner/week", t, cache)
        assertTrue(off.phase is Phase.Ready)
        assertTrue(off.offline)
        assertTrue(off.env["offline"] == true)
        assertTrue(Fixtures.open("/api/ui/never-seen", t, cache).phase is Phase.Failed)
        dir.deleteRecursively()
    }

    @Test fun theCacheKeepsAtMostItsLimitAndForgetsOnSignOut() {
        val dir = File.createTempFile("cache2", "").let { it.delete(); it.mkdirs(); it }
        val cache = FileScreenCache(dir, limit = 3000)
        for (i in 1..5) { cache.save("/p$i", CachedScreen("x".repeat(1200), emptyMap(), "2026-03-07T15:30:00Z")); Thread.sleep(15) }
        assertTrue(dir.listFiles()!!.sumOf { it.length() } <= 3000 + 1500)
        assertFalse(cache.has("/p1"))
        assertTrue(cache.has("/p5"))
        cache.clear()
        assertFalse(dir.exists())
    }

    @Test fun queryParamsBecomeParams() {
        assertEquals(mapOf("id" to "7", "q" to "a b"), ScreenModel.queryParams("/api/ui/task?id=7&q=a%20b"))
    }
}
