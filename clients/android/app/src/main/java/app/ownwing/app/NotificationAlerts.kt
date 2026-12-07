package app.ownwing.app

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import androidx.core.app.NotificationCompat
import androidx.core.net.toUri
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import app.ownwing.R
import app.ownwing.core.ApiError
import app.ownwing.core.AppNotification
import app.ownwing.core.KeyValueStore
import app.ownwing.core.NotificationApp
import app.ownwing.core.NotificationList
import app.ownwing.core.NotificationsRules
import app.ownwing.core.OWNWING_APP
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import app.ownwing.core.Person
import app.ownwing.core.ServerSettings
import app.ownwing.core.notifications
import app.ownwing.core.t
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.util.concurrent.TimeUnit

/**
 * Alerts on this phone (decision 0019; the design's references/notifications.md § Alerts): no push service, so the
 * app asks OwnWing for what's new while it is open (every 60 s, [NotificationsCenter]) and with WorkManager every
 * 15 minutes in the background ([NotificationsWorker]), and shows each new unread notification as Android's own:
 * one channel per app (its name), at most five then one `{count} more notifications`, a tap opening it in the app.
 * The switch is this phone's (`Alerts on this device`), asked only from Settings › Notifications or the inbox's banner.
 */
object NotificationAlerts {
    /** The person wants alerts here: "1" on, "0" off, absent never chosen (the banner shows). */
    private const val WANTED = "ownwing.notifications.alerts"
    /** The inbox's banner was answered (`Turn on` or `Not now`): it never shows again. */
    private const val BANNER = "ownwing.notifications.banner"
    /** The newest time a look saw, per person: what the next look compares with. */
    private const val SEEN = "ownwing.notifications.seen."
    private const val WORK = "notifications-check"
    private const val CHANNEL = "notify."
    private const val SUMMARY_ID = 0x0157

    const val OPEN = "app.ownwing.notifications.OPEN"
    const val EXTRA_ID = "notification"
    const val EXTRA_APP = "app"
    const val EXTRA_URL = "url"

    private val looking = Mutex()

    fun wanted(prefs: KeyValueStore): Boolean = prefs.string(WANTED) == "1"
    fun chosen(prefs: KeyValueStore): Boolean = prefs.string(WANTED) != null
    fun bannerAnswered(prefs: KeyValueStore): Boolean = prefs.string(BANNER) != null || chosen(prefs)

    /** The system lets this app post (Android 13's permission, or the app's notifications not turned off in Settings). */
    fun granted(context: Context): Boolean {
        if (Build.VERSION.SDK_INT >= 33 && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return false
        return context.getSystemService(NotificationManager::class.java).areNotificationsEnabled()
    }

    /** Alerts show: wanted here and allowed by the system. */
    fun on(context: Context, prefs: KeyValueStore = Prefs(context)): Boolean = wanted(prefs) && granted(context)

    /** The person's choice; the background check follows it. */
    fun setWanted(context: Context, on: Boolean, prefs: KeyValueStore = Prefs(context)) {
        prefs.set(WANTED, if (on) "1" else "0")
        prefs.set(BANNER, "answered")
        schedule(context, prefs)
    }

    fun dismissBanner(prefs: KeyValueStore) = prefs.set(BANNER, "answered")

    /** The system's page for this app's notifications (after the system refused). */
    fun systemSettings(context: Context): Intent =
        Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /** The background check every 15 minutes while alerts are wanted and someone is signed in; else none. */
    fun schedule(context: Context, prefs: KeyValueStore = Prefs(context), signedIn: Boolean = true) {
        val wm = WorkManager.getInstance(context)
        if (!wanted(prefs) || !signedIn) { wm.cancelUniqueWork(WORK); return }
        wm.enqueueUniquePeriodicWork(
            WORK, ExistingPeriodicWorkPolicy.KEEP,
            PeriodicWorkRequestBuilder<NotificationsWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()).build(),
        )
    }

    /**
     * One look (the open app's poll, the background check): what's new since the last look as alerts, when they are
     * on. The first look of a person on this phone only remembers where it is. Returns OwnWing's answer.
     */
    suspend fun look(context: Context, id: OwnWingID, person: String, prefs: KeyValueStore = Prefs(context)): NotificationList = looking.withLock {
        val key = SEEN + person
        val seen = prefs.string(key)?.toLongOrNull()
        val list = id.notifications(since = seen, limit = NotificationsRules.PAGE)
        prefs.set(key, NotificationsRules.seen(list.items, seen, System.currentTimeMillis()).toString())
        if (on(context, prefs)) post(context, NotificationsRules.alerts(list.items, seen).let { it.shown to it.more }, list.apps)
        list
    }

