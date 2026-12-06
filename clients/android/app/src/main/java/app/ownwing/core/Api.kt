package app.ownwing.core

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.io.IOException
import java.util.concurrent.TimeUnit

/** Every model decodes leniently, as on the iPhone: unknown fields are ignored, a missing optional is null. */
val OwnWingJson = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    coerceInputValues = true
    isLenient = true
}

/** Request bodies: defaults are sent (a `false` means something), nulls are left out (the server reads a missing key as "unchanged"). */
val RequestJson = Json {
    explicitNulls = false
    encodeDefaults = true
}

/** What a server call can end in, in words people can read. */
sealed class ApiError(message: String) : Exception(message) {
    /** The server couldn't be reached. */
    class Transport(message: String) : ApiError(message)
    /** 401: signed out (OwnWing ID), or a module's own session ended (reconnect through OwnWing ID). */
    class Unauthorized(message: String) : ApiError(message)
    /** Any other refusal: its status and the server's sentence. */
    class Server(val status: Int, message: String, val body: String? = null) : ApiError(message)
    /** An answer that isn't the shape the contract says. */
    class Decoding(message: String) : ApiError(message)
}

val Throwable.isUnauthorized: Boolean get() = this is ApiError.Unauthorized

object Http {
    val JSON = "application/json".toMediaType()
    val FORM = "application/x-www-form-urlencoded".toMediaType()

    /** One client for the app: short connect timeout, a long read (big folders, previews). */
    val client: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(60, TimeUnit.SECONDS)
            .build()
    }

    /** `base` + `path` (base may carry a path prefix, e.g. an extension under /api). */
    fun join(base: HttpUrl, path: String, query: Map<String, String> = emptyMap()): HttpUrl {
        val b = base.newBuilder()
        val prefix = base.encodedPath.trimEnd('/')
        val (p, q) = path.split('?', limit = 2).let { it[0] to it.getOrNull(1) }
        b.encodedPath(prefix + (if (p.startsWith("/")) p else "/$p"))
        b.encodedQuery(q)
        for ((k, v) in query) b.addQueryParameter(k, v)
        return b.build()
    }

    /** A typed address: https:// added when there's no scheme, a trailing slash dropped. */
    fun parseAddress(typed: String): HttpUrl? {
        val s = typed.trim().trimEnd('/')
        if (s.isEmpty() || s.contains(' ')) return null
        val full = if (s.contains("://")) s else "https://$s"
        val u = full.toHttpUrlOrNull() ?: return null
        return if (u.host.isEmpty()) null else u
    }

    /** The server's own sentence in `{error}` or `{message}`, if it sent one. */
    fun message(body: String?): String? {
        if (body.isNullOrBlank()) return null
        return try {
            val o = OwnWingJson.parseToJsonElement(body) as? JsonObject ?: return null
            (o["error"] ?: o["message"])?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() }
        } catch (_: Exception) {
            null
        }
    }

    fun describe(e: IOException, host: String): String =
        t("android.core.unreachable", "Couldn't reach {host}. Check the address and your connection.", mapOf("host" to host))

    /** Runs a request; network failures become [ApiError.Transport]. */
    fun execute(req: Request, client: OkHttpClient = this.client): Response = try {
        client.newCall(req).execute()
    } catch (e: IOException) {
        throw ApiError.Transport(describe(e, req.url.host))
    }

    fun jsonBody(o: JsonObject) = o.toString().toRequestBody(JSON)
}

/**
 * A module's server: its address and its own credential (a Bearer token from `/api/auth/phone`).
 * The iPhone's `APIClient`, kept small.
 */
class ApiClient(@Volatile var baseUrl: HttpUrl?, private val http: OkHttpClient = Http.client) {
    @Volatile var bearer: String? = null
    /** A module whose session is a cookie (Photos: `photos_session`) names it: [bearer] is then its value, sent as `Cookie`. */
    @Volatile var cookieName: String? = null
    /** Sent with every request that changes something (Files: `X-Files: 1`). */
    var writeHeaders: Map<String, String> = emptyMap()

    fun url(path: String, query: Map<String, String> = emptyMap()): HttpUrl {
        val b = baseUrl ?: throw ApiError.Server(0, t("android.core.not_set_up", "This app isn't set up on your server."))
        return Http.join(b, path, query)
    }

    fun request(method: String, path: String, body: JsonObject? = null, query: Map<String, String> = emptyMap(), headers: Map<String, String> = emptyMap()): Request {
        val r = Request.Builder().url(url(path, query))
        for ((k, v) in authHeaders()) r.header(k, v)
        r.header("Accept", "application/json")
        for ((k, v) in headers) r.header(k, v)
        if (method != "GET") for ((k, v) in writeHeaders) r.header(k, v)
        val b = body?.let { Http.jsonBody(it) } ?: if (method == "GET" || method == "HEAD") null else "{}".toRequestBody(Http.JSON)
        r.method(method, b)
        return r.build()
    }

