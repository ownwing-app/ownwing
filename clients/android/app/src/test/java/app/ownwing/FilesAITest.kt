package app.ownwing

import app.ownwing.core.ApiClient
import app.ownwing.files.FilesAIRules
import app.ownwing.files.FilesAPI
import app.ownwing.files.FilesAskAnswer
import app.ownwing.files.FilesAskSource
import app.ownwing.files.FilesDocType
import app.ownwing.files.FilesSummaryAnswer
import app.ownwing.files.Pt
import app.ownwing.files.Quad
import app.ownwing.files.ScanEdges
import app.ownwing.files.ask
import app.ownwing.files.search
import app.ownwing.files.summary
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

/** Files phase 4: search filters, ask and summaries, the answer's citations, and the scan's edge detection. */
class FilesAITest {
    @Test fun doc_types_read_leniently_and_chips_skip_other() {
        assertEquals(FilesDocType.PAYSLIP, FilesDocType.of("payslip"))
        assertEquals(FilesDocType.OTHER, FilesDocType.of("a-type-from-a-newer-server"))
        assertEquals(FilesDocType.OTHER, FilesDocType.of(null))
        assertTrue(FilesDocType.OTHER !in FilesDocType.chips)
        assertEquals(11, FilesDocType.chips.size)
    }

    @Test fun citations_are_listed_once_in_order() {
        assertEquals(listOf(2, 1), FilesAIRules.cited("It ends in June [2], see also [1] and [2] again [x] [ 3"))
        val sources = listOf(FilesAskSource(1, 10, "a"), FilesAskSource(2, 11, "b"), FilesAskSource(3, 12, "c"))
        assertEquals(listOf(2, 1, 3), FilesAIRules.ordered(sources, "yes [2] and [1]").map { it.n })
        assertEquals("Needs one.", FilesAIRules.needsGpu("""{"error":"Needs one.","needs":"gpu"}"""))
        assertNull(FilesAIRules.needsGpu("""{"error":"Nope"}"""))
        assertNull(FilesAIRules.needsGpu("not json"))
    }

