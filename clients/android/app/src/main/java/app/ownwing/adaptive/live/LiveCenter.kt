package app.ownwing.adaptive.live

import android.app.AlarmManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.net.toUri
import android.provider.Settings
import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.net.HttpTransport
import app.ownwing.adaptive.net.Paths
import app.ownwing.adaptive.net.Transport
import app.ownwing.adaptive.ui.PhoneSessions
import app.ownwing.app.AppModel
import app.ownwing.app.Prefs
import app.ownwing.app.SecureStore
import app.ownwing.core.AppEntry
import app.ownwing.core.I18n
import app.ownwing.core.Http
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import app.ownwing.core.ServerSettings
import app.ownwing.sync.SessionHolder
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * The live activities of this phone (packages/contracts/ui/README.md § 2.2), one per extension whose manifest has `ui.live`:
 * it fetches the live document at the moments the spec lists, and draws it with Android's own surfaces: an ongoing
 * notification with the controls as actions ([LiveNotifications]), the alerts as alarms ([LiveReceiver]), the focus sound in a
 * media playback foreground service ([LiveSoundService]). It works with or without the app on screen: it reads the
 * extension's session where the app keeps it and renews it through OwnWing like the app does.
 */
class LiveCenter private constructor(context: Context) {
    private val app = context.applicationContext
    private val prefs = Prefs(app)
    private val secrets = SecureStore(app)
    private val servers = ServerSettings(prefs)
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val fetching = HashMap<String, Mutex>()
    private val renewing = HashMap<String, Mutex>()
    private val transports = HashMap<String, Transport>()
    private val docs = java.util.concurrent.ConcurrentHashMap<String, LiveDocument>()
    private val tickers = HashMap<String, Job>()
    val notifications = LiveNotifications(app)

    /** While the app runs it lends each open extension's own transport, so one session is in use. */
    @Volatile var lend: ((String) -> Transport?)? = null

    private val deviceName: String
        get() = Settings.Global.getString(app.contentResolver, Settings.Global.DEVICE_NAME) ?: "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"

    /** OwnWing's list of this person's apps, as the app last stored it. */
    private fun directory(): List<AppEntry> =
        prefs.string(AppModel.DIRECTORY)?.let { runCatching { OwnWingJson.decodeFromString<List<AppEntry>>(it) }.getOrNull() } ?: emptyList()

    fun entry(id: String): AppEntry? = directory().firstOrNull { it.id == id && it.ui?.live != null }

    @Synchronized private fun lock(map: HashMap<String, Mutex>, id: String) = map.getOrPut(id) { Mutex() }

    /** The extension's own server, with the session the app stored for it; null when this phone holds none. */
    private fun transport(e: AppEntry): Transport? {
        lend?.invoke(e.id)?.let { return it }
        if (secrets.load(AppModel.credKey(e.id)) == null) return null
        val base = Http.parseAddress(e.url) ?: return null
        return synchronized(transports) {
            transports.getOrPut(e.id) {
                HttpTransport(base, { secrets.load(AppModel.credKey(e.id)) }, { renew(e, base) }, { I18n.formats(I18n.among(e.languages.orEmpty())).toLanguageTag() }, { java.util.TimeZone.getDefault().id })
            }
        }
    }

    /** A new session for the extension: OwnWing's token for it, traded at its `/api/auth/phone` (as the app's `AdaptiveExtension.renew`). */
    private suspend fun renew(e: AppEntry, base: okhttp3.HttpUrl): String = lock(renewing, e.id).withLock {
        val id = SessionHolder.current ?: OwnWingID(servers.ownwingID ?: throw java.io.IOException("signed out"), secrets)
        val s = PhoneSessions.exchange(base, id.token(e.id), deviceName)
        secrets.save(AppModel.credKey(e.id), s)
        s
    }

    private val pending = HashMap<String, Job>()

    /** Fetches the extension's live document in the background (a screen appeared, a write, an event); asks that come together make one fetch. */
    fun refresh(id: String) {
        synchronized(pending) {
            pending[id]?.cancel()
            pending[id] = scope.launch { delay(150); fetch(id) }
        }
    }

