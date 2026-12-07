package app.ownwing.adaptive

import app.ownwing.adaptive.net.HttpTransport
import app.ownwing.adaptive.ui.LazyScroll
import app.ownwing.adaptive.ui.LeavingMath
import app.ownwing.adaptive.ui.TransitionMath
import okhttp3.HttpUrl.Companion.toHttpUrl
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FrameBudgetTest {
    private var clock = 0L
    private val logs = ArrayList<String>()
    private val frames = ArrayList<Runnable>()
    private fun budget() = FrameBudget(100_000_000L, { clock }, { frames += it }, { logs += it })

    @Test fun evaluatesWithinTheBudget() {
        val b = budget()
        assertEquals(1, b.run("a") { clock += 10_000_000; 1 })
        assertFalse(b.exhausted)
    }

    @Test fun keepsTheLastValueAfterTheBudgetAndLogsOnce() {
        val b = budget()
        assertEquals("one", b.run("a") { "one" })
        b.run("slow") { clock += 150_000_000; "x" }
        assertTrue(b.exhausted)
        assertEquals("one", b.run("a") { "two" })
        assertNull(b.run("never-seen") { "y" })
        assertEquals(1, logs.size)
    }

    @Test fun aRepeatsItemsKeepTheirOwnLastValues() {
        val b = budget()
        assertEquals("a", b.run("day", 1) { "a" })
        assertEquals("b", b.run("day", 2) { "b" })
        b.run("slow") { clock += 150_000_000; "x" }
        assertEquals("a", b.run("day", 1) { "z" })
        assertEquals("b", b.run("day", 2) { "z" })
        assertNull(b.run("day", 3) { "z" })
    }

    @Test fun aNewFrameStartsAFreshBudget() {
        val b = budget()
        b.run("slow") { clock += 150_000_000; 1 }
        assertEquals(1, frames.size)
        frames.single().run()
        assertFalse(b.exhausted)
        assertEquals("fresh", b.run("a") { "fresh" })
    }
}

class MapMathTest {
    @Test fun aSinglePinSitsInTheMiddle() {
        val box = MapMath.box(listOf(45.5 to -73.5), 45.5, -73.5)
        val (x, y) = MapMath.plate(45.5, -73.5, box)
        assertEquals(0.5, x, 1e-9); assertEquals(0.5, y, 1e-9)
    }

    @Test fun northIsUpAndEastIsRight() {
        val box = MapMath.box(listOf(45.0 to -74.0, 46.0 to -73.0), 45.5, -73.5)
        val (wx, wy) = MapMath.plate(45.0, -74.0, box)
        val (ex, ey) = MapMath.plate(46.0, -73.0, box)
        assertTrue(ex > wx); assertTrue(ey < wy)
        assertTrue(wx > 0 && ex < 1 && wy < 1 && ey > 0)
    }

    @Test fun hexIgnoresAlpha() = assertEquals("#1068F0", MapMath.hex(0xFF1068F0.toInt()))
    @Test fun boundsNeedMoreThanOnePin() { assertFalse(MapMath.usesBounds(1)); assertTrue(MapMath.usesBounds(2)) }
}

class TransitionMathTest {
    @Test fun noneAndUnknownAreNotAnimated() { assertFalse(TransitionMath.active("none")); assertFalse(TransitionMath.active(null)); assertTrue(TransitionMath.active("slide")) }
    @Test fun opacityFades() { assertEquals(0f, TransitionMath.alpha("opacity", 0f)); assertEquals(1f, TransitionMath.alpha("opacity", 1f)); assertEquals(1f, TransitionMath.scale("opacity", 0f)) }
    @Test fun scaleGrowsWithoutFading() { assertEquals(0.5f, TransitionMath.scale("scale", 0.5f)); assertEquals(1f, TransitionMath.alpha("scale", 0f)) }
    @Test fun slideComesFromTheBottomEdge() { assertEquals(1f, TransitionMath.slide("slide", 0f)); assertEquals(0f, TransitionMath.slide("slide", 1f)); assertEquals(0f, TransitionMath.slide("scale", 0f)) }
}

class LeavingMathTest {
    private fun m(order: List<String>, now: List<String>, leaving: Set<String>) = LeavingMath.merge(order, now, leaving).map { if (it.second) "~${it.first}" else it.first }
    @Test fun aDroppedItemStaysWhereItWas() {
        assertEquals(listOf("a", "~b", "c"), m(listOf("a", "b", "c"), listOf("a", "c"), setOf("b")))
        assertEquals(listOf("~a", "b"), m(listOf("a", "b"), listOf("b"), setOf("a")))
        assertEquals(listOf("a", "~b"), m(listOf("a", "b"), listOf("a"), setOf("b")))
    }
    @Test fun severalLeaveTogetherInOrder() {
        assertEquals(listOf("~a", "~b"), m(listOf("a", "b"), emptyList(), setOf("a", "b")))
        assertEquals(listOf("a", "~b", "~c", "d"), m(listOf("a", "b", "c", "d"), listOf("a", "d"), setOf("b", "c")))
    }
    @Test fun aKeyThatCameBackIsNotShownTwice() {
        assertEquals(listOf("a", "b"), m(listOf("a", "b"), listOf("a", "b"), setOf("b")))
        assertEquals(listOf("a", "b"), m(listOf("a", "b"), listOf("a", "b"), emptySet()))
    }
}

class LazyScrollTest {
    @Test fun anchors() {
        assertEquals(0, LazyScroll.offset("start", 1000, 100))
        assertEquals(-450, LazyScroll.offset("center", 1000, 100))
        assertEquals(-900, LazyScroll.offset("end", 1000, 100))
    }
}

class MediaSourceTest {
    private val t = HttpTransport("https://notes.example.com".toHttpUrl(), { "s3" }, { "s4" }, { "en" }, { "UTC" })

    @Test fun anExtensionPathCarriesTheSession() {
        val m = t.media("/api/files/9/clip.mp4")
        assertNotNull(m)
        assertEquals("https://notes.example.com/api/files/9/clip.mp4", m!!.url)
        assertEquals("Bearer s3", m.headers["Authorization"])
    }

    @Test fun anHttpsAddressCarriesNothing() {
        val m = t.media("https://cdn.example.org/a.mp3")!!
        assertEquals("https://cdn.example.org/a.mp3", m.url)
        assertTrue(m.headers.isEmpty())
    }

    @Test fun otherAddressesAreRefused() {
        assertNull(t.media("http://example.com/a.mp4"))
        assertNull(t.media("//evil.example.com/a.mp4"))
        assertNull(t.media("file:///etc/passwd"))
    }
}
