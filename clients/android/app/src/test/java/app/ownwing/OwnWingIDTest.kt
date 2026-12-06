package app.ownwing

import app.ownwing.core.ApiError
import app.ownwing.core.MemoryStore
import app.ownwing.core.OwnWingID
import app.ownwing.core.Pkce
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.net.URLDecoder
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger

/** The Android client against a fake OwnWing ID that answers as packages/contracts/auth/README.md says. */
class OwnWingIDTest {
    private val server = MockWebServer()
    private val store = MemoryStore()
    private val requests = CopyOnWriteArrayList<Pair<String, String>>()
    private val refreshes = AtomicInteger()
    private var totp = false
    private var exchangeFailsOnce = false

    private fun form(body: String) = body.split('&').associate { kv -> kv.split('=', limit = 2).let { URLDecoder.decode(it[0], "UTF-8") to URLDecoder.decode(it.getOrElse(1) { "" }, "UTF-8") } }

    private fun json(s: String, code: Int = 200) = MockResponse().setResponseCode(code).setHeader("Content-Type", "application/json").setBody(s)

    @Before fun start() {
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val body = request.body.readUtf8()
                requests += request.path!! to body
                return when (request.path) {
                    "/api/flows/native" -> when {
                        body.contains("\"clientId\"") -> {
                            assertTrue(body.contains("\"clientId\":\"ownwing-android\""))
                            assertTrue(body.contains("\"deviceKind\":\"android\""))
                            json("""{"ok":true,"data":{"id":"f1","flow":"native","stage":"identification","passkey":false}}""")
                        }
                        body.contains("identification") -> json("""{"ok":true,"data":{"id":"f1","flow":"native","stage":"passcode","username":"sam"}}""")
                        body.contains("\"passcode\":\"wrong\"") -> json("""{"ok":false,"error":"That passcode is not right."}""", 401)
                        body.contains("\"stage\":\"passcode\"") && totp -> json("""{"ok":true,"data":{"id":"f1","flow":"native","stage":"totp"}}""")
                        body.contains("\"code\":\"000000\"") -> json("""{"ok":false,"error":"That code is not right.","mfa":"totp"}""", 401)
                        else -> json("""{"ok":true,"data":{"id":"f1","flow":"native","stage":"done","code":"hac_1","redirectUri":"ownwing://auth/callback"}}""")
                    }
                    "/oauth/token" -> {
                        val f = form(body)
                        assertEquals("ownwing-android", f["client_id"])
                        when (f["grant_type"]) {
                            "authorization_code" -> {
                                assertEquals("ownwing://auth/callback", f["redirect_uri"])
                                assertEquals(43, f["code_verifier"]!!.length)
                                json("""{"access_token":"hat_1","token_type":"Bearer","expires_in":600,"refresh_token":"hrt_f_1"}""")
                            }
                            "refresh_token" -> {
                                val n = refreshes.incrementAndGet()
                                if (f["refresh_token"] == "hrt_dead") json("""{"error":"invalid_grant","error_description":"Signed out."}""", 400)
                                else json("""{"access_token":"hat_r$n","token_type":"Bearer","expires_in":600,"refresh_token":"hrt_f_r$n"}""")
                            }
                            OwnWingID.EXCHANGE -> {
                                if (exchangeFailsOnce) {
                                    exchangeFailsOnce = false
                                    json("""{"error":"invalid_grant","error_description":"Unknown or expired access token."}""", 400)
                                } else if (f["audience"] == "nope") json("""{"error":"access_denied","error_description":"You don't have this app."}""", 403)
                                else json("""{"access_token":"jwt.for.${f["audience"]}","issued_token_type":"urn:ietf:params:oauth:token-type:jwt","token_type":"N_A","expires_in":300}""")
                            }
                            else -> json("""{"error":"unsupported_grant_type"}""", 400)
                        }
                    }
                    "/oauth/revoke" -> json("{}")
                    "/api/account" -> json(java.io.File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "auth/account.json").readText())
                    else -> MockResponse().setResponseCode(404)
                }
            }
        }
        server.start()
    }

    @After fun stop() = server.shutdown()

    private fun client(now: () -> Long = System::currentTimeMillis) = OwnWingID(server.url("/"), store, now = now)

    @Test fun signs_in_with_the_native_flow_and_pkce() = runBlocking {
        val id = client()
        id.signIn("  Sam ", "blue-kite-42", "Pixel 9")
        assertTrue(id.isSignedIn)
        assertEquals("hrt_f_1", store.load(OwnWingID.CREDENTIAL))
        assertTrue(requests.any { it.second.contains("\"username\":\"sam\"") })
        assertEquals("hat_1", id.bearer())
    }

    @Test fun asks_for_the_two_step_code() = runBlocking {
        totp = true
        val id = client()
        try { id.signIn("sam", "blue-kite-42", "Pixel"); fail() } catch (_: OwnWingID.CodeRequired) {}
        try { id.signIn("sam", "blue-kite-42", "Pixel", totp = "000000"); fail() } catch (e: OwnWingID.CodeRequired) { assertEquals("That code is not right.", e.message) }
        id.signIn("sam", "blue-kite-42", "Pixel", totp = "123 456")
        assertTrue(requests.any { it.second.contains("\"code\":\"123456\"") })
    }

    @Test fun a_wrong_passcode_is_refused_and_nothing_kept() = runBlocking {
        val id = client()
        try { id.signIn("sam", "wrong", "Pixel"); fail() } catch (e: ApiError.Unauthorized) { assertEquals("That passcode is not right.", e.message) }
        assertFalse(id.isSignedIn)
    }

    @Test fun one_refresh_at_a_time_and_the_new_token_kept() = runBlocking {
        var clock = 0L
        val id = client { clock }
        id.signIn("sam", "p", "Pixel")
        clock += 600_000 // the access token ran out
        val tokens = (1..5).map { async { id.bearer() } }.awaitAll()
        assertEquals(1, refreshes.get())
        assertEquals(setOf("hat_r1"), tokens.toSet())
        assertEquals("hrt_f_r1", store.load(OwnWingID.CREDENTIAL))
    }

    @Test fun a_refused_refresh_signs_the_phone_out() = runBlocking {
        store.save(OwnWingID.CREDENTIAL, "hrt_dead")
        val id = client()
        try { id.bearer(); fail() } catch (e: ApiError.Unauthorized) {}
        assertNull(store.load(OwnWingID.CREDENTIAL))
        assertFalse(id.isSignedIn)
    }

    @Test fun a_module_token_by_exchange_retried_after_a_refresh() = runBlocking {
        val id = client()
        id.signIn("sam", "p", "Pixel")
        assertEquals("jwt.for.files", id.token("files"))
        exchangeFailsOnce = true
        assertEquals("jwt.for.files", id.token("files"))
        assertEquals(1, refreshes.get())
        try { id.token("nope"); fail() } catch (e: ApiError.Server) { assertEquals(403, e.status) }
    }

    @Test fun the_account_and_signing_out() = runBlocking {
        val id = client()
        id.signIn("sam", "p", "Pixel")
        assertEquals("sam", id.account().user!!.username)
        id.signOut()
        assertFalse(id.isSignedIn)
        val revoke = requests.last { it.first == "/oauth/revoke" }.second
        assertTrue(revoke.contains("token=hrt_f_1") && revoke.contains("client_id=ownwing-android"))
    }

    @Test fun pkce_matches_rfc_7636() {
        assertEquals("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM", Pkce.challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"))
        assertEquals(43, Pkce().verifier.length)
    }
}
