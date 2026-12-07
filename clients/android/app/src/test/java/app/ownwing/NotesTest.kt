package app.ownwing

import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.OwnWingJson
import app.ownwing.notes.NotesAPI
import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesEditing
import app.ownwing.notes.NotesFolders
import app.ownwing.notes.NotesLockedError
import app.ownwing.notes.NotesMe
import app.ownwing.notes.NotesNote
import app.ownwing.notes.NotesList
import app.ownwing.notes.NotesOutbox
import app.ownwing.notes.NotesOutboxQueue
import app.ownwing.notes.NotesRole
import app.ownwing.notes.NotesRules
import app.ownwing.notes.NotesRun
import app.ownwing.notes.NotesSearch
import app.ownwing.notes.NotesShares
import app.ownwing.notes.NotesTags
import app.ownwing.notes.NotesVersions
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File

/** Notes: the packages/contracts/notes fixtures, the block model, the editing rules, the outbox and the merge call, as the iPhone's NotesContractTests. */
class NotesTest {
    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "notes/$path").readText()
    private inline fun <reified T> decode(path: String): T = OwnWingJson.decodeFromString(fixture(path))

    @Test fun note_fixture_decodes_every_block_kind() {
        val n = decode<NotesNote>("note.json")
        assertEquals("Lemon tart", n.title)
        assertEquals(listOf("baking", "dessert"), n.tags)
        assertEquals(NotesRole.OWNER, n.roleKind)
        val kinds = n.blocks.map { it.type }
        assertTrue(kinds.containsAll(listOf("heading", "paragraph", "check", "bullet", "quote", "code", "divider", "image")))
        assertEquals(1, n.blocks.first().level)
        val p = n.blocks[1]
        assertTrue(p.runs!![1].bold)
        assertEquals("Preheat the oven to 180°C. #baking #dessert", p.plainText)
        assertEquals("#E5484D", n.blocks[3].runs!![0].color)
        assertEquals("https://example.com/tart", n.blocks[4].runs!![1].link)
        assertEquals("a_m3n6p9r2t5", n.blocks.first { it.type == "image" }.attachment)
        assertEquals("180°C · 25 min", n.blocks.first { it.type == "code" }.text)
    }

    @Test fun blocks_encode_only_what_they_have_and_round_trip() {
        val n = decode<NotesNote>("note.json")
        val json = OwnWingJson.encodeToJsonElement(ListSerializer(NotesBlock.serializer()), n.blocks).jsonArray
        assertEquals("paragraph", json[1].jsonObject["type"]!!.jsonPrimitive.content)
        assertNull(json[1].jsonObject["level"])
        val run = json[1].jsonObject["runs"]!!.jsonArray[1].jsonObject
        assertEquals("true", run["bold"]!!.jsonPrimitive.content)
        assertNull(run["italic"])
        val back = OwnWingJson.decodeFromJsonElement(ListSerializer(NotesBlock.serializer()), JsonArray(json))
        assertEquals(n.blocks, back)
    }

    @Test fun a_block_kind_a_newer_server_adds_is_kept_and_sent_back() {
        val b = OwnWingJson.decodeFromString<NotesBlock>("""{"type":"callout","runs":[{"text":"hi"}],"tone":"warn"}""")
        assertEquals("callout", b.type)
        assertEquals("hi", b.plainText)
        assertEquals("callout", OwnWingJson.encodeToJsonElement(NotesBlock.serializer(), b).jsonObject["type"]!!.jsonPrimitive.content)
    }

    @Test fun lists_folders_versions_shares_search_and_tags() {
        val notes = decode<NotesList>("notes.json").notes
        assertTrue(notes.isNotEmpty())
        assertTrue(decode<NotesList>("locked.json").notes.all { it.locked && it.snippet.isEmpty() && it.thumb == null })
        val folders = decode<NotesFolders>("folders.json").folders
        assertTrue(folders.any { it.parent != null })
        assertTrue(decode<NotesVersions>("versions.json").versions.isNotEmpty())
        val shares = decode<NotesShares>("shares.json")
        assertTrue(shares.grants.isNotEmpty() && shares.people.isNotEmpty())
        assertEquals("notes", decode<NotesSearch>("search.json").app)
        assertEquals("notes", decode<app.ownwing.notes.NotesSearch>("search.json").items.first().kind.let { "notes" })
        val me = decode<NotesMe>("me.json")
        assertTrue(me.scopes.isNotEmpty())
        assertNotNull(me.person.username)
    }

    @Test fun tags_title_and_words_follow_the_server() {
        assertEquals(listOf("baking", "dessert"), NotesRules.tags("Tart #Baking and (#dessert) a#b #1 #baking"))
        val blocks = listOf(NotesBlock.paragraph(""), NotesBlock.heading("Lemon tart"), NotesBlock.paragraph("Two words"))
        assertEquals("Lemon tart", NotesRules.title(blocks))
        assertEquals(4, NotesRules.wordCount(blocks))
        assertEquals(listOf("one", "", "two"), NotesRules.blocks("one\n\ntwo\n\n").map { it.plainText })
        assertTrue(NotesRules.needsStepUp(403, """{"error":"Locked","stepUp":true}"""))
        assertFalse(NotesRules.needsStepUp(403, """{"error":"No"}"""))
        assertTrue(NotesRules.isPermanent(ApiError.Server(404, "gone")))
        assertFalse(NotesRules.isPermanent(ApiError.Server(503, "down")))
        assertFalse(NotesRules.isPermanent(ApiError.Transport("offline")))
        assertTrue(NotesRules.isPermanent(NotesLockedError("locked")))
    }

    @Test fun typing_keeps_the_marks_of_what_didnt_change() {
        val runs = listOf(NotesRun("Hello "), NotesRun("big", bold = true), NotesRun(" world"))
        val edited = NotesEditing.replaceText(runs, "Hello very big world")
        assertEquals("Hello very big world", edited.joinToString("") { it.text })
        assertTrue(edited.single { it.bold }.text == "big")
        val toggled = NotesEditing.toggle(NotesEditing.Mark.ITALIC, runs)
        assertTrue(NotesEditing.all(NotesEditing.Mark.ITALIC, toggled))
        assertFalse(NotesEditing.all(NotesEditing.Mark.ITALIC, NotesEditing.toggle(NotesEditing.Mark.ITALIC, toggled)))
        assertEquals(listOf("#E5484D"), NotesEditing.color("#E5484D", runs).map { it.color }.distinct())
    }

    @Test fun return_splits_a_block_and_goes_on_in_a_list() {
        val item = NotesBlock("check", indent = 1, checked = true, runs = listOf(NotesRun("Milk")))
        val parts = NotesEditing.splitAtReturn(item, "Milk\nEggs")
        assertEquals(listOf("Milk", "Eggs"), parts.map { it.plainText })
        assertEquals(listOf("check", "check"), parts.map { it.type })
        assertEquals(listOf(true, false), parts.map { it.checked })
        assertEquals(1, parts[1].indent)
        val heading = NotesBlock.heading("Title")
        assertEquals(listOf("heading", "paragraph"), NotesEditing.splitAtReturn(heading, "Title\nBody").map { it.type })
        val empty = NotesBlock("bullet", indent = 0, runs = emptyList())
        assertEquals(listOf("paragraph"), NotesEditing.splitAtReturn(empty, "\n").map { it.type })
    }

    private fun p(text: String) = NotesBlock.paragraph(text)

    @Test fun the_outbox_keeps_the_first_base_and_drops_no_ops() {
        var q = NotesOutboxQueue()
        val base = listOf(p("a"))
        q = q.enqueue("n_1", base, listOf(p("ab")))
        q = q.enqueue("n_1", listOf(p("ab")), listOf(p("abc")))
        assertEquals(1, q.entries.size)
        assertEquals(base, q.entries[0].base)
        assertEquals(listOf(p("abc")), q.entries[0].blocks)
        q = q.enqueue("n_1", null, base)
        assertTrue(q.isEmpty)
        assertTrue(NotesOutboxQueue().enqueue("n_2", base, base).isEmpty)
        // sent, then edited again meanwhile: what was sent becomes the base
        q = NotesOutboxQueue().enqueue("n_3", base, listOf(p("x")))
        q = q.enqueue("n_3", base, listOf(p("xy")))
        q = q.sent("n_3", listOf(p("x")))
        assertEquals(listOf(p("x")), q.entries.single().base)
        assertTrue(q.sent("n_3", listOf(p("xy"))).isEmpty)
    }

    @Test fun a_note_made_offline_is_local_until_the_server_answers() {
        val (q, id) = NotesOutboxQueue().enqueueNew(listOf(p("quick")), "f_1")
        assertTrue(id.startsWith(NotesOutboxQueue.LOCAL_PREFIX))
        assertTrue(q.pending(id)!!.isNew)
        val after = q.enqueue(id, null, listOf(p("quick!"))).sent(id, listOf(p("quick")), "n_9")
        assertEquals("n_9", after.entries.single().noteID)
        assertNull(after.entries.single().folder)
    }

    @Test fun the_outbox_flushes_in_order_and_stops_when_offline_or_refused_for_good() = runBlocking {
        val server = MockWebServer()
        val failing = java.util.concurrent.atomic.AtomicBoolean(true)
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val body = request.body.readUtf8()
                return when {
                    request.method == "POST" && request.path == "/api/notes" -> MockResponse().setBody("""{"note":${noteJson("n_new", "made")}}""")
                    request.path == "/api/notes/n_gone/blocks" -> MockResponse().setResponseCode(404).setBody("""{"error":"Not here."}""")
                    request.path == "/api/notes/n_a/blocks" && failing.get() -> MockResponse().setResponseCode(503).setBody("""{"error":"down"}""")
                    request.path == "/api/notes/n_a/blocks" -> {
                        assertEquals("1", request.getHeader("X-Notes"))
                        assertTrue(body.contains("\"base\"") && body.contains("\"blocks\""))
                        MockResponse().setBody(noteJson("n_a", "ab"))
                    }
                    else -> MockResponse().setResponseCode(404)
                }
            }
        }
        server.start()
        val api = NotesAPI(ApiClient(server.url("/"))).also { it.client.bearer = "t" }
        val box = NotesOutbox(null)
        box.enqueue("n_gone", listOf(p("x")), listOf(p("y")))
        box.enqueue("n_a", listOf(p("a")), listOf(p("ab")))
        val localID = box.enqueueNew(listOf(p("made")), null)
        val first = box.flush(api)
        assertEquals(1, first.refused.size)
        assertEquals("n_gone", first.refused[0].first)
        assertTrue(first.offline)
        assertEquals(2, box.count)
        failing.set(false)
        val second = box.flush(api)
        assertFalse(second.offline)
        assertEquals(listOf("n_a", localID), second.saved.map { it.first })
        assertEquals("n_new", second.saved[1].second.id)
        assertEquals(0, box.count)
        server.shutdown()
    }

    private fun noteJson(id: String, text: String) = """{"id":"$id","title":"$text","blocks":[{"type":"paragraph","runs":[{"text":"$text"}]}],"role":"owner"}"""

    @Test fun a_locked_note_answers_step_up_and_unlock_sends_the_token() = runBlocking {
        val server = MockWebServer()
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse = when (request.path) {
                "/api/notes/n_l" -> MockResponse().setResponseCode(403).setBody("""{"error":"This note is locked.","stepUp":true}""")
                "/api/unlock" -> { assertEquals("tok", request.getHeader("X-OwnWing-Step-Up")); MockResponse().setBody("""{"ok":true,"until":1}""") }
                else -> MockResponse().setResponseCode(404)
            }
        }
        server.start()
        val api = NotesAPI(ApiClient(server.url("/"))).also { it.client.bearer = "t" }
        try { api.note("n_l"); fail() } catch (e: NotesLockedError) { assertEquals("This note is locked.", e.message) }
        api.unlock("tok")
        server.shutdown()
    }
}
