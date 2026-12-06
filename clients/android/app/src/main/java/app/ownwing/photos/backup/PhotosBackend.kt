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

    var lastBackup: Long?
        get() = kv.string(LAST)?.toLongOrNull()
        set(v) = kv.set(LAST, v?.toString())

    companion object {
        const val SETTINGS = "photos.backup.settings"
        const val FREE_UP = "photos.freeup.options"
        const val INSTALL = "photos.backup.install"
        const val DEVICE = "photos.backup.device"
        const val LAST = "photos.backup.last"
    }
}

/**
 * What the backup needs to reach Photos without the app on screen: the same stores the app uses
 * (OwnWing ID's rotating token is refreshed under one process-wide lock), Photos' own session
 * reused from the keystore and only renewed through OwnWing ID when it ended.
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
        client.bearer = secrets.load(AppModel.credKey(ModuleID.PHOTOS)) ?: client.bearer
    }

    val signedIn: Boolean get() = servers.ownwingID?.let { OwnWingID(it, secrets).isSignedIn } == true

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
        if (client.bearer == null) reconnect()
        return try { block() } catch (e: ApiError.Unauthorized) { reconnect(); block() }
    }

    companion object {
        @Volatile private var instance: PhotosBackend? = null
        fun get(context: Context): PhotosBackend = instance ?: synchronized(this) { instance ?: PhotosBackend(context).also { instance = it } }
    }
}
