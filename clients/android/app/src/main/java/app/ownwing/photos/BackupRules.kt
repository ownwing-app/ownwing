package app.ownwing.photos

import app.ownwing.core.appLocale
import app.ownwing.core.t
import kotlinx.serialization.Serializable

// The rules of phone backup with no Android classes (tested on the JVM): what to send, when, how to
// say where it stands, and what "Free up space" may delete. The iPhone's PhotosCore/Backup, with the
// camera roll described by MediaStore instead of PhotoKit. docs/decisions/0006-phone-backup.md.

/** What the person chose in Photos › Backup (kept in the app's preferences). */
@Serializable
data class BackupSettings(
    val enabled: Boolean = false,
    val photos: Boolean = true,
    val videos: Boolean = true,
    /** Folder names (MediaStore buckets) to back up; empty = the whole camera roll. */
    val folders: List<String> = emptyList(),
    /** Only photos taken from this instant (ms) on; null = everything. */
    val startDate: Long? = null,
    val cellular: Boolean = false,
    val cellularVideos: Boolean = false,
    /** Also while Battery Saver is on. */
    val lowPower: Boolean = false,
    val chargingOnly: Boolean = false,
    /** Paused until then (ms; [Long.MAX_VALUE] = until resumed). */
    val pausedUntil: Long? = null,
    val onboarded: Boolean = false,
) {
    fun isPaused(now: Long) = pausedUntil?.let { it > now } ?: false
}

/** What the phone can tell about right now. */
data class BackupConditions(
    val network: Network = Network.WIFI,
    val charging: Boolean = false,
    val powerSave: Boolean = false,
    val access: Boolean = true,
    val signedIn: Boolean = true,
    /** Photos answered 403: this role has no library. */
    val hasLibrary: Boolean = true,
    val pausedInPhotos: Boolean = false,
    val serverFull: Boolean = false,
    val serverReachable: Boolean = true,
) {
    enum class Network { NONE, WIFI, CELLULAR, OTHER }
}

sealed interface BackupGate {
    data class Go(val cellular: Boolean, val videosToo: Boolean) : BackupGate
    data object Off : BackupGate
    data object NoAccess : BackupGate
    data object SignedOut : BackupGate
    data object NoLibrary : BackupGate
    data class Paused(val until: Long) : BackupGate
    data object PausedInPhotos : BackupGate
    data object Offline : BackupGate
    data object WaitingForWifi : BackupGate
    data object LowPowerMode : BackupGate
    data object WaitingForPower : BackupGate
    data object Unreachable : BackupGate
    data object ServerFull : BackupGate

    val canRun: Boolean get() = this is Go

    fun reason(): String = when (this) {
        is Go -> ""
        Off -> t("android.photos.gate.off", "Backup is off")
        NoAccess -> t("android.photos.gate.no_access", "OwnWing Photos needs access to your photos")
        SignedOut -> t("android.photos.gate.signed_out", "Sign in to OwnWing Photos to back up")
        NoLibrary -> t("android.photos.gate.no_library", "Your OwnWing role has no library to back up to")
        is Paused -> if (until == Long.MAX_VALUE) t("android.photos.gate.paused", "Paused") else t("android.photos.gate.paused_until", "Paused until {time}", mapOf("time" to java.text.DateFormat.getTimeInstance(java.text.DateFormat.SHORT).format(java.util.Date(until))))
        PausedInPhotos -> t("android.photos.gate.paused_in_photos", "Paused in OwnWing Photos")
        Offline -> t("android.photos.gate.offline", "Waiting for a connection")
        WaitingForWifi -> t("android.photos.gate.wifi", "Waiting for Wi-Fi")
        LowPowerMode -> t("android.photos.gate.low_power", "Paused: Battery Saver")
        WaitingForPower -> t("android.photos.gate.charge", "Waiting to charge")
        Unreachable -> t("android.photos.gate.unreachable", "Waiting for your server")
        ServerFull -> t("android.photos.gate.server_full", "Your server is full")
    }

