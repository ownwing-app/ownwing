package app.ownwing

import app.ownwing.core.Account
import app.ownwing.core.AdaptiveUi
import app.ownwing.core.AppEntry
import app.ownwing.core.AppList
import app.ownwing.core.Envelope
import app.ownwing.core.FilesTarget
import app.ownwing.core.FlowChallenge
import app.ownwing.core.HomeText
import app.ownwing.core.HubData
import app.ownwing.core.OAuthError
import app.ownwing.core.OidcConfiguration
import app.ownwing.core.OwnWingJson
import app.ownwing.core.SearchHits
import app.ownwing.core.TokenResponse
import app.ownwing.core.WorkspaceResults
import app.ownwing.core.WorkspaceSearch
import app.ownwing.files.FilesDetails
import app.ownwing.files.FilesItems
import app.ownwing.files.FilesKind
import app.ownwing.files.FilesListing
import app.ownwing.files.FilesMe
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Every packages/contracts/ fixture the Android app reads decodes into its models, as the iPhone's
 * CoreTests do: a server change that breaks the app fails here first.
 */
class ContractTests {
    private fun fixture(path: String): String {
        val root = System.getProperty("ownwing.contracts") ?: "../../../packages/contracts"
        return File(root, path).readText()
    }

    private fun obj(path: String): JsonObject = OwnWingJson.parseToJsonElement(fixture(path)).jsonObject

    @Test fun discovery_offers_the_token_exchange() {
        val c = OwnWingJson.decodeFromString<OidcConfiguration>(fixture("auth/openid-configuration.json"))
        assertTrue(c.isOwnWingID)
        assertTrue(c.codeChallengeMethodsSupported.contains("S256"))
    }

    @Test fun the_native_flow_every_stage() {
        val f = obj("auth/flow.json")
        fun stage(k: String) = OwnWingJson.decodeFromJsonElement(Envelope.serializer(FlowChallenge.serializer()), f.getValue(k))
        assertEquals("identification", stage("identification").data!!.stage)
        assertEquals("sam", stage("passcode").data!!.username)
        assertEquals("totp", stage("totp").data!!.stage)
        val wrong = stage("wrongCode")
        assertFalse(wrong.ok)
        assertEquals("totp", wrong.mfa)
        val done = stage("done").data!!
        assertEquals("done", done.stage)
        assertTrue(done.code!!.startsWith("hac_"))
        assertEquals("ownwing://auth/callback", done.redirectUri)
        assertEquals("sam", done.user!!.username)
    }

    @Test fun tokens_exchange_and_refusals() {
        val t = obj("auth/token.json")
        val code = OwnWingJson.decodeFromJsonElement(TokenResponse.serializer(), t.getValue("code"))
        assertTrue(code.refreshToken!!.startsWith("hrt_"))
        assertTrue(code.accessToken.startsWith("hat_"))
        val ex = OwnWingJson.decodeFromJsonElement(TokenResponse.serializer(), t.getValue("exchange"))
        assertEquals("urn:ietf:params:oauth:token-type:jwt", ex.issuedTokenType)
        val denied = OwnWingJson.decodeFromJsonElement(OAuthError.serializer(), t.getValue("denied"))
        assertEquals("access_denied", denied.error)
        assertTrue(OwnWingJson.decodeFromJsonElement(OAuthError.serializer(), t.getValue("error")).isSignedOut)
    }

    @Test fun the_account_view() {
        val a = OwnWingJson.decodeFromString(Envelope.serializer(Account.serializer()), fixture("auth/account.json")).data!!
        assertEquals("sam", a.user!!.username)
        assertEquals("iphone", a.thisDevice!!.kind)
        assertEquals(1, a.others.size)
        assertEquals("photos", a.apps!!.first().id)
        assertNotNull(a.browsers)
        assertEquals("fr", a.locale)
    }

    @Test fun the_launcher_list() {
        val apps = OwnWingJson.decodeFromString(Envelope.serializer(AppList.serializer()), fixture("auth/apps.json")).data!!.apps
        assertEquals(listOf("photos", "sample-notes"), apps.map { it.id })
        assertEquals("#F4CE23", apps.first().color)
        assertEquals(listOf(true, false), apps.map { it.isCore })
        // an older server sends no `core`: the id decides
        assertEquals(listOf(true, false, true), listOf("photos", "sample-notes", "notes").map { AppEntry(it, it, "https://x.example.com").isCore })
        assertEquals(false, AppEntry("photos", "Photos", "https://x.example.com", core = false).isCore)
        // an adaptive extension names its first screen (packages/contracts/ui/README.md)
        // revision 4: `live`, its live document's path (§ 2.2), when the fixture names one
        val live = kotlinx.serialization.json.Json.parseToJsonElement(fixture("auth/apps.json")).jsonObject["data"]!!.jsonObject["apps"]!!.let { it as kotlinx.serialization.json.JsonArray }[1]
            .jsonObject["ui"]!!.jsonObject["live"]?.let { (it as kotlinx.serialization.json.JsonPrimitive).content }
        assertEquals(listOf(null, AdaptiveUi("/api/ui/home", "/api/ui/accessory", live)), apps.map { it.ui })
        if (live != null) assertTrue(live.startsWith("/"))
        // an extension's own icon as a PNG, public, absolute; a core app has none (Home draws its own mark)
        assertEquals(listOf(null, "https://id.example.com/icons/ext/sample-notes.png"), apps.map { it.mark })
    }

