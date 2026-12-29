package app.ownwing.photos.backup

import app.ownwing.core.ApiError
import app.ownwing.photos.BackupCheckItem
import app.ownwing.photos.BackupDigest
import app.ownwing.photos.BackupItemState
import app.ownwing.photos.GoneRules
import app.ownwing.photos.BackupManifest
import app.ownwing.photos.BackupPlanner
import app.ownwing.photos.BackupReport
import app.ownwing.photos.BackupResource
import app.ownwing.photos.BackupRetry
import app.ownwing.photos.LocalAsset
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import java.security.MessageDigest

/** What the backup is doing right now, for the Backup screen. */
data class BackupProgress(val running: Boolean = false, val current: String? = null, val done: Int = 0, val total: Int = 0, val note: String? = null)

/** What went wrong in the last pass, kept on the phone ([BackupPrefs]) and seen by the screens and the app. */
data class BackupHealth(val lastError: String? = null, val sessionEnded: Boolean = false, val unreachable: Boolean = false, val serverFull: Boolean = false, val noLibrary: Boolean = false)

object BackupStatus {
    val progress = MutableStateFlow(BackupProgress())
    /** [BackupHealth.sessionEnded] turning true tells the app to sign in to Photos again (`AppModel`). */
    val health = MutableStateFlow(BackupHealth())
}

/**
 * One backup pass (docs/decisions/0006-phone-backup.md; packages/contracts/photos/README.md § Phone backup),
 * resumable at every step: per photo, `check` (the server may already have it), a manifest, then
 * chunks in any order, each with its own SHA-256. What was sent stays sent; what failed waits its
 * retry delay; a pass that is cut off (the work window ends, the connection drops) loses nothing.
 */
class BackupEngine(private val b: PhotosBackend, private val now: () -> Long = System::currentTimeMillis) {
    sealed interface Outcome {
        data class Finished(val sent: Int, val remaining: Int) : Outcome
        data class Stopped(val why: Why) : Outcome
    }
    enum class Why { OFFLINE, SERVER_FULL, PAUSED_IN_PHOTOS, TIME_UP, GATE, SESSION_ENDED, ERROR }

    /** [keepGoing] is asked between photos and chunks: false stops cleanly (the gate changed, the window ended). */
    suspend fun run(keepGoing: () -> Boolean): Outcome {
        val outcome = try {
            pass(keepGoing)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ApiError.Unauthorized) {
            b.recordSessionEnded() // `session {}` renewed once and Photos still said no
            Outcome.Stopped(Why.SESSION_ENDED)
        } catch (e: ApiError.Transport) {
            return offline(e)
        } catch (e: ApiError.Server) {
            if (e.status == 403) { b.recordServerAnswer(full = false, noLibrary = true); Outcome.Stopped(Why.ERROR) }
            else { b.recordError(e.message); Outcome.Stopped(Why.ERROR) }
        } catch (e: Exception) {
            b.recordError(e.message)
            Outcome.Stopped(Why.ERROR)
        } finally {
            BackupStatus.progress.value = BackupStatus.progress.value.copy(running = false, current = null)
        }
        if (outcome is Outcome.Finished) b.clearHealth()
        return outcome
    }

    private fun offline(e: ApiError.Transport): Outcome {
        b.recordTransport(e.message)
        return Outcome.Stopped(Why.OFFLINE)
    }

    /** Runs [block] for what may fail without ending the pass; a refused session and a cancel still surface. */
    private suspend fun <T> quietly(block: suspend () -> T): Result<T> =
        try { Result.success(block()) } catch (e: CancellationException) { throw e } catch (e: ApiError.Unauthorized) { throw e } catch (e: Exception) { Result.failure(e) }

