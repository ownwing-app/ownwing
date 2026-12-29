package app.ownwing.photos.backup

import android.content.Context
import android.os.Build
import android.provider.Settings
import app.ownwing.app.AppModel
import app.ownwing.app.Prefs
import app.ownwing.app.SecureStore
import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.KeyValueStore
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import app.ownwing.core.ServerSettings
import app.ownwing.core.t
import app.ownwing.photos.BackupAlert
import app.ownwing.photos.BackupSettings
import app.ownwing.photos.FreeUpOptions
import app.ownwing.photos.PhotosAPI

/** The backup's settings, kept on the phone (the iPhone keeps them in UserDefaults). */
class BackupPrefs(private val kv: KeyValueStore) {
    var settings: BackupSettings
        get() = kv.string(SETTINGS)?.let { runCatching { OwnWingJson.decodeFromString<BackupSettings>(it) }.getOrNull() } ?: BackupSettings()
        set(v) = kv.set(SETTINGS, OwnWingJson.encodeToString(BackupSettings.serializer(), v))

    var freeUp: FreeUpOptions
        get() = kv.string(FREE_UP)?.let { runCatching { OwnWingJson.decodeFromString<FreeUpOptions>(it) }.getOrNull() } ?: FreeUpOptions()
        set(v) = kv.set(FREE_UP, OwnWingJson.encodeToString(FreeUpOptions.serializer(), v))

    /** The id Photos knows this install by (made once, kept). */
    val installId: String
        get() = kv.string(INSTALL) ?: java.util.UUID.randomUUID().toString().also { kv.set(INSTALL, it) }

    /** This phone's backup device at Photos (registered once per install). */
    var deviceId: Long?
        get() = kv.string(DEVICE)?.toLongOrNull()
        set(v) = kv.set(DEVICE, v?.toString())

    /** When it was registered there: another server's device of the same number has another. */
    var deviceSince: Long?
        get() = kv.string(DEVICE_SINCE)?.toLongOrNull()
        set(v) = kv.set(DEVICE_SINCE, v?.toString())

    var lastBackup: Long?
        get() = kv.string(LAST)?.toLongOrNull()
        set(v) = kv.set(LAST, v?.toString())

    /** The last thing that went wrong in a pass (null when the last pass was fine). */
    var lastError: String?
        get() = kv.string(ERROR)
        set(v) = kv.set(ERROR, v)

    /** Photos refused the session and could not renew it: the app must sign in to Photos again. */
    var sessionEnded: Boolean
        get() = kv.string(SESSION_ENDED) == "1"
        set(v) = kv.set(SESSION_ENDED, if (v) "1" else null)

    /** What Photos answered on the last pass, kept until a pass reaches the server again (the iPhone's `reachable`, `serverFull`, `hasLibrary`). */
    var unreachable: Boolean
        get() = kv.string(UNREACHABLE) == "1"
        set(v) = kv.set(UNREACHABLE, if (v) "1" else null)
    var serverFull: Boolean
        get() = kv.string(FULL) == "1"
        set(v) = kv.set(FULL, if (v) "1" else null)
    var noLibrary: Boolean
        get() = kv.string(NO_LIBRARY) == "1"
        set(v) = kv.set(NO_LIBRARY, if (v) "1" else null)

    companion object {
        const val UNREACHABLE = "photos.backup.unreachable"
        const val FULL = "photos.backup.server_full"
        const val NO_LIBRARY = "photos.backup.no_library"
        const val ERROR = "photos.backup.error"
        const val SESSION_ENDED = "photos.backup.session_ended"
        const val SETTINGS = "photos.backup.settings"
        const val FREE_UP = "photos.freeup.options"
        const val INSTALL = "photos.backup.install"
        const val DEVICE = "photos.backup.device"
        const val DEVICE_SINCE = "photos.backup.device_since"
        const val LAST = "photos.backup.last"
    }
}

/**
 * What the backup needs to reach Photos without the app on screen: the same stores the app uses
 * (OwnWing's rotating token is refreshed under one process-wide lock), Photos' own session
 * reused from the keystore and only renewed through OwnWing when it ended.
 */