    companion object {
        /** Whether a run may start now, and if not, why: the first reason that applies. */
        fun of(s: BackupSettings, c: BackupConditions, now: Long = System.currentTimeMillis()): BackupGate {
            if (!s.enabled) return Off
            if (!c.access) return NoAccess
            if (!c.signedIn) return SignedOut
            if (!c.hasLibrary) return NoLibrary
            if (s.isPaused(now)) return Paused(s.pausedUntil ?: now)
            if (c.pausedInPhotos) return PausedInPhotos
            if (c.network == BackupConditions.Network.NONE) return Offline
            val cellular = c.network == BackupConditions.Network.CELLULAR
            if (cellular && !s.cellular) return WaitingForWifi
            if (c.powerSave && !s.lowPower) return LowPowerMode
            if (s.chargingOnly && !c.charging) return WaitingForPower
            if (!c.serverReachable) return Unreachable
            if (c.serverFull) return ServerFull
            return Go(cellular = cellular, videosToo = !cellular || s.cellularVideos)
        }
    }
}

/** What the person can do about a [BackupAlert]. */
enum class BackupFix { TURN_ON, SIGN_IN, ALLOW_ACCESS, OPEN, RETRY }

/**
 * Backup is off or failing and the person should know: the red card on Photos (the iPhone's
 * `BackupAlert.of`, same rules and words). Null when backup is fine or only waiting for good reasons
 * (paused by the person, Wi-Fi, charging, Battery Saver).
 */
data class BackupAlert(val title: String, val detail: String, val fix: BackupFix) {
    companion object {
        const val STALE_MS = 24 * 3600_000L

        fun sessionEnded() = t("android.photos.alert.session_ended", "Your session with Photos ended. Sign in again to keep backing up.")

        fun of(settings: BackupSettings, gate: BackupGate, lastError: String?, lastBackup: Long?, now: Long = System.currentTimeMillis()): BackupAlert? {
            if (!settings.enabled) return BackupAlert(
                t("android.photos.alert.off_title", "Backup is off"),
                t("android.photos.alert.off_detail", "Photos on this phone aren't on your server. Turn on backup to keep them safe."),
                BackupFix.TURN_ON,
            )
            val stopped = t("android.photos.alert.stopped_title", "Backup stopped")
            return when (gate) {
                BackupGate.SignedOut -> BackupAlert(stopped, lastError ?: sessionEnded(), BackupFix.SIGN_IN)
                BackupGate.NoAccess -> BackupAlert(
                    t("android.photos.alert.no_access_title", "Backup can't see your photos"),
                    t("android.photos.alert.no_access_detail", "Allow access to your photos to back them up."),
                    BackupFix.ALLOW_ACCESS,
                )
                BackupGate.NoLibrary, BackupGate.ServerFull -> BackupAlert(stopped, gate.reason(), BackupFix.OPEN)
                BackupGate.Offline -> null // no network at all: nothing to say
                BackupGate.Unreachable ->
                    if (lastBackup != null && now - lastBackup < STALE_MS) null
                    else BackupAlert(t("android.photos.alert.unreachable_title", "Backup can't reach your server"), lastError ?: gate.reason(), BackupFix.RETRY)
                is BackupGate.Go ->
                    if (lastError != null) BackupAlert(t("android.photos.alert.problem_title", "Backup ran into a problem"), lastError, BackupFix.RETRY) else null
                else -> null
            }
        }
    }
}

/** After a sign-in: ask to turn backup on, when Photos is one of the person's apps and backup is off. */
object BackupPrompt {
    fun shouldAsk(settings: BackupSettings, photosAvailable: Boolean) = photosAvailable && !settings.enabled
}

/** One photo or video as MediaStore describes it. */
data class LocalAsset(
    val key: String,
    val kind: Kind,
    /** the file's own name ("IMG_1234.jpg") */
    val name: String,
    val size: Long,
    /** capture time, ms since the epoch */
    val created: Long?,
    /** MediaStore's last-modified, ms: a hash of the file is good while this holds */
    val modified: Long?,
    val folder: String = "",
    val favorite: Boolean = false,
    val width: Int = 0,
    val height: Int = 0,
    val lat: Double? = null,
    val lon: Double? = null,
    /** content:// address; not part of the rules */
    val uri: String = "",
) {
    enum class Kind { PHOTO, VIDEO }
}

/** What one send looks like: the role Photos knows the file as, and its name. */
data class BackupPick(val role: String, val name: String)