    private suspend fun pass(keepGoing: () -> Boolean): Outcome {
        val settings = b.backupPrefs.settings
        val store = b.store
        val api = b.api
        BackupStatus.progress.value = BackupProgress(running = true, note = null)
        val overview = b.session { api.backupOverview() }
        b.clearHealth() // the server answered: what was remembered about it is over
        var deviceId = b.backupPrefs.deviceId
        val since = b.backupPrefs.deviceSince
        var device = overview.devices.firstOrNull { it.id == deviceId && (since == null || it.created == since) }
        if (device == null) {
            device = b.session { api.registerBackupDevice(b.backupPrefs.installId, b.deviceName, android.os.Build.MODEL) }
            // a server that doesn't know this phone any more (new, or put back from a backup) is asked about every photo again
            if (deviceId != null) store.recheck()
            deviceId = device.id
            b.backupPrefs.deviceId = deviceId
        }
        b.backupPrefs.deviceSince = device.created
        if (device.paused) return Outcome.Stopped(Why.PAUSED_IN_PHOTOS)

        // photos on their way from an earlier pass: did the server finish them?
        for (it in store.all().values.filter { it.state == BackupItemState.VERIFYING && it.serverAsset != null }) {
            quietly { b.session { api.backupAsset(it.serverAsset!!) } }.onSuccess { st ->
                when {
                    st.isBackedUp -> store.put(it.copy(state = BackupItemState.DONE, error = null))
                    st.isFailed -> store.put(it.copy(state = BackupItemState.FAILED, error = st.error, attempts = it.attempts + 1, nextTry = now() + BackupRetry.delay(it.attempts + 1) * 1000))
                }
            }
        }

        val states = store.all()
        val todo = b.media.scan().filter { BackupPlanner.wants(it, settings) }.filter { a ->
            val s = states[a.key]
            s == null || s.state == BackupItemState.QUEUED || s.state == BackupItemState.UPLOADING ||
                (s.state == BackupItemState.FAILED && s.nextTry <= now())
        }
        var sent = 0
        var done = 0
        BackupStatus.progress.value = BackupProgress(running = true, total = todo.size)
        val chunkSize = overview.chunk_size
        for (batch in todo.chunked(50)) {
            if (!keepGoing()) return Outcome.Stopped(Why.TIME_UP)
            // hash what has no current hash, then ask the server which ones it already has
            val hashed = mutableListOf<Pair<LocalAsset, BackupItem>>()
            for (a in batch) {
                if (!keepGoing()) return Outcome.Stopped(Why.TIME_UP)
                val prev = states[a.key]
                val item = try {
                    if (prev?.sha256 != null && prev.size == a.size && prev.modified == a.modified) prev
                    else {
                        BackupStatus.progress.value = BackupStatus.progress.value.copy(current = a.name)
                        (prev ?: BackupItem(a.key, BackupItemState.QUEUED)).copy(
                            sha256 = BackupDigest.hex(b.media.sha256(a)), size = a.size, modified = a.modified, name = a.name,
                            state = BackupItemState.QUEUED, error = null,
                        )
                    }
                } catch (e: Exception) {
                    if (e is CancellationException) throw e
                    store.remove(a.key); continue // the file went away meanwhile
                }
                store.put(item)
                hashed += a to item
            }
            val answer = try {
                b.session { api.checkBackup(deviceId!!, hashed.map { (a, i) ->
                    BackupCheckItem(a.key, i.sha256, a.name, a.created?.let { c -> c / 1000 }, a.width, a.height, if (a.kind == LocalAsset.Kind.VIDEO) "video" else "photo")
                }) }
            } catch (e: ApiError.Transport) { return offline(e) }
            for ((a, i) in hashed) {
                if (!keepGoing()) return Outcome.Stopped(Why.TIME_UP)
                done++
                BackupStatus.progress.value = BackupStatus.progress.value.copy(done = done, current = a.name)
                if (i.gone != GoneRules.AGAIN && (answer[a.key] == "have" || answer[a.key] == "likely")) { store.put(i.copy(state = BackupItemState.DONE, error = null)); continue }
                try {
                    upload(deviceId!!, a, i, chunkSize, keepGoing)
                    sent++
                    b.backupPrefs.lastBackup = now()
                } catch (e: CancellationException) { throw e }
                catch (e: ApiError.Transport) { return offline(e) }
                catch (e: ApiError.Server) {
                    when {
                        e.status == 507 -> { b.recordServerAnswer(full = true, noLibrary = false); return Outcome.Stopped(Why.SERVER_FULL) }
                        e.status == 423 -> return Outcome.Stopped(Why.PAUSED_IN_PHOTOS)
                        else -> fail(i, e.message ?: "failed", BackupRetry.isTransient(e.status))
                    }
                } catch (e: StopRequested) { return Outcome.Stopped(Why.TIME_UP) }
                catch (e: java.io.IOException) { fail(i, e.message ?: "read failed", true) }
                catch (e: SecurityException) { store.remove(a.key) }
                if (done % 10 == 0) report(deviceId!!, "uploading", todo.size - done)
            }
        }
        val remaining = store.all().values.count { it.state != BackupItemState.DONE }
        report(deviceId!!, "idle", remaining)
        return Outcome.Finished(sent, remaining)
    }

