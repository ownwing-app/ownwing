package app.ownwing.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.FormBody
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request

/**
 * OwnWing ID (packages/contracts/auth/README.md § The iPhone, which the Android app follows as client
 * `ownwing-android`): sign in once with the native flow (username, passcode, the two-step code) and
 * PKCE; keep the **rotating refresh token** in the keystore (a new one at every use, one refresh at a
 * time) and the access token in memory; for each module, trade it for a five-minute OwnWing token
 * (token exchange) and that for the module's own credential at its `/api/auth/phone`.
 */
class OwnWingID(
    @Volatile var baseUrl: HttpUrl,
    private val store: CredentialStore,
    private val http: OkHttpClient = Http.client,
    private val now: () -> Long = System::currentTimeMillis,
) {
    private var access: Pair<String, Long>? = null

    /** This person turned on two-step codes (or the code was wrong): ask for it, then sign in again with it. */
    class CodeRequired(message: String) : Exception(message)

    /** The in-memory access token is dropped (another account's refresh token is now the stored one). */
    fun forgetAccess() { access = null }

    val isSignedIn: Boolean get() = refreshToken != null
    private val refreshToken: String? get() = store.load(CREDENTIAL)?.takeIf { it.startsWith("hrt_") }

    // --- transport ---

    private sealed class TokenFailure : Exception() {
        class OAuth(val e: OAuthError, val status: Int) : TokenFailure()
        class NotOAuth(val status: Int) : TokenFailure()
    }

    /** `POST /oauth/token` (form), as the Android app (a public client). */
    private suspend fun oauth(params: Map<String, String>): TokenResponse = withContext(Dispatchers.IO) {
        val form = FormBody.Builder()
        for ((k, v) in params + ("client_id" to CLIENT_ID)) form.add(k, v)
        val req = Request.Builder().url(Http.join(baseUrl, "/oauth/token")).post(form.build()).build()
        Http.execute(req, http).use { res ->
            val text = res.body?.string() ?: ""
            if (res.code == 200) {
                runCatching { OwnWingJson.decodeFromString<TokenResponse>(text) }.getOrNull()?.let { return@withContext it }
            }
            val e = runCatching { OwnWingJson.decodeFromString<OAuthError>(text) }.getOrNull()
            throw if (e != null) TokenFailure.OAuth(e, res.code) else TokenFailure.NotOAuth(res.code)
        }
    }

    private fun answered(status: Int) = t("android.core.id_answered", "OwnWing ID answered {status}.", mapOf("status" to status))

    private fun keep(t: TokenResponse) {
        // the new refresh token first, so a crash right after can't strand the phone with a spent one
        t.refreshToken?.let { store.save(CREDENTIAL, it) }
        access = t.accessToken to now() + t.expiresIn * 1000L
    }

    private fun signedOut(): ApiError {
        store.save(CREDENTIAL, null)
        access = null
        return ApiError.Unauthorized(t("android.core.signed_out_phone", "This phone was signed out of OwnWing ID. Sign in again."))
    }

    /** A live access token, refreshed when it's gone or nearly so. */
    suspend fun bearer(): String {
        if (refreshToken == null) throw ApiError.Unauthorized(t("android.core.sign_in", "Sign in to OwnWing."))
        access?.let { (tok, until) -> if (until > now() + 30_000) return tok }
        return refresh()
    }

    /**
     * A new access token and refresh token, one at a time: two refreshes with the same token would
     * look like a copied token to OwnWing ID and end the session. One that waited reuses the result.
     */
    suspend fun refresh(): String {
        val seen = access
        return refreshing.withLock {
            access?.let { a -> if (a !== seen && a.second > now() + 30_000) return@withLock a.first }
            rotate()
        }
    }

    private suspend fun rotate(): String {
        val rt = refreshToken ?: throw ApiError.Unauthorized(t("android.core.sign_in", "Sign in to OwnWing."))
        try {
            val tok = oauth(mapOf("grant_type" to "refresh_token", "refresh_token" to rt))
            keep(tok)
            return tok.accessToken
        } catch (f: TokenFailure.OAuth) {
            if (f.e.error == "invalid_grant" || f.e.error == "invalid_client") throw signedOut()
            throw ApiError.Server(f.status, f.e.errorDescription ?: f.e.error)
        } catch (f: TokenFailure.NotOAuth) {
            throw ApiError.Server(f.status, answered(f.status))
        }
    }

    /** One sign-in flow request (`/api/flows/<slug>`). */
    internal suspend fun flow(slug: String, body: JsonObject): FlowChallenge = withContext(Dispatchers.IO) {
        val req = Request.Builder().url(Http.join(baseUrl, "/api/flows/$slug")).post(Http.jsonBody(body)).build()
        Http.execute(req, http).use { res ->
            val text = res.body?.string() ?: ""
            val env = runCatching { OwnWingJson.decodeFromString<Envelope<FlowChallenge>>(text) }.getOrNull()
            if (env?.ok == true && env.data != null) return@withContext env.data
            val msg = env?.error ?: Http.message(text) ?: answered(res.code)
            if (res.code == 401 && env?.mfa == "totp") throw CodeRequired(msg)
            throw if (res.code == 401) ApiError.Unauthorized(msg) else ApiError.Server(res.code, msg)
        }
    }

    // --- signing in and out ---

    /**
     * Once per phone: the native flow (username, passcode, and the two-step code for someone who has
     * it: without [totp] they get [CodeRequired]), then the code for tokens with PKCE.
     */
    suspend fun signIn(username: String, passcode: String, deviceName: String, totp: String? = null) {
        val u = username.trim().lowercase()
        if (u.isEmpty()) throw ApiError.Server(400, t("android.core.enter_username", "Enter your username."))
        val pkce = Pkce()
        val first = flow("native", buildJsonObject {
            put("clientId", CLIENT_ID)
            put("redirectUri", REDIRECT_URI)
            put("codeChallenge", pkce.challenge)
            put("codeChallengeMethod", "S256")
            put("deviceName", deviceName)
            put("deviceKind", DEVICE_KIND)
        })
        var c = flow("native", buildJsonObject { put("id", first.id); put("stage", "identification"); put("username", u) })
        c = flow("native", buildJsonObject { put("id", c.id); put("stage", "passcode"); put("passcode", passcode) })
        if (c.stage == "totp") {
            val code = totp?.filterNot { it.isWhitespace() }
            if (code.isNullOrEmpty()) throw CodeRequired(t("android.core.enter_totp", "Enter the 6-digit code from your authenticator app."))
            c = flow("native", buildJsonObject { put("id", c.id); put("stage", "totp"); put("code", code) })
        }
        val code = c.code
        if (c.stage != "done" || code == null) throw ApiError.Decoding("the sign-in didn't finish (${c.stage})")
        try {
            val tok = oauth(mapOf("grant_type" to "authorization_code", "code" to code, "redirect_uri" to REDIRECT_URI, "code_verifier" to pkce.verifier))
            if (tok.refreshToken == null) throw ApiError.Decoding("no refresh token")
            keep(tok)
        } catch (f: TokenFailure.OAuth) {
            throw ApiError.Server(f.status, f.e.errorDescription ?: f.e.error)
        } catch (f: TokenFailure.NotOAuth) {
            throw ApiError.Server(f.status, answered(f.status))
        }
    }

    /**
     * A five-minute OwnWing token for one app (`audience` = its client id), as the modules'
     * `/api/auth/phone` expects. An access token OwnWing ID forgot (a restart) is refreshed once.
     */
    suspend fun token(audience: String): String {
        suspend fun exchange(a: String) = oauth(mapOf(
            "grant_type" to EXCHANGE,
            "subject_token" to a,
            "subject_token_type" to "urn:ietf:params:oauth:token-type:access_token",
            "audience" to audience,
        )).accessToken
        try {
            return try {
                exchange(bearer())
            } catch (f: TokenFailure.OAuth) {
                if (f.e.error != "invalid_grant") throw f
                exchange(refresh())
            }
        } catch (f: TokenFailure.OAuth) {
            if (f.e.error == "invalid_grant") throw signedOut()
            if (f.status == 403) throw ApiError.Server(403, f.e.errorDescription ?: t("android.core.no_access", "You don't have this app. Ask your OwnWing admin."))
            throw ApiError.Server(f.status, f.e.errorDescription ?: f.e.error)
        } catch (f: TokenFailure.NotOAuth) {
            throw ApiError.Server(f.status, answered(f.status))
        }
    }

    /** Gives the refresh token back: this device's session at OwnWing ID ends. Never fails. */
    suspend fun signOut() {
        val rt = refreshToken
        store.save(CREDENTIAL, null)
        access = null
        if (rt == null) return
        withContext(Dispatchers.IO) {
            val form = FormBody.Builder().add("client_id", CLIENT_ID).add("token", rt).add("token_type_hint", "refresh_token").build()
            runCatching { http.newCall(Request.Builder().url(Http.join(baseUrl, "/oauth/revoke")).post(form).build()).execute().close() }
        }
    }

    // --- its own API, as this device (Bearer access token) ---

    internal suspend fun call(method: String, path: String, body: JsonObject? = null, headers: Map<String, String> = emptyMap()): String {
        suspend fun once(token: String): Pair<Int, String> = withContext(Dispatchers.IO) {
            val b = Request.Builder().url(Http.join(baseUrl, path)).header("Authorization", "Bearer $token").header("Accept", "application/json")
            for ((k, v) in headers) b.header(k, v)
            if (method == "GET") b.get() else b.method(method, Http.jsonBody(body ?: JsonObject(emptyMap())))
            Http.execute(b.build(), http).use { it.code to (it.body?.string() ?: "") }
        }
        var (status, text) = once(bearer())
        if (status == 401) {
            // the access token died early (OwnWing ID restarted): refresh once
            val r = once(refresh()); status = r.first; text = r.second
        }
        if (status in 200..299) return text
        val msg = Http.message(text) ?: answered(status)
        if (status == 403 && text.replace(" ", "").contains("\"reauth\":true")) throw Reauth(msg)
        throw if (status == 401) ApiError.Unauthorized(msg) else ApiError.Server(status, msg)
    }

    /** Bytes OwnWing ID serves as this device (Home's thumbnails), with the same one refresh on a 401. */
    internal suspend fun bytes(path: String): ByteArray {
        suspend fun once(token: String): Pair<Int, ByteArray> = withContext(Dispatchers.IO) {
            val req = Request.Builder().url(Http.join(baseUrl, path)).header("Authorization", "Bearer $token").get().build()
            Http.execute(req, http).use { it.code to (it.body?.bytes() ?: ByteArray(0)) }
        }
        var (status, raw) = once(bearer())
        if (status == 401) { val r = once(refresh()); status = r.first; raw = r.second }
        if (status in 200..299) return raw
        throw if (status == 401) ApiError.Unauthorized(answered(status)) else ApiError.Server(status, answered(status))
    }

    /** A change that needs a fresh check (403 `{reauth:true}`): [StepUp] gets a token and the call is repeated. */
    class Reauth(message: String) : Exception(message)

    internal inline fun <reified T> data(text: String): T {
        val env = ApiClient.decode<Envelope<T>>(text)
        return env.data ?: throw ApiError.Decoding(env.error ?: "no data")
    }

    /** Who is signed in, their apps and devices (`packages/contracts/auth/account.json`). */
    suspend fun account(): Account = data(call("GET", "/api/account"))

    /** Every app this person may open, at its public address (`packages/contracts/auth/apps.json`). */
    suspend fun apps(): List<AppEntry> = data<AppList>(call("GET", "/api/apps")).apps

    suspend fun prefs(): Prefs = data(call("GET", "/api/prefs"))

    /** Light or dark for every app; OwnWing ID tells the web apps too. */
    suspend fun setTheme(theme: String) { call("PUT", "/api/prefs", buildJsonObject { put("theme", JsonPrimitive(theme)) }) }

    companion object {
        /** One refresh at a time in the whole process: the app and the backup worker share the rotating token. */
        private val refreshing = Mutex()
        const val CREDENTIAL = "ownwingid"
        const val CLIENT_ID = "ownwing-android"
        /** Where the codes are bound; never opened (the code comes from the native flow). */
        const val REDIRECT_URI = "ownwing://auth/callback"
        const val DEVICE_KIND = "android"
        const val EXCHANGE = "urn:ietf:params:oauth:grant-type:token-exchange"

        /**
         * The first launch: is [url] an OwnWing ID? Its discovery has to answer and offer the token
         * exchange. Nothing is sent besides the GET.
         */
        suspend fun check(url: HttpUrl, http: OkHttpClient = Http.client) = withContext(Dispatchers.IO) {
            val req = Request.Builder().url(Http.join(url, "/.well-known/openid-configuration")).build()
            val ok = Http.execute(req, http).use { res ->
                res.code == 200 && runCatching { OwnWingJson.decodeFromString<OidcConfiguration>(res.body?.string() ?: "") }.getOrNull()?.isOwnWingID == true
            }
            if (!ok) throw ApiError.Server(0, t("android.core.not_ownwing_id", "{host} doesn't look like an OwnWing ID. Use the address you sign in at in a browser, like id.example.com.", mapOf("host" to url.host)))
        }
    }
}
