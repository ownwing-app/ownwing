package app.ownwing

import app.ownwing.core.OwnWingJson
import app.ownwing.notes.NotesLive
import app.ownwing.notes.yjs.Awareness
import app.ownwing.notes.yjs.AwarenessEntry
import app.ownwing.notes.yjs.AwarenessStates
import app.ownwing.notes.yjs.ID
import app.ownwing.notes.yjs.NotesDoc
import app.ownwing.notes.yjs.RelPos
import app.ownwing.notes.yjs.YDoc
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Live cursors: y-protocols awareness, relative positions that follow the text, who is here. */
class NotesAwarenessTest {
    private val vectors = OwnWingJson.parseToJsonElement(File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "notes/yjs-vectors.json").readText()).jsonObject
    private fun doc(): NotesDoc = NotesDoc(YDoc(77)).also { it.applyBase64(vectors["documents"]!!.jsonArray[1].jsonObject["state"]!!.jsonPrimitive.content) }

    @Test fun an_awareness_update_is_y_protocols_bytes() {
        // one client (1), clock 0, the state {"a":1}: count, id, clock, then the JSON as a string
        val bytes = byteArrayOf(1, 1, 0, 7) + "{\"a\":1}".toByteArray()
        val got = Awareness.decode(bytes).single()
        assertEquals(1L, got.client)
        assertEquals(0L, got.clock)
        assertEquals("1", got.state!!["a"]!!.toString())
        assertArrayEquals(bytes, Awareness.encode(listOf(got)))
        // a client that left says null
        val gone = Awareness.decode(byteArrayOf(1, 5, 3, 4) + "null".toByteArray()).single()
        assertNull(gone.state)
        assertArrayEquals(byteArrayOf(1, 5, 3, 4) + "null".toByteArray(), Awareness.encode(listOf(gone)))
    }

    @Test fun a_state_carries_a_name_and_a_cursor() {
        val r = RelPos(ID(4, 2), null, ID(4, 9))
        val state = Awareness.state("Sam", "#FF9500", r, r)
        val c = Awareness.cursor(12, Awareness.decode(Awareness.encode(listOf(AwarenessEntry(12, 1, state)))).single().state!!)!!
        assertEquals("Sam", c.name)
        assertEquals("#FF9500", c.color)
        assertEquals(r, c.head)
        // no selection: a name and no cursor
        val none = Awareness.cursor(12, Awareness.state("Sam", null, null, null))!!
        assertNull(none.head)
        // a browser's state, with its own fields
        val web = OwnWingJson.parseToJsonElement("""{"user":{"name":"Alex","color":"#0A84FF"},"cursor":{"anchor":{"type":{"client":3,"clock":1},"tname":null,"item":{"client":3,"clock":8},"assoc":0},"head":{"type":{"client":3,"clock":1},"item":{"client":3,"clock":8},"assoc":0}}}""").jsonObject
        assertEquals(RelPos(ID(3, 1), null, ID(3, 8)), Awareness.cursor(3, web)!!.head)
    }

    @Test fun a_newer_clock_wins_and_a_client_that_left_is_dropped() {
        val s = AwarenessStates()
        val a = Awareness.state("A", null, null, null)
        s.apply(listOf(AwarenessEntry(1, 1, a), AwarenessEntry(2, 1, Awareness.state("B", null, null, null))))
        assertEquals(listOf("A", "B"), s.cursors(0).map { it.name })
        s.apply(listOf(AwarenessEntry(1, 1, Awareness.state("old", null, null, null)))) // same clock: ignored
        s.apply(listOf(AwarenessEntry(1, 2, Awareness.state("A2", null, null, null))))
        assertEquals(listOf("A2", "B"), s.cursors(0).map { it.name })
        assertEquals(listOf("B"), s.cursors(1).map { it.name }) // my own is not shown
        s.keepOnly(setOf(2L), 99)
        assertEquals(listOf("B"), s.cursors(0).map { it.name })
        s.apply(listOf(AwarenessEntry(2, 2, null)))
        assertTrue(s.cursors(0).isEmpty())
    }

    @Test fun a_place_follows_the_text_around_it() {
        val nd = doc()
        val text = nd.read()[0].text!!
        val len = nd.doc.text(text).length
        assertTrue(len > 4)
        val r = nd.relPos(0, 3)!!
        assertEquals(0 to 3, nd.place(r))
        // the end of the text has no character after it
        val end = nd.relPos(0, len)!!
        assertNull(end.item)
        assertEquals(0 to len, nd.place(end))
        // others type before it: it moves along
        nd.doc.insertText(text, 0, "xx")
        assertEquals(0 to 5, nd.place(r))
        assertEquals(0 to len + 2, nd.place(end))
        // the character it stood before is deleted: it stays where it was
        nd.doc.deleteText(text, 5, 1)
        assertEquals(0 to 5, nd.place(r))
        // a place that isn't in this document is nowhere
        assertNull(nd.place(RelPos(null, null, ID(999, 5))))
        // a cursor of someone else, resolved
        val c = Awareness.cursor(5, Awareness.state("Sam", "#FF9500", nd.relPos(0, 1), nd.relPos(0, 4)))!!
        val at = nd.place(c)!!
        assertEquals(0, at.block)
        assertEquals(1, at.anchor)
        assertEquals(4, at.head)
    }

    @Test fun the_peers_say_which_yjs_client_each_is() {
        val peers = OwnWingJson.parseToJsonElement("""[{"id":"c1","sub":"u1","name":"Alex","color":"#0A84FF","client":123},{"id":"c2","sub":"u2","name":"Sam","color":"#FF9500"}]""")
        val others = NotesLive.peers(peers, "c2")
        assertEquals(listOf(123L), others.mapNotNull { it.client })
        assertEquals("Sam", NotesLive.self(peers, "c2")!!.name)
        assertNotNull(NotesLive.self(peers, "c2")!!.color)
        assertNull(NotesLive.self(peers, "zzz"))
    }
}