    private class StopRequested : Exception()

    private fun fail(i: BackupItem, message: String, transient: Boolean) {
        val attempts = i.attempts + 1
        // a refusal that needs a look (a bad file) waits the longest delay; a busy server waits by the schedule
        val wait = if (transient) BackupRetry.delay(attempts) else BackupRetry.delay(5)
        b.store.put(i.copy(state = BackupItemState.FAILED, error = message, attempts = attempts, nextTry = now() + wait * 1000))
    }

    private suspend fun upload(device: Long, a: LocalAsset, item: BackupItem, chunkSize: Long, keepGoing: () -> Boolean) {
        val loc = b.media.location(a)
        val taken = b.media.taken(a)
        val role = BackupPlanner.picks(a).first().role
        val manifest = BackupManifest(
            device = device, key = a.key, taken = taken?.first, tz = taken?.second, lat = loc?.first, lon = loc?.second,
            favorite = a.favorite, resources = listOf(BackupResource(role, a.name, a.size, item.sha256 ?: "")),
            again = if (item.gone == GoneRules.AGAIN) true else null, // deleted in Photos, sent once more
        )
        var st = b.session { b.api.beginBackup(manifest) }
        b.store.put(item.copy(state = BackupItemState.UPLOADING, serverAsset = st.id))
        if (!st.isBackedUp) {
            for (r in st.resources) {
                for (index in r.missing) {
                    if (!keepGoing()) throw StopRequested()
                    val cs = r.chunk_size.takeIf { it > 0 } ?: chunkSize
                    val off = index * cs
                    val bytes = b.media.read(a, off, minOf(cs, r.size - off).toInt())
                    val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
                    var attempt = 0
                    while (true) {
                        try { b.session { b.api.uploadChunk(r.upload, index, bytes, digest) }; break }
                        catch (e: ApiError.Server) {
                            // busy: wait as the server asks, a few times
                            if (e.status == 429 && ++attempt < 4) { delay(2000L * attempt); continue }
                            throw e
                        }
                    }
                }
            }
            // the server finishes the photo by itself when the last chunk arrives
            val sid = st.id
            var tries = 0
            while (sid != null && tries++ < 5 && !st.isBackedUp && !st.isFailed) {
                delay(1000)
                st = b.session { b.api.backupAsset(sid) }
            }
        }
        when {
            st.isBackedUp -> b.store.put(item.copy(state = BackupItemState.DONE, error = null, serverAsset = st.id, attempts = 0, gone = null))
            st.isFailed -> fail(item, st.error ?: "failed", false)
            else -> b.store.put(item.copy(state = BackupItemState.VERIFYING, serverAsset = st.id))
        }
    }

    private suspend fun report(device: Long, state: String, pending: Int) {
        quietly {
            val bytes = 0L
            b.session { b.api.reportBackup(device, BackupReport(state, pending.coerceAtLeast(0), bytes, b.store.counts()[BackupItemState.FAILED] ?: 0, BackupStatus.progress.value.current)) }
        }
    }
}
