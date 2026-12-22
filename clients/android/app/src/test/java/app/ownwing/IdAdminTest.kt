package app.ownwing

import app.ownwing.core.Account
import app.ownwing.core.ApplicationDraft
import app.ownwing.core.ApplicationList
import app.ownwing.core.AppAllow
import app.ownwing.core.AuditList
import app.ownwing.core.Catalog
import app.ownwing.core.ClientSecret
import app.ownwing.core.Envelope
import app.ownwing.core.EraseJob
import app.ownwing.core.LanguageRules
import app.ownwing.core.OwnWingJson
import app.ownwing.core.OwnWingText
import app.ownwing.core.Tone
import app.ownwing.core.lifetimeWords
import app.ownwing.core.siteChanges
import app.ownwing.core.siteId
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The people manager's deeper half and Single sign-on (packages/contracts/auth): catalog, audit, erase, applications, passkeys, language. */
class IdAdminTest {
    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path).readText()
    private fun obj(path: String): JsonObject = OwnWingJson.parseToJsonElement(fixture(path)).jsonObject

    @Test fun catalog_roles_and_names() {
        val c = OwnWingJson.decodeFromString(Envelope.serializer(Catalog.serializer()), fixture("auth/catalog.json")).data!!
        assertEquals(listOf("photos", "files", "sample-notes"), c.apps.map { it.id })
        assertEquals("photos.child", c.apps[0].defaults["child"])
        assertTrue(c.apps[2].scopes.first { it.id == "export" }.adminOnly)
        assertEquals("Own library", c.roleName("photos.library"))
        assertEquals("Photos", c.appName("photos"))
        assertEquals("nope", c.appName("nope"))
    }

    @Test fun audit_events_in_words() {
        val list = OwnWingJson.decodeFromString(Envelope.serializer(AuditList.serializer()), fixture("auth/activity.json")).data!!
        assertEquals(4, list.events.size)
        val names = mapOf("owner" to "Owner", "u_b3saqwhjkp" to "Robin")
        val (invited, tone) = OwnWingText.describe(list.events[0], names)
        assertEquals("Owner invited Robin", invited)
        assertEquals(Tone.ADMIN, tone)
        assertEquals("Owner signed in with a passcode", OwnWingText.describe(list.events[2], names).first)
        assertEquals("Owner set up OwnWing", OwnWingText.describe(list.events[3], names).first)
        // a name nobody knows is "Someone", an event nobody knows is its own name
        assertEquals("Someone signed in with a passcode", OwnWingText.describe(list.events[2], emptyMap()).first)
        assertEquals("future.event", OwnWingText.describe(list.events[2].copy(event = "future.event"), names).first)
        assertEquals("A sign-in was refused", OwnWingText.describe(list.events[2].copy(event = "signin.failed", actor = null, subject = null), names).first)
        assertEquals(Tone.OFF, OwnWingText.describe(list.events[2].copy(event = "signin.failed", actor = null, subject = null), names).second)
    }

    @Test fun erase_job() {
        val job = OwnWingJson.decodeFromString(Envelope.serializer(EraseJob.serializer()), fixture("auth/erase.json")).data!!
        assertEquals("done", job.state)
        assertTrue(job.finished)
        assertEquals("sam-2026-12-03", job.archive)
        assertEquals(listOf("Photos", "Files"), job.apps.map { it.name })
        assertTrue(job.apps.all { it.exported && it.erased })
        assertFalse(EraseJob(state = "erasing").finished)
    }

    @Test fun applications_and_secret() {
        val apps = OwnWingJson.decodeFromString(Envelope.serializer(ApplicationList.serializer()), fixture("auth/applications.json")).data!!.apps
        val photos = apps.first { it.id == "photos" }
        assertEquals("web", photos.kind)
        assertEquals(600, photos.accessTokenSeconds)
        assertEquals("http://photos:8080", photos.eventsUrl)
        assertEquals(4, photos.scopes!!.size)
        assertTrue(apps.any { !it.enabled })
        val s = obj("auth/app-secret.json")
        val given = OwnWingJson.decodeFromJsonElement(Envelope.serializer(ClientSecret.serializer()), s.getValue("given")).data!!
        assertTrue(given.secret!!.startsWith("hcs_"))
        assertTrue(given.app.hasSecret)
        assertNull(OwnWingJson.decodeFromJsonElement(Envelope.serializer(ClientSecret.serializer()), s.getValue("removed")).data!!.secret)
    }

    @Test fun application_draft_sends_only_what_changed() {
        val a = OwnWingJson.decodeFromString(Envelope.serializer(ApplicationList.serializer()), fixture("auth/applications.json")).data!!.apps.first { it.id == "photos" }
        val d = ApplicationDraft.from(a)
        assertTrue(d.changes(a).isEmpty())
        val c = d.copy(accessMinutes = 20, redirects = "https://a.example.com/cb\n\n https://b.example.com/cb ", events = "", consent = "explicit").changes(a)
        assertEquals(setOf("accessTokenSeconds", "redirectUris", "eventsUrl", "consent"), c.keys)
        assertEquals(1200, c.getValue("accessTokenSeconds").jsonPrimitive.content.toInt())
        assertEquals(listOf("https://a.example.com/cb", "https://b.example.com/cb"), c.getValue("redirectUris").jsonArray.map { it.jsonPrimitive.content })
        assertEquals("null", c.getValue("eventsUrl").toString())
    }

    @Test fun site_changes_and_ids() {
        val c = siteChanges(AppAllow(admins = true, groups = listOf("g1"), people = listOf("u1")), enabled = false)
        assertEquals(setOf("allow", "enabled"), c.keys)
        assertEquals("status-page", siteId("Status Page!"))
        assertEquals("a-b", siteId("  A  B "))
    }

    @Test fun lifetimes_in_words() {
        assertEquals("1 day", lifetimeWords(86400).replace("{n, plural, one {# day} other {# days}}", "1 day"))
        assertEquals("Never expires", lifetimeWords(0))
    }

    @Test fun account_passkey_list() {
        val a = OwnWingJson.decodeFromString(Envelope.serializer(Account.serializer()), fixture("auth/account.json")).data!!
        assertEquals(2, a.passkeyList.size)
        assertTrue(a.passkeyList[0].synced)
        assertEquals(listOf("mac", "iphone"), a.passkeyList[0].usedOn.map { it.device })
        assertTrue(a.passkeyList[1].usedOn.isEmpty())
        assertEquals("fr", a.locale)
    }

    /** Settings' search matches as the web and the iPhone do (packages/contracts/auth/settings-search.json). */
    @Test fun settings_search_matches_the_shared_cases() {
        assertEquals("passcode", app.ownwing.core.SettingsSearchRules.fold("  Passcôde "))
        val root = System.getProperty("ownwing.contracts") ?: "../../../packages/contracts"
        val cases = kotlinx.serialization.json.Json.parseToJsonElement(java.io.File(root, "auth/settings-search.json").readText())
            .let { it as kotlinx.serialization.json.JsonObject }["cases"] as kotlinx.serialization.json.JsonArray
        assertTrue(cases.isNotEmpty())
        for (c in cases) {
            val o = c as kotlinx.serialization.json.JsonObject
            fun s(k: String) = (o[k] as kotlinx.serialization.json.JsonPrimitive).content
            assertEquals("${s("query")} in ${s("text")}", s("match").toBoolean(), app.ownwing.core.SettingsSearchRules.matches(s("query"), s("text")))
        }
    }

    @Test fun language_match() {
        fun code(tag: String?) = LanguageRules.match(tag)?.code
        assertEquals("pt_BR", code("pt-BR"))
        assertEquals("pt_BR", code("pt"))
        assertEquals("zh_CN", code("zh-Hans-CN"))
        assertEquals("zh_TW", code("zh-Hant"))
        assertEquals("de", code("de-AT"))
        assertEquals("ar", code("ar-u-nu-latn"))
        assertNull(code(""))
        assertNull(code(null))
        assertNull(code("tlh"))
        assertEquals("zh-Hant-TW", LanguageRules.info("zh_TW").tag)
        assertTrue(LanguageRules.info("ar").rightToLeft)
    }

    /** Decision 0024, as the web's and the iPhone's tests: the chosen language or English, never a third; Automatic is the first spoken. */
    @Test fun language_choice() {
        val speaks = { c: String -> c in setOf("fr", "de") }
        fun pick(chosen: String?, vararg asked: String) = LanguageRules.negotiate(chosen, asked.toList(), speaks).code
        assertEquals("fr", pick("fr", "de"))
        assertEquals("de", pick("de-DE"))
        assertEquals("en", pick("ja", "fr"))
        assertEquals("fr", pick(null, "tlh", "ja", "fr-CA"))
        assertEquals("fr", pick("", "fr"))
        assertEquals("en", pick(null, "en-CA", "fr"))
        assertEquals("en", pick(null))
        assertEquals("ja", LanguageRules.unspoken("ja", speaks)?.code)
        assertNull(LanguageRules.unspoken("fr-CA", speaks))
        assertNull(LanguageRules.unspoken("en-GB", speaks))
        assertNull(LanguageRules.unspoken("", speaks))
        assertNull(LanguageRules.unspoken("pt-BR", LanguageRules.speaksTags(listOf("pt-BR"))))
    }

    /** The language list: English, what at least one app has, and the one already chosen; each with who has it. */
    @Test fun language_list() {
        val apps = listOf(app.ownwing.core.LanguageApp("OwnWing", LanguageRules.speaksTags(listOf("fr", "ar"))), app.ownwing.core.LanguageApp("Sample Notes", LanguageRules.speaksTags(listOf("fr"))))
        val list = LanguageRules.coverage(apps, "ja").associateBy { it.language.code }
        assertEquals(setOf("en", "ar", "fr", "ja"), list.keys)
        assertEquals(emptyList<String>(), list.getValue("fr").lacks)
        assertEquals(listOf("Sample Notes"), list.getValue("ar").lacks)
        assertEquals(listOf("OwnWing"), list.getValue("ar").has)
        assertEquals(emptyList<String>(), list.getValue("ja").has)
    }

}
