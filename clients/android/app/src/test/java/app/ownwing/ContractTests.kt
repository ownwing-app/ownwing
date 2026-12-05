package app.ownwing

import app.ownwing.core.Account
import app.ownwing.core.AdaptiveUi
import app.ownwing.core.AppEntry
import app.ownwing.core.AppList
import app.ownwing.core.Envelope
import app.ownwing.core.FlowChallenge
import app.ownwing.core.OAuthError
import app.ownwing.core.OidcConfiguration
import app.ownwing.core.OwnWingJson
import app.ownwing.core.TokenResponse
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
        assertEquals(listOf(null, AdaptiveUi("/api/ui/home", "/api/ui/accessory")), apps.map { it.ui })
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
}
