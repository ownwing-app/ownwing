package app.ownwing.adaptive.net

import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.core.Http
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okio.buffer
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

class TransportResponse(val status: Int, val body: String, val headers: Map<String, String> = emptyMap())

/** The extension can't be reached (no connection, a timeout): the screen falls back to the cache. */
class NotReachable(message: String) : IOException(message)

/** The extension refused the session twice: the person has to sign in again (OwnWing's signed-out screen). */
class SignedOut(message: String) : IOException(message)

/** A source's answer is beyond 4 MiB. */
class TooLarge : IOException("too large")

/** What a screen's server calls go through; [HttpTransport] on the phone, a fake in the tests. */
interface Transport {
    suspend fun get(path: String): TransportResponse
    suspend fun send(method: String, path: String, body: Any?, multipart: Boolean, headers: Map<String, String>, onProgress: ((Double) -> Unit)? = null): TransportResponse
    /** A `download` action (README § 4.5): the answer streamed into [dest], at most [maxBytes] of it (200 MiB); [onProgress] 0 to 1 when the length is known. A non-2xx answer keeps its body in [DownloadAnswer.error], not in [dest]. */
    suspend fun download(method: String, path: String, body: Any?, headers: Map<String, String>, dest: java.io.File, maxBytes: Long, onProgress: ((Double) -> Unit)? = null): DownloadAnswer
    /** Server-Sent Events: each event's name. Completes when the stream ends; the caller reopens it. */
    fun events(path: String): Flow<String>
    /** Bytes of an image on the extension (with the session). */
    suspend fun bytes(path: String): ByteArray
    /** A file of the extension (a `document` block's `src`, README § 4.8; from revision 3 a request with a [method], a [body] and [headers] such as a step-up): the type the server gave and at most [maxBytes] of it; [FileAnswer.tooLarge] when it is bigger. Never follows a redirect to another host. */
    suspend fun file(path: String, accept: String, maxBytes: Long, method: String = "GET", body: Any? = null, headers: Map<String, String> = emptyMap()): FileAnswer
    /** Where a player reads a `media` address: a path on the extension (with the session) or an `https://` address; null: not playable. */
    fun media(src: String): MediaSource? = if (src.startsWith("https://")) MediaSource(src, emptyMap()) else null
}

/** What a download came to: the status, the type, the name the server gave (`Content-Disposition`), the error's body for a non-2xx answer. */
class DownloadAnswer(val status: Int, val contentType: String, val filename: String?, val error: String = "", val tooLarge: Boolean = false) {
    val ok: Boolean get() = status in 200..299 && !tooLarge
}

class FileAnswer(val status: Int, val contentType: String, val body: ByteArray, val tooLarge: Boolean = false)

/** An address a media player opens, with the headers it must send. */
class MediaSource(val url: String, val headers: Map<String, String>)

object Paths {
    /** A path is always on the extension's own address (README § 1.4): it starts with one `/`, never names a host. */
    fun valid(path: String): Boolean = path.startsWith("/") && !path.startsWith("//") && !path.contains("://") && !path.contains('\\') && path.none { it.code < 0x20 }
}

/**
 * The extension's own server: every request carries the person's language, time zone, `X-OwnWing-UI`
 * and the platform (README § 1.3) and the session as a Bearer. A 401 asks [renew] for a new session
 * and repeats once; the next 401 is [SignedOut].
 */
