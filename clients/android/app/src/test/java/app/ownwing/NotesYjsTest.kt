package app.ownwing

import app.ownwing.core.OwnWingJson
import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesEditing
import app.ownwing.notes.yjs.NotesDoc
import app.ownwing.notes.yjs.YDoc
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File
import java.util.Base64

/**
 * The phone's Yjs against `packages/contracts/notes/yjs-vectors.json`, which the Rust server (yrs) writes:
 * its documents read as the same blocks, and typing replayed here is the exact update yrs makes.
 */
class NotesYjsTest {
    private val vectors: JsonObject = OwnWingJson.parseToJsonElement(File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "notes/yjs-vectors.json").readText()).jsonObject
    private fun b64(s: String) = Base64.getDecoder().decode(s)
    private fun blocks(e: kotlinx.serialization.json.JsonElement): List<NotesBlock> = OwnWingJson.decodeFromJsonElement(ListSerializer(NotesBlock.serializer()), e)

    @Test fun every_document_the_server_writes_reads_as_its_blocks() {
        val docs = vectors["documents"]!!.jsonArray
        assert(docs.size >= 5)
        for (d in docs) {
            val o = d.jsonObject
            val nd = NotesDoc()
            nd.applyBase64(o["state"]!!.jsonPrimitive.content)
            assertEquals(o["name"]!!.jsonPrimitive.content, blocks(o["blocks"]!!), nd.blocks())
        }
    }

    @Test fun a_document_written_back_reads_the_same() {
        for (d in vectors["documents"]!!.jsonArray) {
            val a = NotesDoc()
            a.applyBase64(d.jsonObject["state"]!!.jsonPrimitive.content)
            val b = NotesDoc()
            b.apply(a.doc.encodeState())
            assertEquals(a.blocks(), b.blocks())
        }
    }

    /** The marks, replaying `op` on block `block` as the phone's editor would (the new runs by the editor's own rule). */
    private fun typedBlocks(before: List<NotesBlock>, block: Int, op: JsonObject): List<NotesBlock> {
        val old = before[block]
        val text = old.plainText
        val newText = op["insert"]?.jsonObject?.let { i -> val at = i["at"]!!.jsonPrimitive.int; text.substring(0, at) + i["text"]!!.jsonPrimitive.content + text.substring(at) }
            ?: op["delete"]!!.jsonObject.let { d -> val at = d["at"]!!.jsonPrimitive.int; text.substring(0, at) + text.substring(at + d["len"]!!.jsonPrimitive.int) }
        return before.toMutableList().also { it[block] = old.copy(runs = NotesEditing.replaceText(old.runs ?: emptyList(), newText)) }
    }

    @Test fun typing_makes_the_update_yrs_makes() {
        val cases = vectors["typing"]!!.jsonArray
        assert(cases.size >= 6)
        for (c in cases) {
            val o = c.jsonObject
            val name = o["name"]!!.jsonPrimitive.content
            val nd = NotesDoc(YDoc(o["client"]!!.jsonPrimitive.long))
            nd.applyBase64(o["state"]!!.jsonPrimitive.content)
            val before = nd.blocks()
            assertEquals(name, blocks(o["blocksBefore"]!!), before)
            val update = nd.typed(typedBlocks(before, o["block"]!!.jsonPrimitive.int, o["op"]!!.jsonObject))
            assertNotNull(name, update)
            assertArrayEquals("$name: want ${o["update"]!!.jsonPrimitive.content} got ${Base64.getEncoder().encodeToString(update)}", b64(o["update"]!!.jsonPrimitive.content), update)
            assertEquals(name, blocks(o["blocksAfter"]!!), nd.blocks())
        }
    }

    @Test fun an_update_from_the_server_applies_to_a_phone_with_the_old_state() {
        for (c in vectors["typing"]!!.jsonArray) {
            val o = c.jsonObject
            val nd = NotesDoc()
            nd.applyBase64(o["state"]!!.jsonPrimitive.content)
            nd.applyBase64(o["update"]!!.jsonPrimitive.content)
            assertEquals(o["name"]!!.jsonPrimitive.content, blocks(o["blocksAfter"]!!), nd.blocks())
            // applying it twice changes nothing
            nd.applyBase64(o["update"]!!.jsonPrimitive.content)
            assertEquals(blocks(o["blocksAfter"]!!), nd.blocks())
        }
    }

    @Test fun two_phones_typing_in_the_same_place_end_up_with_the_same_text() {
        val state = vectors["typing"]!!.jsonArray[0].jsonObject["state"]!!.jsonPrimitive.content
        val a = NotesDoc(YDoc(1)).also { it.applyBase64(state) }
        val b = NotesDoc(YDoc(2)).also { it.applyBase64(state) }
        fun type(d: NotesDoc, at: Int, s: String): ByteArray {
            val old = d.blocks()[0]
            val t = old.plainText
            return d.typed(listOf(old.copy(runs = NotesEditing.replaceText(old.runs!!, t.substring(0, at) + s + t.substring(at)))))!!
        }
        val ua = type(a, 5, "AAA")
        val ub = type(b, 5, "BBB")
        a.apply(ub)
        b.apply(ua)
        assertEquals(a.blocks(), b.blocks())
        assertEquals("Hello", a.blocks()[0].plainText.take(5))
        assertEquals(11 + 6, a.blocks()[0].plainText.length)
        // a deletion that crosses what the other typed
        val c = type(a, 0, "x")
        b.apply(c)
        assertEquals(a.blocks(), b.blocks())
    }

    @Test fun updates_that_arrive_out_of_order_wait_for_what_they_need() {
        val state = vectors["typing"]!!.jsonArray[0].jsonObject["state"]!!.jsonPrimitive.content
        val a = NotesDoc(YDoc(7)).also { it.applyBase64(state) }
        fun type(d: NotesDoc, at: Int, s: String): ByteArray { val old = d.blocks()[0]; val t = old.plainText; return d.typed(listOf(old.copy(runs = NotesEditing.replaceText(old.runs!!, t.substring(0, at) + s + t.substring(at)))))!! }
        val u1 = type(a, 0, "1")
        val u2 = type(a, 1, "2")
        val late = NotesDoc(YDoc(8)).also { it.applyBase64(state) }
        late.apply(u2)
        assertEquals("Hello world", late.blocks()[0].plainText)
        late.apply(u1)
        assertEquals("12Hello world", late.blocks()[0].plainText)
    }

    @Test fun anything_but_typing_in_one_paragraph_is_left_to_the_servers_merge() {
        val nd = NotesDoc(YDoc(9))
        nd.applyBase64(vectors["documents"]!!.jsonArray[1].jsonObject["state"]!!.jsonPrimitive.content)
        val now = nd.blocks()
        assertNull(nd.typed(now))
        assertNull(nd.typed(now + NotesBlock.paragraph("more")))
        assertNull(nd.typed(now.toMutableList().also { it[0] = it[0].copy(level = 2) }))
        assertNull(nd.typed(now.toMutableList().also { it[0] = it[0].copy(runs = NotesEditing.toggle(NotesEditing.Mark.BOLD, it[0].runs!!)) }))
        assertNull(nd.typed(now.toMutableList().also { it[0] = it[0].copy(runs = emptyList()); it[1] = it[1].copy(runs = emptyList()) }))
        assertEquals(now, nd.blocks())
    }
}