    private fun channelOf(app: String) = CHANNEL + app

    /** One channel per app, named as the launcher names it (creating one again only renames it). */
    private fun channel(context: Context, app: String, name: String) {
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(channelOf(app), name, NotificationManager.IMPORTANCE_DEFAULT),
        )
    }

    private fun colorOf(hex: String?): Int? = hex?.takeIf { Regex("^#[0-9A-Fa-f]{6}$").matches(it) }?.let { (0xFF000000 or it.substring(1).toLong(16)).toInt() }

    /** Android's id for a notification (the same one replaces it; reading it in the app takes it away). */
    fun systemId(id: String): Int = ("notify:$id").hashCode()

    /** A tap: the app opens the notification ([id] null: the inbox). */
    private fun openIntent(context: Context, n: AppNotification?): PendingIntent {
        val i = Intent(context, MainActivity::class.java).setAction(OPEN).setData("ownwing-notification://open/${n?.id ?: "inbox"}".toUri())
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        if (n != null) i.putExtra(EXTRA_ID, n.id).putExtra(EXTRA_APP, n.app).putExtra(EXTRA_URL, n.url)
        return PendingIntent.getActivity(context, n?.let { systemId(it.id) } ?: SUMMARY_ID, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    private fun post(context: Context, batch: Pair<List<AppNotification>, Int>, apps: List<NotificationApp>) {
        val (shown, more) = batch
        if (shown.isEmpty()) return
        val manager = context.getSystemService(NotificationManager::class.java)
        fun name(app: String) = apps.firstOrNull { it.app == app }?.name?.takeIf { it.isNotEmpty() } ?: if (app == OWNWING_APP) "OwnWing" else app
        // oldest first, so the newest sits on top of the shade
        for (n in shown.reversed()) {
            channel(context, n.app, name(n.app))
            val b = NotificationCompat.Builder(context, channelOf(n.app))
                .setSmallIcon(R.drawable.ic_notify)
                .setContentTitle(t("android.notifications.alert_title", "{app}: {title}", mapOf("app" to name(n.app), "title" to n.title)))
                .setWhen(n.time).setShowWhen(true)
                .setAutoCancel(true)
                .setContentIntent(openIntent(context, n))
            n.body?.takeIf { it.isNotEmpty() }?.let { b.setContentText(it).setStyle(NotificationCompat.BigTextStyle().bigText(it)) }
            colorOf(apps.firstOrNull { it.app == n.app }?.color)?.let { b.setColor(it) }
            try { manager.notify(systemId(n.id), b.build()) } catch (_: SecurityException) {}
        }
        if (more > 0) {
            channel(context, OWNWING_APP, name(OWNWING_APP))
            val text = t("android.notifications.more", "{count, plural, one {# more notification} other {# more notifications}}", mapOf("count" to more))
            val b = NotificationCompat.Builder(context, channelOf(OWNWING_APP))
                .setSmallIcon(R.drawable.ic_notify).setContentTitle(text).setAutoCancel(true).setContentIntent(openIntent(context, null))
            try { manager.notify(SUMMARY_ID, b.build()) } catch (_: SecurityException) {}
        }
    }

    /** Read or cleared in the app: their alerts leave the shade. */
    fun dismiss(context: Context, ids: List<String>) {
        val manager = context.getSystemService(NotificationManager::class.java)
        for (id in ids) manager.cancel(systemId(id))
    }

    /** Everything read or cleared ([app] null: every app's): those alerts leave the shade (live activities stay). */
    fun dismissAll(context: Context, app: String? = null) {
        val manager = context.getSystemService(NotificationManager::class.java)
        for (s in manager.activeNotifications) {
            val ch = s.notification.channelId ?: continue
            if (ch.startsWith(CHANNEL) && (app == null || ch == channelOf(app) || s.id == SUMMARY_ID)) manager.cancel(s.tag, s.id)
        }
    }
}

/** The background look, every 15 minutes while alerts are on: OwnWing's session as the app stored it. */
class NotificationsWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val prefs = Prefs(applicationContext)
        if (!NotificationAlerts.on(applicationContext, prefs)) return Result.success()
        val person = prefs.string(AppModel.PERSON)?.let { runCatching { OwnWingJson.decodeFromString<Person>(it) }.getOrNull() }?.username ?: return Result.success()
        val id = app.ownwing.sync.SessionHolder.current ?: OwnWingID(ServerSettings(prefs).ownwingID ?: return Result.success(), SecureStore(applicationContext))
        if (!id.isSignedIn) return Result.success()
        return try {
            NotificationAlerts.look(applicationContext, id, person, prefs)
            Result.success()
        } catch (e: ApiError.Unauthorized) {
            Result.success()
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            Result.retry()
        }
    }
}