    @Test fun search_sends_the_filters_and_ask_knows_a_missing_gpu() = runBlocking {
        val server = MockWebServer()
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse = when (request.requestUrl!!.encodedPath) {
                "/api/search" -> {
                    val u = request.requestUrl!!
                    assertEquals("lease", u.queryParameter("q"))
                    assertEquals("contract", u.queryParameter("doctype"))
                    assertEquals("true", u.queryParameter("sensitive"))
                    assertEquals("false", u.queryParameter("meaning"))
                    MockResponse().setBody("""{"items":[{"id":3,"name":"Lease.txt","match":"meaning","doctype":"contract","sensitive":["iban"]}]}""")
                }
                "/api/ai/ask" -> {
                    if (request.body.readUtf8().contains("gpu")) MockResponse().setBody("""{"answer":"June [1]","sources":[{"n":1,"id":3,"name":"Lease.txt","kind":"text"}]}""")
                    else MockResponse().setResponseCode(409).setBody("""{"error":"Needs a GPU.","needs":"gpu"}""")
                }
                "/api/nodes/3/summary" -> MockResponse().setBody("""{"summary":"A lease.","cached":true}""")
                else -> MockResponse().setResponseCode(404).setBody("""{"error":"No."}""")
            }
        }
        server.start()
        val api = FilesAPI(ApiClient(server.url("/")))
        val hit = api.search("lease", doctype = FilesDocType.CONTRACT, sensitive = true, meaning = false).single()
        assertTrue(hit.byMeaning)
        assertEquals(listOf("iban"), hit.sensitive)
        assertTrue(api.ask("is there a gpu?") is FilesAskAnswer.Answer)
        assertEquals("Needs a GPU.", (api.ask("what?") as FilesAskAnswer.NeedsGpu).message)
        assertEquals(FilesSummaryAnswer.Summary("A lease.", true), api.summary(3))
        server.shutdown()
    }

    // --- edge detection: a light page on a dark table, drawn as pixels ---

    private fun scene(w: Int, h: Int, page: Quad?, paper: Int = 230, table: Int = 60, ink: Int = 20): IntArray {
        val g = IntArray(w * h) { table }
        if (page != null) for (y in 0 until h) for (x in 0 until w) {
            val p = Pt((x + 0.5) / w, (y + 0.5) / h)
            if (inside(page, p)) g[y * w + x] = paper
        }
        // some lines of text on the paper, which must not matter
        if (page != null) for (y in (h * 0.3).toInt() until (h * 0.7).toInt() step 6) for (x in (w * 0.35).toInt() until (w * 0.65).toInt()) if (g[y * w + x] == paper) g[y * w + x] = ink
        return g
    }

    private fun inside(q: Quad, p: Pt): Boolean {
        val c = q.corners
        var sign = 0
        for (i in 0 until 4) {
            val a = c[i]; val b = c[(i + 1) % 4]
            val cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
            val s = if (cross > 0) 1 else -1
            if (sign == 0) sign = s else if (s != sign) return false
        }
        return true
    }

    private fun near(a: Pt, b: Pt, tol: Double = 0.04) = abs(a.x - b.x) < tol && abs(a.y - b.y) < tol

    @Test fun finds_a_straight_page() {
        val page = Quad(Pt(0.15, 0.1), Pt(0.85, 0.1), Pt(0.85, 0.9), Pt(0.15, 0.9))
        val q = ScanEdges.detect(scene(160, 200, page), 160, 200)
        assertNotNull(q)
        q!!
        assertTrue(near(q.tl, page.tl) && near(q.tr, page.tr) && near(q.br, page.br) && near(q.bl, page.bl))
        assertTrue(ScanEdges.convex(q))
    }

    @Test fun finds_a_page_photographed_at_an_angle() {
        val page = Quad(Pt(0.2, 0.12), Pt(0.9, 0.2), Pt(0.82, 0.92), Pt(0.1, 0.8))
        val q = ScanEdges.detect(scene(200, 200, page), 200, 200)
        assertNotNull(q)
        q!!
        assertTrue(near(q.tl, page.tl, 0.05) && near(q.tr, page.tr, 0.05) && near(q.br, page.br, 0.05) && near(q.bl, page.bl, 0.05))
    }

    @Test fun finds_a_dark_page_on_a_light_table() {
        val page = Quad(Pt(0.2, 0.2), Pt(0.8, 0.2), Pt(0.8, 0.8), Pt(0.2, 0.8))
        val q = ScanEdges.detect(scene(120, 120, page, paper = 40, table = 220, ink = 200), 120, 120)
        assertNotNull(q)
        assertTrue(near(q!!.tl, page.tl) && near(q.br, page.br))
    }

    @Test fun says_nothing_when_there_is_no_page() {
        assertNull(ScanEdges.detect(scene(100, 100, null), 100, 100))
        assertNull(ScanEdges.detect(IntArray(100 * 100) { 128 }, 100, 100))
        // a speck on the table is not a page
        val speck = Quad(Pt(0.4, 0.4), Pt(0.5, 0.4), Pt(0.5, 0.5), Pt(0.4, 0.5))
        assertNull(ScanEdges.detect(scene(100, 100, speck), 100, 100))
        assertNull(ScanEdges.detect(IntArray(4), 2, 2))
    }

    @Test fun output_size_and_scaling() {
        val q = Quad(Pt(0.1, 0.1), Pt(0.9, 0.1), Pt(0.9, 0.9), Pt(0.1, 0.9))
        assertEquals(800 to 600, q.outputSize(1000, 750))
        assertEquals(0.64, q.area, 1e-9)
        assertEquals(200 to 100, ScanEdges.downscale(4000, 2000))
        assertEquals(50 to 40, ScanEdges.downscale(50, 40))
        val bow = Quad(Pt(0.1, 0.1), Pt(0.9, 0.9), Pt(0.9, 0.1), Pt(0.1, 0.9))
        assertTrue(!ScanEdges.convex(bow))
    }
}
