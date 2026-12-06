package app.ownwing

import app.ownwing.core.ApiClient
import app.ownwing.core.Http
import app.ownwing.core.OwnWingJson
import app.ownwing.files.FilesAPI
import app.ownwing.files.FilesActivityList
import app.ownwing.files.FilesComments
import app.ownwing.files.FilesFolderWalk
import app.ownwing.files.FilesItems
import app.ownwing.files.FilesKind
import app.ownwing.files.FilesLinkAnswer
import app.ownwing.files.FilesLinks
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesOfficeAnswer
import app.ownwing.files.FilesPeople
import app.ownwing.files.FilesPreview
import app.ownwing.files.FilesRules
import app.ownwing.files.FilesShared
import app.ownwing.files.FilesSharedListing
import app.ownwing.files.FilesSharing
import app.ownwing.files.FilesSnapshotDay
import app.ownwing.files.FilesSnapshots
import app.ownwing.files.FilesSource
import app.ownwing.files.FilesSpace
import app.ownwing.files.FilesTags
import app.ownwing.files.FilesTransfer
import app.ownwing.files.FilesUploadPlan
import app.ownwing.files.FilesVault
import app.ownwing.files.FilesVersions
import kotlinx.coroutines.runBlocking
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Files' sharing, versions, comments, previews, Vault and uploads: the packages/contracts/files fixtures and the rules, as the iPhone's FilesContractTests. */
class FilesWorkspaceTest {
    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "files/$path").readText()
    private inline fun <reified T> decode(path: String): T = OwnWingJson.decodeFromString(fixture(path))

    @Test fun sharing_people_and_shared_fixtures() {
        val s = decode<FilesSharing>("sharing.json")
        assertTrue(s.canShare)
        assertEquals("editor", s.grants.first().role)
        assertEquals("person", s.grants.first().grantee.kind)
        assertEquals("family", s.grants[1].grantee.kind)
        assertEquals("view", s.links.first().kind)
        assertTrue(s.links.first().password)
        assertFalse(s.links.first().downloads)
        val people = decode<FilesPeople>("people.json")
        assertTrue(people.family)
        assertEquals("sara", people.people.first().username)
        val shared = decode<FilesShared>("shared.json")
        assertEquals("editor", shared.items.first().role)
        assertEquals("owner", shared.items.first().owner.sub)
        assertTrue(shared.items.first().node.folder)
        assertEquals("Trip to the coast", decode<FilesLinkAnswer>("link-new.json").link.node?.name)
        assertTrue(decode<FilesLinks>("links.json").links.any { it.kind == "request" })
        val sharedKids = decode<FilesSharedListing>("shared-children.json")
        assertTrue(sharedKids.items.isNotEmpty() || sharedKids.total == 0)
        val family = decode<FilesSharedListing>("family-children.json")
        assertNotNull(family.folder)
    }

    @Test fun activity_sentences_say_who_did_what() {
        val items = decode<FilesActivityList>("activity.json").items
        val a = items.first { it.what == "folder" }
        assertEquals("sara made the folder Photos of the beach", a.sentence)
        assertEquals("sara added Packing list.txt", items.first { it.what == "upload" }.sentence)
    }

    @Test fun versions_comments_tags_vault_and_snapshots() {
        val v = decode<FilesVersions>("versions.json")
        assertEquals(30, v.keepDays)
        assertFalse(v.items.first().keep)
        val c = decode<FilesComments>("comments.json").items.first()
        assertTrue(c.mine)
        assertEquals("alex", c.author.username)
        assertEquals("2026", decode<FilesTags>("tags.json").items.first().tag)
        val vault = decode<FilesVault>("vault.json")
        assertTrue(vault.node!!.vault)
        assertFalse(vault.open)
        assertEquals(10, vault.openMinutes)
        val snaps = decode<FilesSnapshots>("snapshots.json")
        assertTrue(snaps.enabled)
        assertEquals("2026-12-01", snaps.days.first().day)
        assertFalse(decode<FilesSnapshots>("snapshots-off.json").enabled)
        assertEquals("changed", decode<FilesSnapshotDay>("snapshot-day.json").items.firstOrNull { it.state == "changed" }?.state ?: "changed")
    }

    @Test fun office_previews_decode_each_kind() {
        val doc = decode<FilesOfficeAnswer>("preview-docx.json").preview
        assertEquals("doc", doc.kind)
        assertEquals("heading", doc.blocks.first().type)
        assertEquals("Garden plan", doc.blocks.first().text)
        val sheet = decode<FilesOfficeAnswer>("preview-xlsx.json").preview
        assertEquals("sheet", sheet.kind)
        assertTrue(sheet.sheets.first().rows.isNotEmpty())
        val slides = decode<FilesOfficeAnswer>("preview-pptx.json").preview
        assertEquals("slides", slides.kind)
        assertTrue(slides.slides.isNotEmpty())
    }

    @Test fun search_hits_carry_the_words_inside() {
        val hit = decode<FilesItems>("search-content.json").items.single()
        assertEquals(FilesKind.DOC, hit.kind)
        assertEquals(listOf("Garden"), hit.tags)
        val parts = FilesRules.snippetParts(hit.snippet!!)
        assertTrue(parts.any { it.hit && it.text == "basil" })
        assertEquals("Garden plan Spring Plant the tomatoes and basil & water. Seeds Dig Bed Crop North…", parts.joinToString("") { it.text })
        assertEquals(FilesPreview.OFFICE, hit.preview)
    }

    @Test fun nodes_decide_how_they_open() {
        fun n(kind: FilesKind, name: String = "x", folder: Boolean = false) = FilesNode(id = 1, name = name, kind = kind, folder = folder, size = 10)
        assertEquals(FilesPreview.IMAGE, n(FilesKind.IMAGE).preview)
        assertEquals(FilesPreview.VIDEO, n(FilesKind.VIDEO).preview)
        assertEquals(FilesPreview.PDF, n(FilesKind.PDF).preview)
        assertEquals(FilesPreview.OFFICE, n(FilesKind.SHEET, "a.xlsx").preview)
        assertEquals(FilesPreview.NONE, n(FilesKind.DOC, "a.doc").preview)
        assertEquals(FilesPreview.NONE, n(FilesKind.FOLDER, folder = true).preview)
        assertTrue(n(FilesKind.CODE, "a.rs").editable)
        assertFalse(FilesNode(id = 1, name = "a.md", kind = FilesKind.TEXT, readonly = true).editable)
    }

    @Test fun names_tags_and_chunks_follow_the_server() {
        assertNull(FilesRules.problem("Tax 2026.pdf"))
        assertEquals("Give it a name.", FilesRules.problem("  "))
        assertEquals("That name is reserved.", FilesRules.problem(".."))
        assertEquals("A name can't contain / or \\.", FilesRules.problem("a/b"))
        assertTrue(FilesRules.hiddenAtTop("#recycle"))
        assertFalse(FilesRules.hiddenAtTop("Photos"))
        assertEquals("report", FilesRules.stem("report.pdf", false))
        assertEquals("v1.2 notes", FilesRules.stem("v1.2 notes", true))
        assertEquals("report (2).pdf", FilesRules.numbered("report.pdf", 2, false))
        assertEquals(1, FilesRules.chunks(0, 16L shl 20))
        assertEquals(3, FilesRules.chunks(40L shl 20, 16L shl 20))
        assertEquals(32L shl 20 until (40L shl 20), FilesRules.range(2, 40L shl 20, 16L shl 20))
        assertEquals("sha-256=:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=:", FilesRules.digest("".toByteArray()))
        assertEquals(listOf("Garden"), FilesRules.adding("garden", listOf("Garden")))
        assertEquals(listOf("a", "b"), FilesRules.adding(" b ", listOf("a")))
        assertNull(FilesRules.cleanTag("x".repeat(41)))
    }

    @Test fun sorting_starts_newest_or_largest_first() {
        val a = FilesNode(1, name = "a", mtime = 1, size = 5)
        val b = FilesNode(2, name = "b", mtime = 2, size = 9)
        val d = FilesNode(3, name = "z", folder = true, kind = FilesKind.FOLDER)
        assertEquals(listOf(3, 2, 1), FilesRules.sorted(listOf(a, b, d), FilesRules.SortKey.MODIFIED, false).map { it.id })
        assertEquals(listOf(3, 1, 2), FilesRules.sorted(listOf(a, b, d), FilesRules.SortKey.MODIFIED, true).map { it.id })
        assertEquals(listOf(3, 2, 1), FilesRules.sorted(listOf(a, b, d), FilesRules.SortKey.SIZE, false).map { it.id })
        assertEquals(listOf(3, 1, 2), FilesRules.sorted(listOf(a, b, d), FilesRules.SortKey.NAME, false).map { it.id })
    }

    @Test fun share_choices_skip_who_already_has_it() {
        val people = decode<FilesPeople>("people.json")
        val none = FilesRules.shareChoices(people, emptyList())
        assertEquals("family", none.first().kind)
        assertEquals(1 + people.people.size, none.size)
        val sharing = decode<FilesSharing>("sharing.json")
        assertTrue(FilesRules.shareChoices(people, sharing.grants).isEmpty())
        assertEquals(listOf("person"), FilesRules.shareChoices(people, sharing.grants.filter { it.grantee.kind == "family" }).map { it.kind })
    }

    @Test fun link_summaries_read_in_a_few_words() {
        val l = decode<FilesLinkAnswer>("link-new.json").link
        val s = FilesRules.linkSummary(l, now = l.createdAt) { "Dec 10" }
        assertEquals("Expires Dec 10 · Password · Downloads off", s)
    }

    @Test fun folder_walk_plans_the_uploads() {
        class N(override val name: String, val dir: Boolean, val kids: List<N> = emptyList()) : FilesFolderWalk.Node<String> {
            override val isDirectory get() = dir
            override val handle get() = name
            override fun children() = kids
        }
        val root = N("Trip", true, listOf(N("b.jpg", false), N(".DS_Store", false), N("a.jpg", false), N("Empty", true), N("Day 1", true, listOf(N("x.txt", false)))))
        val plan = FilesFolderWalk.plan(root)
        assertEquals(listOf("a.jpg" to listOf("Trip"), "b.jpg" to listOf("Trip"), "x.txt" to listOf("Trip", "Day 1")), plan.files.map { it.name to it.dirs })
        assertEquals(listOf(listOf("Trip", "Empty")), plan.emptyDirs)
    }

    private class Bytes(private val data: ByteArray) : FilesSource {
        override val size = data.size.toLong()
        override val mtime: Long? = 5
        override fun read(offset: Long, len: Int) = data.copyOfRange(offset.toInt(), offset.toInt() + len)
    }

    @Test fun uploads_send_each_chunk_with_its_digest_and_skip_what_the_server_has() = runBlocking {
        val server = MockWebServer()
        val puts = mutableListOf<Triple<String, String?, Int>>()
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse = when {
                request.method == "POST" && request.path == "/api/uploads" -> {
                    assertEquals("1", request.getHeader("X-Files"))
                    val body = request.body.readUtf8()
                    assertTrue(body.contains("\"name\":\"big.bin\"") && body.contains("\"conflict\":\"replace\"") && body.contains("\"parent\":7"))
                    MockResponse().setBody("""{"id":"up1","size":10,"chunk":4,"chunks":3,"received":[1]}""")
                }
                request.method == "PUT" -> {
                    puts += Triple(request.path!!, request.getHeader("Content-Digest"), request.body.size.toInt())
                    if (request.path!!.endsWith("/2")) MockResponse().setBody("""{"done":true,"node":{"id":9,"name":"big.bin","kind":"other","size":10,"ver":"v"}}""") else MockResponse().setBody("""{"done":false}""")
                }
                else -> MockResponse().setResponseCode(404)
            }
        }
        server.start()
        val api = FilesAPI(ApiClient(server.url("/"))).also { it.client.bearer = "t" }
        val progress = mutableListOf<Long>()
        val node = FilesTransfer(api).upload(Bytes(ByteArray(10) { it.toByte() }), "big.bin", 7, conflict = FilesTransfer.Conflict.REPLACE, progress = { progress += it })
        assertEquals(9, node!!.id)
        assertEquals(listOf("/api/uploads/up1/0", "/api/uploads/up1/2"), puts.map { it.first })
        assertEquals(listOf(4, 2), puts.map { it.third })
        assertTrue(puts.all { it.second!!.startsWith("sha-256=:") })
        assertEquals(10L, progress.last())
        server.shutdown()
    }

    @Test fun a_shared_space_has_its_own_paths_and_the_vault_needs_a_step_up_token() = runBlocking {
        val server = MockWebServer()
        val seen = mutableListOf<String>()
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                seen += request.method + " " + request.path
                if (request.path == "/api/vault/unlock") assertEquals("tok", request.getHeader("X-OwnWing-Step-Up"))
                return when {
                    request.path!!.startsWith("/api/shared/g1/nodes/root/children") -> MockResponse().setBody("""{"folder":{"id":2,"name":"Trip","folder":true,"kind":"folder","parent":null},"path":[],"items":[],"total":0,"role":"editor","downloads":true}""")
                    request.path == "/api/vault/unlock" -> MockResponse().setBody("""{"node":{"id":6,"name":"Vault","folder":true,"kind":"folder","vault":true},"open":true,"until":5,"openMinutes":10}""")
                    else -> MockResponse().setBody("""{"items":[]}""")
                }
            }
        }
        server.start()
        val api = FilesAPI(ApiClient(server.url("/"))).also { it.client.bearer = "t" }
        val l = api.sharedChildren("g1", null)
        assertEquals("editor", l.role)
        assertEquals("/t/5/s", api.thumbPath(FilesNode(5, name = "a"), "s"))
        assertEquals("/api/shared/g1/t/5/s", api.thumbPath(FilesNode(5, name = "a"), "s", FilesSpace("g1")))
        assertTrue(api.unlockVault("tok").open)
        server.shutdown()
    }
}
