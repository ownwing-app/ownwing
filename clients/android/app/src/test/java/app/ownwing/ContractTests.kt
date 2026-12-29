package app.ownwing

import app.ownwing.core.Account
import app.ownwing.core.AdaptiveUi
import app.ownwing.core.AppEntry
import app.ownwing.core.AppList
import app.ownwing.core.Envelope
import app.ownwing.core.FoundTarget
import app.ownwing.core.FlowChallenge
import app.ownwing.core.HomeText
import app.ownwing.core.HubData
import app.ownwing.core.HubTodayItem
import app.ownwing.core.ModuleID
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
        assertEquals("#FF7FA8", apps.first().color)
        assertEquals(listOf(true, false), apps.map { it.isCore })
        assertEquals(listOf(listOf("fr", "pt-BR"), listOf("fr")), apps.map { it.languages })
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
        assertEquals(listOf(null, "https://ownwing.example.com/icons/ext/sample-notes.png"), apps.map { it.mark })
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

    // --- Home: OwnWing's search and Today, and each app's own search shape ---

    @Test fun ownwing_id_search_groups_every_app() {
        val r = OwnWingJson.decodeFromString(Envelope.serializer(WorkspaceResults.serializer()), fixture("auth/search.json")).data!!
        assertTrue(r.groups.isNotEmpty())
        for (g in r.groups) {
            assertTrue(g.app.isNotEmpty() && g.name.isNotEmpty())
            assertTrue(g.url.startsWith("https://"))
            for (h in g.items) {
                assertTrue(h.id.isNotEmpty() && h.title.isNotEmpty())
                assertTrue("a hit's url is absolute on its app's origin", h.url.startsWith(g.url))
                h.thumb?.let { assertTrue("a thumb is a path on OwnWing", it.startsWith("/api/hub/thumb?")) }
            }
        }
        assertNotNull(r.groups.flatMap { it.items }.firstOrNull { it.thumb != null })
        val files = r.groups.first { it.app == "files" }
        val pdf = files.items.first { it.url.contains("open=") }
        assertEquals(FoundTarget.Drive(3, 42, pdf.subtitle!!), WorkspaceSearch.target(ModuleID.FILES, WorkspaceSearch.path(pdf.url, files.url), pdf.kind, pdf.title, pdf.subtitle))
        // every hit names something its module opens
        for (g in r.groups) for (h in g.items) {
            assertNotNull(h.url, WorkspaceSearch.target(ModuleID.of(g.app)!!, WorkspaceSearch.path(h.url, g.url), h.kind, h.title, h.subtitle))
        }
    }

    @Test fun ownwing_id_hub_today() {
        val today = OwnWingJson.decodeFromString(Envelope.serializer(HubData.serializer()), fixture("auth/hub.json")).data!!.today
        assertTrue(today.isNotEmpty())
        assertTrue(today.all { it.app.isNotEmpty() && it.id.isNotEmpty() && it.url.startsWith("https://") })
        val reminder = today.first { it.isReminder }
        assertNotNull(reminder.due)
        assertEquals(reminder.due, reminder.time)
        assertTrue(reminder.overdue(reminder.due!! + 1, java.time.ZoneOffset.UTC))
        assertFalse(reminder.overdue(reminder.due!! - 1, java.time.ZoneOffset.UTC))
        // a day without a time is late only once that day is over
        val day = HubTodayItem(kind = "reminder", allDay = true, due = 86_400_000)
        assertFalse(day.overdue(2 * 86_400_000L - 1, java.time.ZoneOffset.UTC))
        assertTrue(day.overdue(2 * 86_400_000L, java.time.ZoneOffset.UTC))
        val event = today.first { !it.isReminder }
        assertNotNull(event.start)
        assertFalse(event.overdue(Long.MAX_VALUE, java.time.ZoneOffset.UTC))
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

    /** Where each core module opens a hit: the same answers as the iPhone's `WorkspaceContractTests.testFoundTargets`. */
    @Test fun found_targets() {
        assertEquals("/drive/3?open=42", WorkspaceSearch.path("https://files.example.com/drive/3?open=42", "https://files.example.com/"))
        assertEquals("/drive/3", WorkspaceSearch.path("https://example.com/files/drive/3", "https://example.com/files"))
        assertEquals("/", WorkspaceSearch.path("https://example.com/files", "https://example.com/files"))
        assertEquals("/event/a%2Fb#x", WorkspaceSearch.path("https://calendar.example.com/event/a%2Fb#x"))
        assertEquals("/", WorkspaceSearch.path("https://calendar.example.com"))
        assertEquals("/drive/3", WorkspaceSearch.path("/drive/3"))

        assertEquals(FoundTarget.Photo("beach", 412), WorkspaceSearch.target(ModuleID.PHOTOS, "/search?q=beach&photo=412"))
        assertEquals(FoundTarget.Photo("beach", null), WorkspaceSearch.target(ModuleID.PHOTOS, "/search?q=beach"))
        assertEquals(FoundTarget.Photo("sunset at sea", 7), WorkspaceSearch.target(ModuleID.PHOTOS, "/search?q=sunset%20at%20sea&photo=7"))
        assertEquals(null, WorkspaceSearch.target(ModuleID.PHOTOS, "/search"))
        assertEquals(FoundTarget.Drive(3, 14, "Taxes"), WorkspaceSearch.target(ModuleID.FILES, "/drive/3?open=14", "pdf", "Lease.pdf", "Taxes"))
        assertEquals(FoundTarget.Drive(3, null, "Taxes"), WorkspaceSearch.target(ModuleID.FILES, "/drive/3", "folder", "Taxes", "Documents"))
        assertEquals(null, WorkspaceSearch.target(ModuleID.FILES, "/trash"))
        assertEquals(null, WorkspaceSearch.target(ModuleID.FILES, "/drive/x"))
        assertEquals(FoundTarget.Note("n_q7s2u5w8y3"), WorkspaceSearch.target(ModuleID.NOTES, "/note/n_q7s2u5w8y3"))
        assertEquals(FoundTarget.Event("alex/calendar/70B5A0A5.ics"), WorkspaceSearch.target(ModuleID.CALENDAR, "/event/alex/calendar/70B5A0A5.ics"))
        assertEquals(FoundTarget.Event("alex/my cal/e1"), WorkspaceSearch.target(ModuleID.CALENDAR, "/event/alex/my%20cal/e1"))
        assertEquals(FoundTarget.Reminder("alex/reminders/r1"), WorkspaceSearch.target(ModuleID.REMINDERS, "/reminder/alex/reminders/r1"))
        assertEquals(FoundTarget.Contact("alex/contacts/6F1A"), WorkspaceSearch.target(ModuleID.CONTACTS, "/contact/alex/contacts/6F1A"))
        assertEquals(null, WorkspaceSearch.target(ModuleID.CALENDAR, "/reminder/alex/reminders/r1"))
        assertEquals(null, WorkspaceSearch.target(ModuleID.NOTES, "/note/"))
        assertEquals(null, WorkspaceSearch.target(ModuleID.NOTES, "/"))

        // every app's own search answer, and Today's lines, name something to open
        val fixtures = mapOf(
            ModuleID.FILES to "files/search-hits.json", ModuleID.PHOTOS to "photos/search-hits.json", ModuleID.CALENDAR to "calendar/search.json",
            ModuleID.CONTACTS to "contacts/search.json", ModuleID.NOTES to "notes/search.json",
        )
        for ((m, path) in fixtures) for (h in OwnWingJson.decodeFromString<SearchHits>(fixture(path)).items) {
            assertNotNull("$path: ${h.url}", WorkspaceSearch.target(m, WorkspaceSearch.path(h.url), h.kind, h.title, h.subtitle))
        }
        val today = OwnWingJson.decodeFromString(Envelope.serializer(HubData.serializer()), fixture("auth/hub.json")).data!!.today
        for (i in today) assertNotNull(i.url, WorkspaceSearch.target(ModuleID.of(i.app)!!, WorkspaceSearch.path(i.url)))
    }

    @Test fun home_rules() {
        assertEquals(null, WorkspaceSearch.query(" a "))
        assertEquals("ab", WorkspaceSearch.query("  ab "))
        assertEquals("/drive/3?open=42", WorkspaceSearch.path("https://files.example.com/drive/3?open=42"))
        assertEquals("Alice", HomeText.firstName("  Alice Martin "))
        assertEquals("", HomeText.firstName(null))
        assertEquals("Good night, Alice", HomeText.greeting(4, "Alice"))
        assertEquals("Good morning, Alice", HomeText.greeting(5, "Alice"))
        assertEquals("Good afternoon, Alice", HomeText.greeting(12, "Alice"))
        assertEquals("Good evening, Alice", HomeText.greeting(18, "Alice"))
    }

    @Test fun home_entrance_timeline() {
        val e = app.ownwing.app.HubEntrance
        // the greeting waits 80 ms, 20 dp below, and is in place 560 ms later
        assertEquals(0f, e.greeting(80f, false).alpha)
        assertEquals(20f, e.greeting(80f, false).rise, 1e-4f)
        assertEquals(1f, e.greeting(640f, false).alpha)
        // the logos 40 ms apart from 240, each from 28 dp above
        assertEquals(320f, e.appAt(2))
        assertEquals(0f, e.app(2, 320f, false).alpha)
        assertEquals(-28f, e.app(2, 320f, false).rise, 1e-4f)
        assertEquals(0f, e.app(7, e.end(8), false).rise, 0.1f)
        assertEquals(1f, e.today(e.end(0), false).alpha)
        // the spring they land on overshoots a little and settles on 1
        assertTrue((0..800).map { e.spring(it / 1000f) }.max() > 1f)
        assertEquals(1f, e.spring(1.5f), 1e-3f)
        // reduced motion: nothing moves, all of it in 200 ms
        assertEquals(0f, e.app(2, 100f, true).rise)
        assertEquals(0f, e.owen(100f, true).rise)
        assertEquals(1f, e.app(2, 200f, true).alpha)
        assertEquals(1f, e.greeting(200f, true).alpha)
    }

    @Test fun notifications_list_and_settings() {
        val l = OwnWingJson.decodeFromString(Envelope.serializer(app.ownwing.core.NotificationList.serializer()), fixture("notifications/list.json")).data!!
        assertEquals(4, l.items.size)
        assertEquals(3, l.unread)
        assertEquals(l.items.count { !it.read }, l.unread)
        assertEquals(null, l.next)
        val first = l.items[0]
        assertEquals("n_wYYhxRePLRC7IiOZ", first.id)
        assertEquals("reminders", first.app)
        assertEquals("reminder.due", first.kind)
        assertEquals("Water the plants", first.title)
        assertEquals("Due now · Home", first.body)
        assertEquals(1796592192682L, first.time)
        assertFalse(first.read)
        assertTrue("newest first", l.items.zipWithNext().all { (a, b) -> a.time >= b.time })
        val backup = l.items.first { it.kind == "backup.failed" }
        assertEquals(listOf("Try again"), backup.actions.map { it.title })
        assertEquals("https://photos.example.com/backup?retry=1", backup.actions[0].url)
        val own = l.items.first { it.app == "ownwing" }
        assertTrue(own.read)
        for (n in l.items) {
            assertTrue(n.id.startsWith("n_"))
            val app = l.apps.first { it.app == n.app }
            assertTrue("a notification's url is absolute on its app's origin", n.url!!.startsWith(app.url))
        }
        assertEquals(listOf("ownwing", "photos", "files", "reminders"), l.apps.map { it.app })
        assertEquals("#36A9FF", l.apps.first { it.app == "files" }.color)
        assertEquals(null, l.apps.first { it.app == "ownwing" }.color)
        assertEquals(l.unread, l.apps.sumOf { it.unread })
        // the phone opens it as a search hit: the path on its app's address
        assertEquals("/f/42", WorkspaceSearch.path(l.items[1].url!!, l.apps.first { it.app == "files" }.url))

        val s = OwnWingJson.decodeFromString(Envelope.serializer(app.ownwing.core.NotificationSettings.serializer()), fixture("notifications/settings.json")).data!!
        assertEquals("ownwing", s.apps.first().app)
        assertEquals("OwnWing", s.apps.first().name)
        assertEquals(8, s.apps.size)
        assertFalse(s.apps.first { it.app == "notes" }.on)
        assertTrue(s.apps.filter { it.app != "notes" }.all { it.on })
        assertEquals("Sample Notes", s.apps.first { it.app == "sample-notes" }.name)
        assertEquals("#FFD60A", s.apps.first { it.app == "sample-notes" }.color)
    }
}