    /** The app came to the foreground: every extension with `ui.live` this phone holds a session for. */
    fun foreground() {
        for (e in directory()) if (e.ui?.live != null && (lend?.invoke(e.id) != null || secrets.load(AppModel.credKey(e.id)) != null)) refresh(e.id)
    }

    /** `GET <ui.live>` and show what it says. A failed fetch keeps what is shown (§ 2.2). */
    suspend fun fetch(id: String) {
        lock(fetching, id).withLock {
            val e = entry(id) ?: return
            val path = e.ui?.live?.takeIf { Paths.valid(it) } ?: return
            val t = transport(e) ?: return
            val doc = try {
                val r = t.get(path)
                if (r.status !in 200..299) return
                LiveDocuments.parse(r.body) ?: return
            } catch (x: CancellationException) { throw x } catch (_: Exception) { return }
            apply(e, doc)
        }
    }

    /** A control from the notification or an alert: the call as the person, then the document again. */
    suspend fun control(id: String, c: LiveControl) {
        val e = entry(id) ?: return
        val t = transport(e) ?: return
        try { t.send(c.method, c.path, c.body, false, emptyMap()) } catch (x: CancellationException) { throw x } catch (_: Exception) {}
        fetch(id)
    }

    private fun apply(e: AppEntry, doc: LiveDocument) {
        val now = System.currentTimeMillis()
        docs[e.id] = doc
        remember(e.id)
        render(e.id)
        scheduleAlerts(e, doc, now)
        scheduleWake(e.id, LiveMath.nextWake(doc, now))
        tick(e.id)
    }

    /** Draws what is known now: the ongoing notification (or none), and the focus sound that goes with it. */
    fun render(id: String) {
        val e = entry(id)
        val a = docs[id]?.activity
        val now = System.currentTimeMillis()
        if (e == null || a == null) {
            LiveSoundService.stop(app, id)
            notifications.cancel(id)
            return
        }
        val n = notifications.ongoing(e, a, now)
        if (LiveMath.sound(a, now) != null) {
            // the service holds the notification while it plays
            notifications.post(id, n)
            LiveSoundService.play(app, id)
        } else {
            LiveSoundService.stop(app, id)
            notifications.post(id, n)
        }
    }

    /** What the sound service plays for [id] now, with the notification it holds; null: nothing. */
    fun soundPlan(id: String): LiveSoundService.Plan? {
        val e = entry(id) ?: return null
        val a = docs[id]?.activity ?: return null
        val now = System.currentTimeMillis()
        val kind = LiveMath.sound(a, now) ?: return null
        val stopAt = a.timer?.takeIf { it.countdown }?.until
        return LiveSoundService.Plan(id, kind, a.volume, stopAt, LiveNotifications.ongoingId(id), notifications.ongoing(e, a, now))
    }

    /** While a round runs, its progress bar is drawn again every 30 s (as long as this process lives). */
    private fun tick(id: String) {
        synchronized(tickers) {
            tickers.remove(id)?.cancel()
            val t = docs[id]?.activity?.timer
            if (t?.total == null || !LiveMath.ticking(t, System.currentTimeMillis())) return
            tickers[id] = scope.launch {
                while (isActive) {
                    delay(30_000)
                    val a = docs[id]?.activity ?: break
                    val now = System.currentTimeMillis()
                    val e = entry(id) ?: break
                    notifications.post(id, notifications.ongoing(e, a, now))
                    if (!LiveMath.ticking(a.timer, now)) break
                }
            }
        }
    }

    // --- alarms ---

    private val alarms: AlarmManager get() = app.getSystemService(AlarmManager::class.java)

