package app.ownwing

import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.AppEntry
import app.ownwing.core.Http
import app.ownwing.core.MemoryStore
import app.ownwing.core.ModuleID
import app.ownwing.core.ServerSettings
import app.ownwing.files.FilesAPI
import app.ownwing.files.FilesFormat
import app.ownwing.files.FilesNode
import app.ownwing.files.FilesOrder
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.util.Locale

class FilesTest {
    private fun node(id: Int, name: String, folder: Boolean = false) = FilesNode(id = id, name = name, folder = folder)

    @Test fun signs_in_with_its_token_and_reads_every_page() = runBlocking {
        val server = MockWebServer()
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val p = request.requestUrl!!
                return when {
                    p.encodedPath == "/api/auth/phone" -> {
                        assertEquals("1", request.getHeader("X-Files"))
                        assertTrue(request.body.readUtf8().contains("\"token\":\"jwt\""))
                        MockResponse().setBody("""{"token":"fs_1","person":{"sub":"owner","username":"alex","name":"Alex","scopes":["files"]}}""")
                    }
                    request.getHeader("Authorization") != "Bearer fs_1" -> MockResponse().setResponseCode(401).setBody("""{"error":"Sign in again."}""")
                    p.encodedPath == "/api/nodes/root/children" -> {
                        val off = p.queryParameter("offset")?.toInt() ?: 0
                        val items = (off until minOf(off + 2, 3)).joinToString(",") { """{"id":${it + 2},"name":"f$it","kind":"text","ver":"v"}""" }
                        MockResponse().setBody("""{"folder":{"id":1,"name":"My Drive","folder":true,"kind":"folder"},"path":[{"id":1,"name":"My Drive"}],"items":[$items],"total":3,"offset":$off}""")
                    }
                    else -> MockResponse().setResponseCode(404).setBody("""{"error":"Not here."}""")
                }
            }
        }
        server.start()
        val api = FilesAPI(ApiClient(server.url("/")))
        try { api.children(null); fail() } catch (e: ApiError.Unauthorized) { assertEquals("Sign in again.", e.message) }
        assertEquals("alex", api.signIn("jwt").person.username)
        assertEquals(listOf("f0", "f1", "f2"), api.children(null).items.map { it.name })
        try { api.details(99); fail() } catch (e: ApiError.Server) { assertEquals(404, e.status); assertEquals("Not here.", e.message) }
        server.shutdown()
    }

    @Test fun folders_first_then_names_as_people_read_them() {
        val sorted = listOf(node(1, "b10"), node(2, "B2"), node(3, "zeta", folder = true), node(4, "a1")).sortedWith(FilesOrder.comparator).map { it.name }
        assertEquals(listOf("zeta", "a1", "B2", "b10"), sorted)
    }

    @Test fun sizes() {
        assertEquals("999 B", FilesFormat.size(999, Locale.US))
        assertEquals("1.5 kB", FilesFormat.size(1500, Locale.US))
        assertEquals("12 MB", FilesFormat.size(12_400_000, Locale.US))
    }

    @Test fun addresses_from_ownwing_id_and_typed_ones_win() {
        val s = ServerSettings(MemoryStore())
        assertEquals("https://ownwing.example.com/", Http.parseAddress("ownwing.example.com/")!!.toString())
        assertNull(Http.parseAddress("not an address"))
        val changed = s.setDiscovered(listOf(AppEntry("files", "Files", "https://files.example.com"), AppEntry("sample-notes", "Notes", "https://n.example.com")))
        assertEquals(listOf(ModuleID.FILES), changed)
        assertEquals("files.example.com", s.url(ModuleID.FILES)!!.host)
        s.setTyped(ModuleID.FILES, Http.parseAddress("files.lan.test"))
        assertEquals("files.lan.test", s.url(ModuleID.FILES)!!.host)
        assertEquals(emptyList<ModuleID>(), s.setDiscovered(emptyList()))
        s.setTyped(ModuleID.FILES, null)
        assertNull(s.url(ModuleID.FILES))
    }

    @Test fun joins_paths_under_a_prefix() {
        assertEquals("https://x.example.com/api/v1/me?a=1", Http.join(Http.parseAddress("x.example.com/api/v1")!!, "/me", mapOf("a" to "1")).toString())
    }
}