object BackupPlanner {
    /** Does this photo belong in the backup at all (kind, start date, folders)? */
    fun wants(a: LocalAsset, s: BackupSettings): Boolean {
        if (a.kind == LocalAsset.Kind.PHOTO && !s.photos) return false
        if (a.kind == LocalAsset.Kind.VIDEO && !s.videos) return false
        s.startDate?.let { start -> a.created?.let { if (it < start) return false } }
        if (s.folders.isNotEmpty() && a.folder !in s.folders) return false
        return true
    }

    /** The files to send for one item: Android has one file per photo or video. */
    fun picks(a: LocalAsset): List<BackupPick> = listOf(BackupPick(if (a.kind == LocalAsset.Kind.VIDEO) "video" else "photo", a.name))

    /** Local wall-clock seconds for a capture instant, as the library stores dates, and the zone's offset in minutes. */
    fun localSeconds(ms: Long, zone: java.util.TimeZone = java.util.TimeZone.getDefault()): Pair<Long, Int> {
        val off = zone.getOffset(ms)
        return (Math.floorDiv(ms, 1000L) + off / 1000) to off / 60000
    }
}

object ChunkPlan {
    fun count(size: Long, chunk: Long): Int = if (size <= 0 || chunk <= 0) 0 else ((size + chunk - 1) / chunk).toInt()
    /** Byte range of chunk [i]: start (inclusive) and end (exclusive). */
    fun range(i: Int, size: Long, chunk: Long): LongRange { val lo = i * chunk; return lo until minOf(lo + chunk, size) }
}

/** What the phone remembers about one photo. */
enum class BackupItemState { QUEUED, UPLOADING, VERIFYING, DONE, FAILED, SKIPPED }

object BackupRetry {
    /** 30 s, 2 min, 10 min, 1 h, then every 6 h (seconds). */
    fun delay(afterAttempt: Int): Long = when {
        afterAttempt < 1 -> 0
        afterAttempt == 1 -> 30
        afterAttempt == 2 -> 120
        afterAttempt == 3 -> 600
        afterAttempt == 4 -> 3600
        else -> 6 * 3600
    }

    /** Answers worth retrying by themselves (busy, paused, server trouble); the others need a look. */
    fun isTransient(status: Int) = status == 429 || status == 408 || status == 423 || status >= 500
}

object BackupText {
    fun bytes(b: Long): String = android_format(b)
    private fun android_format(b: Long): String {
        val units = arrayOf("B", "KB", "MB", "GB", "TB")
        var v = b.toDouble(); var i = 0
        while (v >= 1000 && i < units.lastIndex) { v /= 1000; i++ }
        return if (i == 0) "$b B" else String.format(appLocale, if (v >= 100) "%.0f %s" else "%.1f %s", v, units[i])
    }
}

// --- Free up space: what may leave the phone ---

@Serializable
data class FreeUpOptions(val keepDays: Int = 0, val keepFavorites: Boolean = false) {
    companion object { val dayChoices = listOf(0, 7, 30, 90) }
}

/** A file's hash, good while the file has the size and modification time it was taken at. */
@Serializable
data class FileHash(val size: Long, val sha256: String, val modified: Long?) {
    fun isCurrent(a: LocalAsset) = modified == a.modified && size == a.size
}

enum class FreeUpReason { NOT_BACKED_UP, DELETED_IN_PHOTOS, RECENT, FAVORITE, NOT_CONFIRMED }

data class FreeUpCandidate(val asset: LocalAsset, val state: BackupItemState?, val hash: FileHash?, val deletedInPhotos: Boolean = false)

sealed interface FreeUpVerdict {
    data object Delete : FreeUpVerdict
    data class Keep(val reason: FreeUpReason) : FreeUpVerdict
}

data class FreeUpPlan(val keys: List<String> = emptyList(), val photos: Int = 0, val videos: Int = 0, val bytes: Long = 0, val kept: Map<FreeUpReason, Int> = emptyMap()) {
    val count get() = photos + videos
    val isEmpty get() = keys.isEmpty()
}

/**
 * A photo may leave the phone only when: this phone's record says it is backed up; the person did not
 * ask to keep it (recent days, favourites); its file was read and hashed at its current size and
 * modification time; and the server confirms, right now, that its library holds that file
 * (`POST /api/backup/verify`: same SHA-256 and size, in a photo that is not in Photos' trash).
 */