    /** A call answering JSON: the body text, or an [ApiError] with the server's own sentence. */
    fun call(method: String, path: String, body: JsonObject? = null, query: Map<String, String> = emptyMap()): String =
        Http.execute(request(method, path, body, query), http).use { res -> checked(res) }

    fun bytes(path: String, query: Map<String, String> = emptyMap(), headers: Map<String, String> = emptyMap()): ByteArray =
        Http.execute(request("GET", path, null, query, headers), http).use { res ->
            if (!res.isSuccessful) checked(res)
            res.body?.bytes() ?: ByteArray(0)
        }

    /** The headers that carry this module's session (for a media player or an image request). */
    fun authHeaders(): Map<String, String> = buildMap {
        val b = bearer ?: return@buildMap
        val c = cookieName
        if (c != null) put("Cookie", "$c=$b") else put("Authorization", "Bearer $b")
    }

    /** What a raw call answered: status, body bytes, headers (ETag, search headers, Set-Cookie). */
    class Raw(val status: Int, val body: ByteArray, val headers: okhttp3.Headers)

    /**
     * Any call with any body, answering bytes and headers; non-2xx other than [allow] becomes an
     * [ApiError] (a 401 is [ApiError.Unauthorized]).
     */
    fun raw(
        method: String, path: String, query: Map<String, String> = emptyMap(), headers: Map<String, String> = emptyMap(),
        body: okhttp3.RequestBody? = null, allow: Set<Int> = emptySet(),
    ): Raw {
        val r = Request.Builder().url(url(path, query))
        for ((k, v) in authHeaders()) r.header(k, v)
        for ((k, v) in headers) r.header(k, v)
        if (method != "GET") for ((k, v) in writeHeaders) r.header(k, v)
        r.method(method, body ?: if (method == "GET" || method == "HEAD") null else "{}".toRequestBody(Http.JSON))
        return Http.execute(r.build(), http).use { res ->
            val bytes = res.body?.bytes() ?: ByteArray(0)
            if (!res.isSuccessful && res.code !in allow) {
                val msg = Http.message(String(bytes)) ?: t("android.core.server_answered", "The server answered {status}.", mapOf("status" to res.code))
                throw if (res.code == 401) ApiError.Unauthorized(msg) else ApiError.Server(res.code, msg, String(bytes))
            }
            Raw(res.code, bytes, res.headers)
        }
    }

    /** A call with a raw body (a chunk, an attachment): the answer's text. [headers] ride along (Content-Digest, a step-up token). */
    fun callRaw(method: String, path: String, body: okhttp3.RequestBody?, headers: Map<String, String> = emptyMap(), query: Map<String, String> = emptyMap()): String {
        val r = Request.Builder().url(url(path, query))
        for ((k, v) in authHeaders()) r.header(k, v)
        r.header("Accept", "application/json")
        for ((k, v) in writeHeaders) r.header(k, v)
        for ((k, v) in headers) r.header(k, v)
        r.method(method, body ?: if (method == "GET") null else "".toRequestBody(null))
        return Http.execute(r.build(), http).use { res -> checked(res) }
    }

    /** A GET left open for streaming (downloads, media): the caller closes it. A refusal throws like any call. */
    fun open(path: String, query: Map<String, String> = emptyMap(), headers: Map<String, String> = emptyMap()): Response {
        val res = Http.execute(request("GET", path, null, query, headers), http)
        if (!res.isSuccessful) res.use { checked(it) }
        return res
    }

    inline fun <reified T> get(path: String, query: Map<String, String> = emptyMap()): T = decode(call("GET", path, null, query))
    inline fun <reified T> send(method: String, path: String, body: JsonObject? = null): T = decode(call(method, path, body))
    /** A body encoded from a serializable request type (nulls are left out). */
    inline fun <reified B, reified T> post(method: String, path: String, body: B): T =
        decode(call(method, path, RequestJson.encodeToJsonElement(body) as JsonObject))

    private fun checked(res: Response): String {
        val text = res.body?.string() ?: ""
        if (res.isSuccessful) return text
        val msg = Http.message(text) ?: t("android.core.server_answered", "The server answered {status}.", mapOf("status" to res.code))
        throw if (res.code == 401) ApiError.Unauthorized(msg) else ApiError.Server(res.code, msg, text)
    }

    companion object {
        inline fun <reified T> decode(text: String): T = try {
            OwnWingJson.decodeFromString<T>(text)
        } catch (e: kotlinx.serialization.SerializationException) {
            throw ApiError.Decoding(e.message ?: "unexpected answer")
        } catch (e: IllegalArgumentException) {
            throw ApiError.Decoding(e.message ?: "unexpected answer")
        }
    }
}