    @Test fun files_me_and_lists() {
        val me = OwnWingJson.decodeFromString<FilesMe>(fixture("files/me.json"))
        assertTrue(me.drive)
        assertTrue(me.storage!!.diskTotal > 0)
        val listing = OwnWingJson.decodeFromString<FilesListing>(fixture("files/children.json"))
        assertEquals(listing.total, listing.items.size)
        assertTrue(listing.items.any { it.folder && it.kind == FilesKind.FOLDER })
        val nested = OwnWingJson.decodeFromString<FilesListing>(fixture("files/children-nested.json"))
        assertTrue(nested.path.size > 1)
        for (f in listOf("files/recent.json", "files/starred.json", "files/trash.json", "files/search.json")) {
            val items = OwnWingJson.decodeFromString<FilesItems>(fixture(f)).items
            assertTrue("$f has items", items.isNotEmpty())
        }
        assertTrue(OwnWingJson.decodeFromString<FilesItems>(fixture("files/trash.json")).items.all { it.trashedAt != null })
        val d = OwnWingJson.decodeFromString<FilesDetails>(fixture("files/details-folder.json"))
        assertEquals("green", d.node.color)
        assertEquals(2, d.contents!!.files)
    }

    @Test fun every_files_kind_the_fixtures_use_is_known() {
        val all = listOf("children.json", "children-nested.json", "recent.json", "starred.json", "search.json").flatMap {
            val e = OwnWingJson.parseToJsonElement(fixture("files/$it")).jsonObject
            (e["items"] as kotlinx.serialization.json.JsonArray).map { n -> n.jsonObject["kind"].toString().trim('"') }
        }.toSet()
        val known = FilesKind.entries.map { it.name.lowercase() }.toSet()
        assertTrue("unknown kinds: ${all - known}", known.containsAll(all))
    }

    @Test fun files_ai_phase_four_fixtures() {
        val status = OwnWingJson.decodeFromString<app.ownwing.files.FilesAIStatus>(fixture("files/ai-status.json"))
        assertTrue(status.on && status.gpu && status.ml)
        assertEquals(5, status.total)
        assertEquals(listOf(app.ownwing.files.FilesDocType.INVOICE, app.ownwing.files.FilesDocType.CONTRACT), status.types.map { it.docType })
        val node = OwnWingJson.decodeFromString<app.ownwing.files.FilesNodeAI>(fixture("files/ai-node.json"))
        assertTrue(node.indexed && node.ocr)
        assertEquals(listOf("iban"), node.sensitive)
        val hit = OwnWingJson.decodeFromString<FilesItems>(fixture("files/search-meaning.json")).items.single()
        assertTrue(hit.byMeaning)
        assertEquals("contract", hit.doctype)
        val dups = OwnWingJson.decodeFromString<app.ownwing.files.FilesDuplicates>(fixture("files/duplicates.json"))
        assertTrue(dups.groups.single().copies)
        assertEquals(22L, dups.wasted)
        val tips = OwnWingJson.decodeFromString<app.ownwing.files.FilesTips>(fixture("files/tips.json"))
        assertEquals(1, tips.duplicates.groups)
        val sug = OwnWingJson.decodeFromString<app.ownwing.files.FilesSuggestions>(fixture("files/suggestions.json")).items.single()
        assertEquals("Invoices", sug.folder.path)
        assertTrue(sug.folder.isNew && sug.folder.id == null)
        assertEquals("Invoices go here", sug.reason)
        val ask = OwnWingJson.decodeFromString<app.ownwing.files.FilesAskBody>(fixture("files/ask.json"))
        assertEquals(1, ask.sources.single().n)
        val similar = OwnWingJson.decodeFromString<FilesItems>(fixture("files/similar.json")).items.single()
        assertTrue(similar.copy)
    }

    // --- Home: OwnWing ID's search and Today, and each app's own search shape ---

