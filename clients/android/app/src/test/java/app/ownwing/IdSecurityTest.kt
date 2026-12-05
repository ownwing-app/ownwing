package app.ownwing

import app.ownwing.app.Accounts
import app.ownwing.app.AppModel
import app.ownwing.app.SavedAccount
import app.ownwing.core.AgentList
import app.ownwing.core.AppPasswordCreated
import app.ownwing.core.AppPasswordList
import app.ownwing.core.Envelope
import app.ownwing.core.FlowChallenge
import app.ownwing.core.GroupList
import app.ownwing.core.MemoryStore
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import app.ownwing.core.PeopleList
import app.ownwing.core.PersonStorage
import app.ownwing.core.SearchHits
import app.ownwing.core.TotpBegin
import app.ownwing.core.appPasswords
import app.ownwing.core.stepUp
import app.ownwing.security.StepUpKey
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.util.Base64

/** OwnWing ID's account and admin shapes (packages/contracts/auth, packages/contracts/workspace), step-up and accounts on a shared phone. */
class IdSecurityTest {
    private fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path).readText()
    private fun obj(path: String): JsonObject = OwnWingJson.parseToJsonElement(fixture(path)).jsonObject

    @Test fun app_passwords_list_created() {
        val f = obj("auth/app-passwords.json")
        val list = OwnWingJson.decodeFromJsonElement(Envelope.serializer(AppPasswordList.serializer()), f.getValue("list")).data!!
        assertEquals(2, list.passwords.size)
        assertEquals("write", list.passwords[0].apps["calendar"])
        assertNull(list.passwords[0].lastUsedAt)
        assertEquals("192.0.2.7", list.passwords[1].lastAddress)
        val c = OwnWingJson.decodeFromJsonElement(Envelope.serializer(AppPasswordCreated.serializer()), f.getValue("created")).data!!
        assertEquals("m4kb-2c8k-g6y5-fcur", c.password)
        assertEquals("read", c.appPassword.apps["reminders"])
    }

    @Test fun agents_list() {
        val f = obj("auth/agents.json")
        val l = OwnWingJson.decodeFromJsonElement(Envelope.serializer(AgentList.serializer()), f.getValue("list")).data!!
        val a = l.agents.first()
        assertEquals("Claude Code", a.name)
        assertTrue(a.admin && a.loopback)
        assertEquals("write", a.apps["photos"])
        assertEquals("create_album", a.lastAction!!.tool)
        assertTrue(l.canAdmin)
        assertEquals(listOf("photos", "sample-notes"), l.apps.map { it.id })
    }

    @Test fun totp_storage_people_groups() {
        val t = obj("auth/totp.json")
        assertTrue(OwnWingJson.decodeFromJsonElement(Envelope.serializer(TotpBegin.serializer()), t.getValue("begin")).data!!.uri.startsWith("otpauth://totp/"))
        val s = OwnWingJson.decodeFromString(Envelope.serializer(PersonStorage.serializer()), fixture("auth/storage.json")).data!!
        assertEquals(1000, s.total)
        assertEquals(10737418240, s.quotaBytes)
        assertEquals("Photos", s.apps.single().name)
        val people = OwnWingJson.decodeFromString(Envelope.serializer(PeopleList.serializer()), fixture("auth/people.json")).data!!.people
        assertEquals(3, people.size)
        assertTrue(people[0].owner)
        assertEquals("invited", people[1].status)
        assertEquals(listOf("g_family01"), people[1].groups)
        assertEquals("child", people[2].kind)
        val g = OwnWingJson.decodeFromString(Envelope.serializer(GroupList.serializer()), fixture("auth/groups.json")).data!!.groups.single()
        assertEquals("Family", g.name)
        assertEquals(1, g.members.size)
    }

    @Test fun search_and_today() {
        val hits = OwnWingJson.decodeFromString<SearchHits>(fixture("photos/search-hits.json"))
        assertTrue(hits.items.isNotEmpty())
        val files = OwnWingJson.decodeFromString<SearchHits>(fixture("files/search-hits.json"))
        assertTrue(files.items.all { it.title.isNotEmpty() })
        val today = OwnWingJson.decodeFromString<app.ownwing.calendar.TodayFeed>(fixture("workspace/today.json"))
        assertEquals("calendar", today.app)
        assertTrue(today.items[0].isAllDay)
        assertNotNull(today.items[1].time)
        assertEquals(1796126400000.0, today.items[2].time)
    }

    @Test fun stepup_challenge_stages() {
        val f = obj("auth/stepup.json")
        fun stage(k: String) = OwnWingJson.decodeFromJsonElement(Envelope.serializer(FlowChallenge.serializer()), f.getValue(k)).data!!
        assertEquals("ownwing-stepup:v1\nI8tWXJDDmhzBaIc5oEHGuA20zIYa7fK4UkFsz1VCfNg\na7dfKmTu\nsample-notes", stage("bio").message)
        assertEquals("passcode", stage("passcode").stage)
        assertEquals("bio", stage("done").acr)
        assertTrue(stage("done").token!!.startsWith("eyJ"))
    }

    @Test fun x963_is_the_uncompressed_point() {
        val kp = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val raw = StepUpKey.x963(kp.public as ECPublicKey)
        assertEquals(65, raw.size)
        assertEquals(4, raw[0].toInt())
    }

    /** A fake OwnWing ID: a bio step-up that verifies the phone's signature, and a change that wants a fresh check. */
    @Test fun the_phone_signs_the_challenge_and_a_change_says_reauth() = runBlocking {
        val kp = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val server = MockWebServer()
        var verified = false
        var sawHeader: String? = null
        val message = "ownwing-stepup:v1\nch\nd_1\nphotos"
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val body = request.body.readUtf8()
                fun json(s: String, code: Int = 200) = MockResponse().setResponseCode(code).setHeader("Content-Type", "application/json").setBody(s)
                return when (request.path) {
                    "/oauth/token" -> json("""{"access_token":"hat_1","token_type":"Bearer","expires_in":600,"refresh_token":"hrt_2"}""")
                    "/api/flows/stepup" -> if (!body.contains("signature")) {
                        json("""{"ok":true,"data":{"id":"s1","flow":"stepup","stage":"bio","challenge":"ch","message":${kotlinx.serialization.json.JsonPrimitive(message)},"audience":"photos"}}""")
                    } else {
                        val sig = Base64.getUrlDecoder().decode(Regex("\"signature\":\"([^\"]+)\"").find(body)!!.groupValues[1])
                        verified = Signature.getInstance("SHA256withECDSA").apply { initVerify(kp.public); update(message.toByteArray()) }.verify(sig)
                        json("""{"ok":true,"data":{"id":"s1","flow":"stepup","stage":"done","token":"tok.en","acr":"bio","audience":"photos"}}""")
                    }
                    "/api/account/app-passwords" -> {
                        sawHeader = request.getHeader("X-OwnWing-Step-Up")
                        if (sawHeader == null) json("""{"ok":false,"error":"Confirm it's you first.","reauth":true}""", 403)
                        else json("""{"ok":true,"data":{"passwords":[],"apps":["calendar"],"username":"sam"}}""")
                    }
                    else -> json("{}", 404)
                }
            }
        }
        server.start()
        val store = MemoryStore().also { it.save(OwnWingID.CREDENTIAL, "hrt_1") }
        val id = OwnWingID(server.url("/"), store)
        val token = id.stepUp("photos") { msg -> Signature.getInstance("SHA256withECDSA").apply { initSign(kp.private); update(msg) }.sign() }
        assertEquals("tok.en", token)
        assertTrue(verified)
        try {
            id.appPasswords()
            org.junit.Assert.fail("expected reauth")
        } catch (e: OwnWingID.Reauth) {
            assertNull(sawHeader)
        }
        server.shutdown()
    }

    /**
     * The Vault and locked notes end to end, short of the fingerprint dialog: a module asks the app's
     * step-up coordinator, the host signs OwnWing ID's challenge with the phone's key, and the token
     * it gets opens Files' Vault and Notes' locked notes (`X-OwnWing-Step-Up`).
     */
    @Test fun the_vault_and_locked_notes_open_with_the_phones_step_up() = runBlocking {
        val kp = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val server = MockWebServer()
        val opened = mutableListOf<String>()
        var pending: String? = null
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val body = request.body.readUtf8()
                fun json(s: String, code: Int = 200) = MockResponse().setResponseCode(code).setHeader("Content-Type", "application/json").setBody(s)
                // the flow's first call names the audience; the signed answer only its id
                Regex("\"audience\":\"([^\"]+)\"").find(body)?.groupValues?.get(1)?.let { pending = it }
                val audience = pending
                return when (request.path) {
                    "/oauth/token" -> json("""{"access_token":"hat_1","token_type":"Bearer","expires_in":600,"refresh_token":"hrt_2"}""")
                    "/api/flows/stepup" -> if (!body.contains("signature")) {
                        json("""{"ok":true,"data":{"id":"s1","flow":"stepup","stage":"bio","challenge":"ch","message":"ownwing-stepup:v1\nch\nd_1\n$audience","audience":"$audience"}}""")
                    } else {
                        json("""{"ok":true,"data":{"id":"s1","flow":"stepup","stage":"done","token":"tok.$audience","acr":"bio","audience":"$audience"}}""")
                    }
                    "/api/vault/unlock" -> if (request.getHeader("X-OwnWing-Step-Up") == "tok.files") { opened += "files"; json("""{"open":true,"until":1}""") } else json("""{"error":"Confirm it's you first."}""", 403)
                    "/api/unlock" -> if (request.getHeader("X-OwnWing-Step-Up") == "tok.notes") { opened += "notes"; json("""{"ok":true,"until":1}""") } else json("""{"error":"Confirm it's you first."}""", 403)
                    else -> json("{}", 404)
                }
            }
        }
        server.start()
        val id = OwnWingID(server.url("/"), MemoryStore().also { it.save(OwnWingID.CREDENTIAL, "hrt_1") })
        val coordinator = app.ownwing.security.StepUpCoordinator()
        // what StepUpHost does on screen, with a software key for the keystore's
        val host = launch {
            repeat(2) {
                while (coordinator.request == null) kotlinx.coroutines.yield()
                val req = coordinator.request!!
                req.result.complete(id.stepUp(req.audience) { msg -> Signature.getInstance("SHA256withECDSA").apply { initSign(kp.private); update(msg) }.sign() })
                while (coordinator.request === req) kotlinx.coroutines.yield()
            }
        }
        val vault = app.ownwing.files.FilesAPI(app.ownwing.core.ApiClient(server.url("/"))).unlockVault(coordinator.token("files", "Open your Vault"))
        assertTrue(vault.open)
        app.ownwing.notes.NotesAPI(app.ownwing.core.ApiClient(server.url("/"))).unlock(coordinator.token("notes", "Open your locked notes"))
        host.join()
        assertEquals(listOf("files", "notes"), opened)
        server.shutdown()
    }

    @Test fun accounts_park_and_restore_each_persons_keys() {
        val store = MemoryStore()
        val accounts = Accounts(store, store)
        store.save(OwnWingID.CREDENTIAL, "hrt_alice")
        store.set(AppModel.PERSON, "{alice}")
        accounts.remember(SavedAccount("alice", "Alice"))
        accounts.park("alice")
        assertNull(store.load(OwnWingID.CREDENTIAL))
        store.save(OwnWingID.CREDENTIAL, "hrt_bob")
        accounts.remember(SavedAccount("bob", "Bob"))
        accounts.park("bob")
        accounts.restore("alice")
        assertEquals("hrt_alice", store.load(OwnWingID.CREDENTIAL))
        assertEquals("{alice}", store.string(AppModel.PERSON))
        assertEquals(listOf("alice", "bob"), accounts.list.map { it.username })
        accounts.forget("bob")
        assertEquals(listOf("alice"), accounts.list.map { it.username })
        assertNull(store.load("acct.bob.ownwingid"))
    }
}