object FreeUpRules {
    fun prefilter(c: FreeUpCandidate, s: BackupSettings, o: FreeUpOptions, now: Long = System.currentTimeMillis(), zone: java.util.TimeZone = java.util.TimeZone.getDefault()): FreeUpReason? {
        if (c.state != BackupItemState.DONE || !BackupPlanner.wants(c.asset, s)) return FreeUpReason.NOT_BACKED_UP
        if (c.deletedInPhotos) return FreeUpReason.DELETED_IN_PHOTOS
        if (o.keepFavorites && c.asset.favorite) return FreeUpReason.FAVORITE
        if (o.keepDays > 0) c.asset.created?.let { created ->
            val cal = java.util.Calendar.getInstance(zone).apply { timeInMillis = now; set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0); set(java.util.Calendar.MILLISECOND, 0); add(java.util.Calendar.DAY_OF_YEAR, -o.keepDays) }
            if (created >= cal.timeInMillis) return FreeUpReason.RECENT
        }
        return null
    }

    /** What to ask the server about this photo, or null when its file wasn't hashed at its current state. */
    fun question(c: FreeUpCandidate): BackupHeldItem? {
        val pick = BackupPlanner.picks(c.asset).firstOrNull() ?: return null
        val h = c.hash?.takeIf { it.size > 0 && it.isCurrent(c.asset) } ?: return null
        return BackupHeldItem(c.asset.key, listOf(BackupHeldFile(pick.role, h.size, h.sha256)))
    }

    fun verdict(c: FreeUpCandidate, held: List<Boolean>?, s: BackupSettings, o: FreeUpOptions, now: Long = System.currentTimeMillis()): FreeUpVerdict {
        prefilter(c, s, o, now)?.let { return FreeUpVerdict.Keep(it) }
        val q = question(c) ?: return FreeUpVerdict.Keep(FreeUpReason.NOT_CONFIRMED)
        if (held == null || held.size != q.files.size || held.any { !it }) return FreeUpVerdict.Keep(FreeUpReason.NOT_CONFIRMED)
        return FreeUpVerdict.Delete
    }

    fun plan(cs: List<FreeUpCandidate>, held: Map<String, List<Boolean>>, s: BackupSettings, o: FreeUpOptions, now: Long = System.currentTimeMillis()): FreeUpPlan {
        val keys = mutableListOf<String>(); var photos = 0; var videos = 0; var bytes = 0L
        val kept = mutableMapOf<FreeUpReason, Int>()
        for (c in cs) when (val v = verdict(c, held[c.asset.key], s, o, now)) {
            FreeUpVerdict.Delete -> {
                keys += c.asset.key
                bytes += c.asset.size.takeIf { it > 0 } ?: c.hash?.size ?: 0
                if (c.asset.kind == LocalAsset.Kind.VIDEO) videos++ else photos++
            }
            is FreeUpVerdict.Keep -> kept[v.reason] = (kept[v.reason] ?: 0) + 1
        }
        return FreeUpPlan(keys, photos, videos, bytes, kept)
    }

    fun reasonText(r: FreeUpReason, n: Int): String = when (r) {
        FreeUpReason.NOT_BACKED_UP -> t("android.photos.freeup.kept_not_backed_up", "{n, plural, one {# isn''t backed up yet} other {# aren''t backed up yet}}", mapOf("n" to n))
        FreeUpReason.DELETED_IN_PHOTOS -> t("android.photos.freeup.kept_deleted", "{n, plural, one {# was deleted in OwnWing Photos} other {# were deleted in OwnWing Photos}}", mapOf("n" to n))
        FreeUpReason.RECENT -> t("android.photos.freeup.kept_recent", "{n, plural, one {# is recent} other {# are recent}}", mapOf("n" to n))
        FreeUpReason.FAVORITE -> t("android.photos.freeup.kept_favorite", "{n, plural, one {# is a favorite} other {# are favorites}}", mapOf("n" to n))
        FreeUpReason.NOT_CONFIRMED -> t("android.photos.freeup.kept_unconfirmed", "{n, plural, one {# isn''t confirmed on your server} other {# aren''t confirmed on your server}}", mapOf("n" to n))
    }
}