    @Test fun ownwing_id_search_groups_every_app() {
        val r = OwnWingJson.decodeFromString(Envelope.serializer(WorkspaceResults.serializer()), fixture("auth/search.json")).data!!
        assertTrue(r.groups.isNotEmpty())
        for (g in r.groups) {
            assertTrue(g.app.isNotEmpty() && g.name.isNotEmpty())
            assertTrue(g.url.startsWith("https://"))
            for (h in g.items) {
                assertTrue(h.id.isNotEmpty() && h.title.isNotEmpty())
                assertTrue("a hit's url is absolute on its app's origin", h.url.startsWith(g.url))
                h.thumb?.let { assertTrue("a thumb is a path on OwnWing ID", it.startsWith("/api/hub/thumb?")) }
            }
        }
        assertNotNull(r.groups.flatMap { it.items }.firstOrNull { it.thumb != null })
        val files = r.groups.first { it.app == "files" }.items.first { it.url.contains("open=") }
        assertEquals(FilesTarget(3, 42), WorkspaceSearch.filesTarget(WorkspaceSearch.path(files.url)))
    }

    @Test fun ownwing_id_hub_today() {
        val today = OwnWingJson.decodeFromString(Envelope.serializer(HubData.serializer()), fixture("auth/hub.json")).data!!.today
        assertTrue(today.isNotEmpty())
        assertTrue(today.all { it.app.isNotEmpty() && it.id.isNotEmpty() && it.url.startsWith("https://") })
        val reminder = today.first { it.isReminder }
        assertNotNull(reminder.due)
        assertEquals(reminder.due, reminder.time)
        assertTrue(reminder.overdue(reminder.due!! + 1))
        assertFalse(reminder.overdue(reminder.due!! - 1))
        val event = today.first { !it.isReminder }
        assertNotNull(event.start)
        assertFalse(event.overdue(Long.MAX_VALUE))
        // sorted by time
        val times = today.mapNotNull { it.time }
        assertEquals(times.sorted(), times)
    }

    @Test fun every_core_app_answers_the_shared_search_shape() {
        val fixtures = mapOf(
            "files" to "files/search-hits.json", "photos" to "photos/search-hits.json", "calendar" to "calendar/search.json",
            "contacts" to "contacts/search.json", "notes" to "notes/search.json",
        )
        for ((app, path) in fixtures) {
            val hits = OwnWingJson.decodeFromString<SearchHits>(fixture(path))
            assertEquals(path, app, hits.app)
            assertTrue(path, hits.items.isNotEmpty())
            assertTrue(path, hits.items.all { it.id.isNotEmpty() && it.title.isNotEmpty() && it.kind.isNotEmpty() })
        }
    }

    @Test fun home_rules() {
        assertEquals(null, WorkspaceSearch.query(" a "))
        assertEquals("ab", WorkspaceSearch.query("  ab "))
        assertEquals("/drive/3?open=42", WorkspaceSearch.path("https://files.example.com/drive/3?open=42"))
        assertEquals(FilesTarget(3, null), WorkspaceSearch.filesTarget("/drive/3"))
        assertEquals(null, WorkspaceSearch.filesTarget("/search?q=x"))
        assertEquals("Alice", HomeText.firstName("  Alice Martin "))
        assertEquals("", HomeText.firstName(null))
        assertEquals("Good night, Alice", HomeText.greeting(4, "Alice"))
        assertEquals("Good morning, Alice", HomeText.greeting(5, "Alice"))
        assertEquals("Good afternoon, Alice", HomeText.greeting(12, "Alice"))
        assertEquals("Good evening, Alice", HomeText.greeting(18, "Alice"))
    }

    @Test fun home_entrance_timeline() {
        val e = app.ownwing.app.HubEntrance
        // the glow: from nothing, scaled up, to still
        assertEquals(0f, e.glow(0f, false).alpha)
        assertEquals(1.15f, e.glow(0f, false).scale, 1e-4f)
        assertEquals(1f, e.glow(900f, false).alpha)
        // the name waits 220 ms, 20 dp below, and is in place 560 ms later
        assertEquals(0f, e.greetingLine(1, 220f, false).alpha)
        assertEquals(20f, e.greetingLine(1, 220f, false).rise, 1e-4f)
        assertEquals(1f, e.greetingLine(1, 780f, false).alpha)
        // Today's cards 70 ms apart from 540; their counts count up over 700 ms
        assertEquals(680f, e.todayCardAt(1))
        assertEquals(0.96f, e.todayCard(0, 0f, false).scale, 1e-4f)
        assertEquals(0, e.count(4, 610f, 610f, false))
        assertEquals(4, e.count(4, 610f, 1310f, false))
        // the app cards' spring overshoots a little and settles on 1
        assertTrue((0..800).map { e.spring(it / 1000f) }.max() > 1f)
        assertEquals(1f, e.spring(1.5f), 1e-3f)
        assertEquals(0.9f, e.card(800f, 800f, false).scale, 1e-4f)
        // reduced motion: nothing moves, scales or counts, the glow is there at once, all of it in 200 ms
        assertEquals(1f, e.glow(0f, true).alpha)
        assertEquals(0f, e.card(2000f, 100f, true).rise)
        assertEquals(1f, e.card(2000f, 100f, true).scale)
        assertEquals(4, e.count(4, 610f, 0f, true))
        assertEquals(1f, e.greetingLine(1, 200f, true).alpha)
    }
}