class PhotosBackend private constructor(context: Context) {
    private val app = context.applicationContext
    val prefs = Prefs(app)
    val secrets = SecureStore(app)
    val servers = ServerSettings(prefs)
    val backupPrefs = BackupPrefs(prefs)
    val store = BackupStore(app)
    val media = MediaSource(app)

    val client: ApiClient = ApiClient(servers.url(ModuleID.PHOTOS)).also {
        it.cookieName = PhotosAPI.COOKIE
        it.bearer = secrets.load(AppModel.credKey(ModuleID.PHOTOS))
    }
    val api = PhotosAPI(client)

    val deviceName: String
        get() = Settings.Global.getString(app.contentResolver, Settings.Global.DEVICE_NAME)
            ?: "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"

    /** The signed-in state and the address are read afresh: the app may have changed them since. */
    fun refreshAddress() {
        client.baseUrl = servers.url(ModuleID.PHOTOS)
        // as stored: when the app dropped the session, there is none (never keep a stale one)
        client.bearer = secrets.load(AppModel.credKey(ModuleID.PHOTOS))
    }

    /** OwnWing has a refresh token and Photos has not refused the session since. */
    val signedIn: Boolean get() = servers.ownwingID?.let { OwnWingID(it, secrets).isSignedIn } == true && !backupPrefs.sessionEnded

    private fun publish() {
        val p = backupPrefs
        BackupStatus.health.value = BackupHealth(p.lastError, p.sessionEnded, p.unreachable, p.serverFull, p.noLibrary)
    }

    /** Whether the phone has a network at all (a transport failure without one is just being offline). */
    fun hasNetwork(): Boolean {
        val cm = app.getSystemService(android.net.ConnectivityManager::class.java)
        return cm.getNetworkCapabilities(cm.activeNetwork)?.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
    }

    /** Photos' session ended and could not be renewed here: remembered, and the app is told ([BackupStatus.health]). */
    fun recordSessionEnded() {
        backupPrefs.sessionEnded = true
        backupPrefs.lastError = BackupAlert.sessionEnded()
        publish()
    }

    /** A pass failed for another reason: its message is what the Backup screen and the card say. */
    fun recordError(message: String?) {
        backupPrefs.lastError = message?.takeIf { it.isNotBlank() } ?: t("android.photos.alert.unknown_error", "Something went wrong.")
        publish()
    }

    /** The server couldn't be reached while the phone has a network: the gate says Unreachable. Without a network nothing is recorded. */
    fun recordTransport(message: String?) {
        if (!hasNetwork()) return
        backupPrefs.unreachable = true
        backupPrefs.lastError = message?.takeIf { it.isNotBlank() } ?: t("android.photos.alert.unknown_error", "Something went wrong.")
        publish()
    }

    /** Photos answered 507 (full) or 403 (this role has no library): remembered until a pass reaches it again. */
    fun recordServerAnswer(full: Boolean, noLibrary: Boolean) {
        backupPrefs.serverFull = full
        backupPrefs.noLibrary = noLibrary
        publish()
    }

    /** A pass reached the server or finished, or the app signed in to Photos again: nothing is wrong any more. */
    fun clearHealth() {
        backupPrefs.lastError = null
        backupPrefs.sessionEnded = false
        backupPrefs.unreachable = false
        backupPrefs.serverFull = false
        backupPrefs.noLibrary = false
        publish()
    }

    init { publish() }

    /** OwnWing token → Photos' session, when there is none or Photos said 401. */
    suspend fun reconnect() {
        val id = OwnWingID(servers.ownwingID ?: throw ApiError.Unauthorized("not signed in"), secrets)
        val token = id.token(ModuleID.PHOTOS.id)
        api.signIn(token, deviceName)
        secrets.save(AppModel.credKey(ModuleID.PHOTOS), client.bearer)
    }

    /** Runs [block]; a 401 renews the session once and tries again. */
    suspend fun <T> session(block: suspend () -> T): T {
        refreshAddress()
        try {
            if (client.bearer == null) reconnect()
            return try { block() } catch (e: ApiError.Unauthorized) { reconnect(); block() }
        } catch (e: ApiError.Unauthorized) {
            recordSessionEnded()
            throw e
        }
    }

    companion object {
        @Volatile private var instance: PhotosBackend? = null
        fun get(context: Context): PhotosBackend = instance ?: synchronized(this) { instance ?: PhotosBackend(context).also { instance = it } }
    }
}