class HttpTransport(
    private val base: HttpUrl,
    private val session: () -> String?,
    private val renew: suspend () -> String,
    private val language: () -> String,
    private val timeZone: () -> String,
    private val client: OkHttpClient = Http.client,
) : Transport {
    private fun request(method: String, path: String, body: RequestBody?, extra: Map<String, String> = emptyMap(), accept: String = "application/vnd.ownwing.ui+json, application/json"): Request {
        require(Paths.valid(path)) { "not a path on the extension: $path" }
        val b = Request.Builder().url(Http.join(base, path)).header("Accept", accept)
            .header("Accept-Language", language()).header("X-OwnWing-Time-Zone", timeZone())
            .header("X-OwnWing-UI", "1").header("X-OwnWing-Platform", "android")
        session()?.let { b.header("Authorization", "Bearer $it") }
        for ((k, v) in extra) b.header(k, v)
        b.method(method, body)
        return b.build()
    }

    private suspend fun run(make: () -> Request): TransportResponse = withContext(Dispatchers.IO) {
        suspend fun once(): TransportResponse {
            val res = try { client.newCall(make()).execute() } catch (e: IOException) { throw NotReachable(Http.describe(e, base.host)) }
            res.use {
                val len = it.body?.contentLength() ?: -1
                if (len > MAX_ANSWER) throw TooLarge()
                val text = it.body?.source()?.let { s -> s.request(MAX_ANSWER + 1); if (s.buffer.size > MAX_ANSWER) throw TooLarge(); s.readUtf8() } ?: ""
                return TransportResponse(it.code, text, it.headers.toMultimap().mapValues { e -> e.value.first() }.mapKeys { e -> e.key.lowercase() })
            }
        }
        val first = once()
        if (first.status != 401) return@withContext first
        renew()
        val second = once()
        if (second.status == 401) throw SignedOut("signed out")
        second
    }

    override suspend fun get(path: String) = run { request("GET", path, null) }

    override suspend fun send(method: String, path: String, body: Any?, multipart: Boolean, headers: Map<String, String>, onProgress: ((Double) -> Unit)?): TransportResponse =
        run {
            var rb: RequestBody? = if (multipart) multipartBody(body) else if (method == "GET") null else JsonValues.stringify(body).toRequestBody(JSON)
            if (multipart && rb != null && onProgress != null) rb = ProgressBody(rb, onProgress)
            request(method, path, rb, headers)
        }

    override suspend fun download(method: String, path: String, body: Any?, headers: Map<String, String>, dest: java.io.File, maxBytes: Long, onProgress: ((Double) -> Unit)?): DownloadAnswer = withContext(Dispatchers.IO) {
        var renewed = false
        while (true) {
            val rb: RequestBody? = if (method == "GET") null else JsonValues.stringify(body).toRequestBody(JSON)
            val res = try { client.newCall(request(method, path, rb, headers, accept = "*/*")).execute() } catch (e: IOException) { throw NotReachable(Http.describe(e, base.host)) }
            res.use {
                if (it.code == 401) { if (renewed) throw SignedOut("signed out"); renewed = true; renew(); return@use }
                val type = it.header("Content-Type") ?: ""
                val name = it.header("Content-Disposition")?.let { d -> filenameOf(d) }
                if (!it.isSuccessful) return@withContext DownloadAnswer(it.code, type, name, it.body?.source()?.let { s -> s.request(64 * 1024); s.buffer.readUtf8() } ?: "")
                val total = it.body?.contentLength() ?: -1
                if (total > maxBytes) return@withContext DownloadAnswer(it.code, type, name, tooLarge = true)
                val src = it.body!!.source()
                var done = 0L
                dest.outputStream().use { out ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        val n = src.read(buf)
                        if (n < 0) break
                        done += n
                        if (done > maxBytes) { out.close(); dest.delete(); return@withContext DownloadAnswer(it.code, type, name, tooLarge = true) }
                        out.write(buf, 0, n)
                        if (total > 0) onProgress?.invoke(done.toDouble() / total)
                    }
                }
                return@withContext DownloadAnswer(it.code, type, name)
            }
        }
        @Suppress("UNREACHABLE_CODE") throw IllegalStateException()
    }

    /** A request body that reports how much of it has gone out (0 to 1). */
    private class ProgressBody(private val inner: RequestBody, private val onProgress: (Double) -> Unit) : RequestBody() {
        override fun contentType() = inner.contentType()
        override fun contentLength() = inner.contentLength()
        override fun writeTo(sink: okio.BufferedSink) {
            val total = contentLength()
            var sent = 0L
            val counting = object : okio.ForwardingSink(sink) {
                override fun write(source: okio.Buffer, byteCount: Long) {
                    super.write(source, byteCount)
                    sent += byteCount
                    if (total > 0) onProgress((sent.toDouble() / total).coerceIn(0.0, 1.0))
                }
            }.buffer()
            inner.writeTo(counting)
            counting.flush()
        }
    }

    override fun events(path: String): Flow<String> = callbackFlow {
        val req = request("GET", path, null, accept = "text/event-stream")
        val call = client.newBuilder().readTimeout(0, TimeUnit.MILLISECONDS).build().newCall(req)
        val job = Thread {
            try {
                call.execute().use { res ->
                    if (!res.isSuccessful) { close(IOException("events ${res.code}")); return@Thread }
                    val src = res.body!!.source()
                    var name: String? = null
                    while (!src.exhausted()) {
                        val line = src.readUtf8Line() ?: break
                        if (line.startsWith("event:")) name = line.removePrefix("event:").trim()
                        else if (line.isEmpty()) { name?.let { trySend(it) }; name = null }
                    }
                }
                close()
            } catch (e: IOException) {
                close(e)
            }
        }.also { it.isDaemon = true; it.start() }
        awaitClose { call.cancel(); job.interrupt() }
    }

    override fun media(src: String): MediaSource? = when {
        src.startsWith("https://") -> MediaSource(src, emptyMap())
        Paths.valid(src) -> MediaSource(Http.join(base, src).toString(), listOfNotNull(session()?.let { "Authorization" to "Bearer $it" }, "X-OwnWing-UI" to "1", "X-OwnWing-Platform" to "android").toMap())
        else -> null
    }

    override suspend fun bytes(path: String): ByteArray = withContext(Dispatchers.IO) {
        val res = try { client.newCall(request("GET", path, null, accept = "image/*, */*")).execute() } catch (e: IOException) { throw NotReachable(Http.describe(e, base.host)) }
        res.use { if (!it.isSuccessful) throw IOException("image ${it.code}"); it.body?.bytes() ?: ByteArray(0) }
    }

    override suspend fun file(path: String, accept: String, maxBytes: Long, method: String, body: Any?, headers: Map<String, String>): FileAnswer = withContext(Dispatchers.IO) {
        val noRedirect = client.newBuilder().followRedirects(false).followSslRedirects(false).build()
        var target = path
        var renewed = false
        var hops = 0
        while (true) {
            val rb: RequestBody? = if (method == "GET") null else JsonValues.stringify(body).toRequestBody(JSON)
            val res = try { noRedirect.newCall(request(method, target, rb, headers, accept = accept)).execute() } catch (e: IOException) { throw NotReachable(Http.describe(e, base.host)) }
            res.use {
                if (it.code == 401 && !renewed) { renewed = true; runBlockingRenew(); return@use }
                if (it.code in 300..399) {
                    // only to another path of this same host
                    val loc = it.header("Location")?.let { l -> res.request.url.resolve(l) }
                    if (loc == null || loc.host != base.host || loc.port != base.port || loc.scheme != base.scheme || ++hops > 3) return@withContext FileAnswer(it.code, "", ByteArray(0))
                    target = loc.encodedPath + (loc.encodedQuery?.let { q -> "?$q" } ?: "")
                    return@use
                }
                if (it.code == 401) throw SignedOut("signed out")
                val type = it.header("Content-Type") ?: ""
                if (!it.isSuccessful) return@withContext FileAnswer(it.code, type, ByteArray(0))
                val len = it.body?.contentLength() ?: -1
                if (len > maxBytes) return@withContext FileAnswer(it.code, type, ByteArray(0), tooLarge = true)
                val src = it.body!!.source()
                src.request(maxBytes + 1)
                if (src.buffer.size > maxBytes) return@withContext FileAnswer(it.code, type, ByteArray(0), tooLarge = true)
                return@withContext FileAnswer(it.code, type, src.readByteArray())
            }
        }
        @Suppress("UNREACHABLE_CODE") throw IllegalStateException()
    }

    private fun filenameOf(disposition: String): String? {
        Regex("filename\\*\\s*=\\s*(?:UTF-8|utf-8)''([^;]+)").find(disposition)?.let { m -> return clean(try { java.net.URLDecoder.decode(m.groupValues[1].trim().replace("+", "%2B"), "UTF-8") } catch (_: Exception) { m.groupValues[1] }) }
        Regex("filename\\s*=\\s*\"([^\"]*)\"").find(disposition)?.let { return clean(it.groupValues[1]) }
        Regex("filename\\s*=\\s*([^;]+)").find(disposition)?.let { return clean(it.groupValues[1].trim()) }
        return null
    }

    private fun clean(name: String): String? = name.substringAfterLast('/').substringAfterLast('\\').trim().takeIf { it.isNotEmpty() && it != "." && it != ".." }

    private suspend fun runBlockingRenew() { renew() }

    /** A body that names fields: text parts, and the files a `file`/`photo` field holds (`uri` readable by [files]). */
    private fun multipartBody(body: Any?): RequestBody {
        val mb = MultipartBody.Builder().setType(MultipartBody.FORM)
        val m = body as? Map<*, *> ?: emptyMap<Any?, Any?>()
        for ((k, v) in m) {
            val name = k as String
            val files = (v as? List<*>)?.filterIsInstance<Map<*, *>>()?.filter { it["uri"] is String }
            if (!files.isNullOrEmpty()) {
                for (f in files) {
                    val bytes = Files.read?.invoke(f["uri"] as String) ?: continue
                    mb.addFormDataPart(name, f["name"] as? String ?: "file", bytes.toRequestBody((f["type"] as? String ?: "application/octet-stream").toMediaType()))
                }
            } else when (v) {
                null -> {}
                is String -> mb.addFormDataPart(name, v)
                is Double -> mb.addFormDataPart(name, JsonValues.stringify(v))
                else -> mb.addFormDataPart(name, if (v is Boolean) v.toString() else JsonValues.stringify(v))
            }
        }
        return mb.build()
    }

    companion object {
        val JSON = "application/json".toMediaType()
        const val MAX_ANSWER = 4L * 1024 * 1024
    }
}

/** Reads a picked file's bytes for a multipart body (the app sets it to a `ContentResolver`). */
object Files {
    @Volatile var read: ((String) -> ByteArray?)? = null
}