    private fun at(time: Long, pi: PendingIntent) {
        val am = alarms
        try {
            if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, pi)
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, pi)
        } catch (_: SecurityException) {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, pi)
        }
    }

    private fun wakeIntent(id: String, flags: Int): PendingIntent? =
        PendingIntent.getBroadcast(app, LiveMath.code("wake:$id"), Intent(app, LiveReceiver::class.java).setAction(LiveReceiver.WAKE).setData("ownwing-live://wake/${Uri.encode(id)}".toUri()).putExtra(LiveReceiver.EXTRA_APP, id), flags or PendingIntent.FLAG_IMMUTABLE)

    /** `refreshAt` (or a countdown's end): fetch again then, the app on screen or not. */
    private fun scheduleWake(id: String, time: Long?) {
        wakeIntent(id, PendingIntent.FLAG_NO_CREATE)?.let { alarms.cancel(it); it.cancel() }
        if (time != null) wakeIntent(id, PendingIntent.FLAG_UPDATE_CURRENT)?.let { at(time, it) }
    }

    private fun alertIntent(id: String, alertId: String, flags: Int, extras: (Intent) -> Unit = {}): PendingIntent? {
        val i = Intent(app, LiveReceiver::class.java).setAction(LiveReceiver.ALERT).setData("ownwing-live://alert/${Uri.encode(id)}/${Uri.encode(alertId)}".toUri()).putExtra(LiveReceiver.EXTRA_APP, id)
        extras(i)
        return PendingIntent.getBroadcast(app, LiveMath.code("alert:$id:$alertId"), i, flags or PendingIntent.FLAG_IMMUTABLE)
    }

    /** Each fetch replaces every alert of the extension scheduled before; one whose time has passed is skipped (§ 2.2). */
    private fun scheduleAlerts(e: AppEntry, doc: LiveDocument, now: Long) {
        cancelAlerts(e.id)
        val plan = LiveMath.alerts(doc, now)
        val controls = doc.activity?.actions ?: emptyList()
        for (a in plan) {
            val pi = alertIntent(e.id, a.id, PendingIntent.FLAG_UPDATE_CURRENT) { i ->
                i.putExtra(LiveReceiver.EXTRA_ALERT, a.id).putExtra(LiveReceiver.EXTRA_TITLE, a.title).putExtra(LiveReceiver.EXTRA_BODY, a.body).putExtra(LiveReceiver.EXTRA_SOUND, a.sound)
                if (a.actions && controls.isNotEmpty()) i.putExtra(LiveReceiver.EXTRA_CONTROLS, JsonValues.stringify(controls.map { c -> JsonValues.parse(c.json()) }))
                i.putExtra(LiveReceiver.EXTRA_COLOR, doc.activity?.color ?: e.color)
            } ?: continue
            at(a.at, pi)
        }
        prefs.set(alertsKey(e.id), plan.joinToString("\n") { it.id }.ifEmpty { null })
    }

    private fun cancelAlerts(id: String) {
        val before = prefs.string(alertsKey(id))?.split("\n")?.filter { it.isNotEmpty() } ?: emptyList()
        for (a in before) alertIntent(id, a, PendingIntent.FLAG_NO_CREATE)?.let { alarms.cancel(it); it.cancel() }
        prefs.set(alertsKey(id), null)
    }

    private fun alertsKey(id: String) = "live.alerts.$id"

    /** The extensions that showed something here, so a sign-out ends them all. */
    private fun remember(id: String) {
        val known = prefs.string(KNOWN)?.split("\n")?.toSet() ?: emptySet()
        if (id !in known) prefs.set(KNOWN, (known + id).filter { it.isNotEmpty() }.joinToString("\n"))
    }

    /** Sign-out or another account: every activity, alert, wake-up and sound of this person goes. */
    fun endAll() {
        val known = (prefs.string(KNOWN)?.split("\n") ?: emptyList()).filter { it.isNotEmpty() } + docs.keys
        for (id in known.toSet()) {
            docs.remove(id)
            synchronized(tickers) { tickers.remove(id)?.cancel() }
            cancelAlerts(id)
            scheduleWake(id, null)
            LiveSoundService.stop(app, id)
            notifications.cancel(id)
        }
        synchronized(transports) { transports.clear() }
        prefs.set(KNOWN, null)
    }

    companion object {
        private const val KNOWN = "live.apps"
        // it holds the application's context only, which lives as long as the process
        @android.annotation.SuppressLint("StaticFieldLeak")
        @Volatile private var instance: LiveCenter? = null

        fun get(context: Context): LiveCenter = instance ?: synchronized(this) {
            instance ?: run {
                // started by an alarm or a notification action: the app's language and formats first
                if (CldrHolder.cldr == null) app.ownwing.app.Language.load(context.applicationContext)
                LiveCenter(context).also { instance = it }
            }
        }

        /** Whether [NotificationManager] will show this app's notifications. */
        fun enabled(context: Context): Boolean = androidx.core.app.NotificationManagerCompat.from(context).areNotificationsEnabled()
    }
}
