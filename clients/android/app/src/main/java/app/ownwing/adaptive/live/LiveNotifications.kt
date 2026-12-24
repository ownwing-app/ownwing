package app.ownwing.adaptive.live

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import androidx.compose.ui.graphics.toArgb
import androidx.core.app.NotificationCompat
import androidx.core.net.toUri
import app.ownwing.R
import app.ownwing.adaptive.Durations
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.app.MainActivity
import app.ownwing.core.AppEntry
import app.ownwing.core.I18n
import app.ownwing.core.t
import app.ownwing.ui.Brand

/**
 * How a live activity looks on Android (README § 2.2): an ongoing notification in its own quiet channel, on the lock screen,
 * with a counting chronometer, a progress bar from `total` and the controls as actions; and the alerts, in a channel that
 * makes a sound. Android 16 and later are asked to promote it (the status bar chip, the top of the lock screen).
 */
class LiveNotifications(private val context: Context) {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)

    /** The two channels, named in the person's language (creating one again only renames it). */
    fun channels() {
        val live = NotificationChannel(CHANNEL_LIVE, t("android.live.channel", "Live activities"), NotificationManager.IMPORTANCE_LOW).apply {
            description = t("android.live.channel_about", "A timer or a task that runs in an app, with its controls.")
            setSound(null, null)
            enableVibration(false)
            setShowBadge(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        val alerts = NotificationChannel(CHANNEL_ALERTS, t("android.live.alerts_channel", "Alerts"), NotificationManager.IMPORTANCE_HIGH).apply {
            description = t("android.live.alerts_about", "When a timer ends or something needs you.")
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        manager.createNotificationChannels(listOf(live, alerts))
    }

    private fun colorOf(hex: String?): Int? = hex?.takeIf { Regex("^#[0-9A-Fa-f]{6}$").matches(it) }?.let { (0xFF000000 or it.substring(1).toLong(16)).toInt() }

    /** Opens the activity's `open` screen (else the extension's first) in the app. */
    fun openIntent(id: String, path: String?): PendingIntent {
        val i = Intent(context, MainActivity::class.java).setAction(MainActivity.OPEN_LIVE).setData("ownwing-live://open/${Uri.encode(id)}".toUri())
            .putExtra(MainActivity.EXTRA_APP, id).putExtra(MainActivity.EXTRA_PATH, path).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        return PendingIntent.getActivity(context, LiveMath.code("open:$id"), i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    /** A control as a broadcast to [LiveReceiver]: it runs without opening the app, from the shade or the lock screen. */
    fun controlIntent(id: String, c: LiveControl, dismiss: Int? = null): PendingIntent {
        val i = Intent(context, LiveReceiver::class.java).setAction(LiveReceiver.CONTROL)
            .setData("ownwing-live://control/${Uri.encode(id)}/${Uri.encode(c.id)}${dismiss?.let { "/$it" } ?: ""}".toUri())
            .putExtra(LiveReceiver.EXTRA_APP, id).putExtra(LiveReceiver.EXTRA_CONTROL, c.json())
        dismiss?.let { i.putExtra(LiveReceiver.EXTRA_DISMISS, it) }
        return PendingIntent.getBroadcast(context, LiveMath.code("control:$id:${c.id}:${dismiss ?: 0}"), i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    /** The ongoing notification of [a] at [now]. */
    fun ongoing(e: AppEntry, a: LiveActivity, now: Long): Notification {
        channels()
        val color = colorOf(a.color) ?: colorOf(e.color) ?: DEFAULT_COLOR
        val b = Notification.Builder(context, CHANNEL_LIVE)
            .setSmallIcon(R.drawable.ic_live_timer)
            .setContentTitle(a.title)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_PROGRESS)
            .setColor(color)
            .setContentIntent(openIntent(e.id, a.open ?: e.ui?.entry))
        // a promoted notification can't be colorized (Android 16's rule); below it the tint fills the notification while it is a service's
        if (Build.VERSION.SDK_INT < 36) b.setColorized(true)
        val t = a.timer
        val chrono = LiveMath.chronometerWhen(t, now)
        when {
            t != null && chrono != null -> {
                b.setShowWhen(true).setWhen(chrono).setUsesChronometer(true).setChronometerCountDown(t.countdown)
                a.subtitle?.let { b.setContentText(it) }
            }
            t != null -> {
                val value = CldrHolder.cldr?.let { Durations.format(LiveMath.shown(t, now), "auto", I18n.locale, it) } ?: ""
                b.setShowWhen(false).setContentText(if (t.running) value else t("android.live.paused", "Paused · {time}", mapOf("time" to value)))
                a.subtitle?.let { b.setSubText(it) }
            }
            else -> { b.setShowWhen(false); a.subtitle?.let { b.setContentText(it) } }
        }
        val progress = LiveMath.progress(t, now)
        if (Build.VERSION.SDK_INT >= 36) {
            promoted(b, progress, color)
        } else if (progress != null) {
            b.setProgress(PROGRESS_MAX, (progress * PROGRESS_MAX).toInt(), false)
        }
        for (c in a.actions) {
            b.addAction(Notification.Action.Builder(Icon.createWithResource(context, R.drawable.ic_live_timer), c.label, controlIntent(e.id, c)).build())
        }
        return b.build()
    }

    /** Android 16: the progress as a ProgressStyle; from 16 QPR2 (36.1) it asks for the promoted look (the status bar chip with the counter). */
    @androidx.annotation.RequiresApi(36)
    private fun promoted(b: Notification.Builder, progress: Double?, color: Int) {
        if (Build.VERSION.SDK_INT_FULL >= Build.VERSION_CODES_FULL.BAKLAVA_1) b.setRequestPromotedOngoing(true)
        if (progress != null) b.setStyle(Notification.ProgressStyle().setStyledByProgress(true).addProgressSegment(Notification.ProgressStyle.Segment(PROGRESS_MAX).setColor(color)).setProgress((progress * PROGRESS_MAX).toInt()))
    }

    fun post(id: String, n: Notification) {
        if (!LiveCenter.enabled(context)) return
        try { manager.notify(ongoingId(id), n) } catch (_: SecurityException) {}
    }

    fun cancel(id: String) = manager.cancel(ongoingId(id))

    /** An alert at its time: a heads-up notification with a sound (unless `sound: false`), and the controls when it carries them. */
    fun alert(id: String, alertId: String, title: String, body: String?, sound: Boolean, controls: List<LiveControl>, color: String?, open: PendingIntent) {
        if (!LiveCenter.enabled(context)) return
        channels()
        val nid = alertNotificationId(id, alertId)
        val b = NotificationCompat.Builder(context, CHANNEL_ALERTS)
            .setSmallIcon(R.drawable.ic_live_timer)
            .setContentTitle(title)
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setSilent(!sound)
            .setContentIntent(open)
        body?.let { b.setContentText(it).setStyle(NotificationCompat.BigTextStyle().bigText(it)) }
        colorOf(color)?.let { b.setColor(it) }
        for (c in controls.take(LiveDocuments.MAX_ACTIONS)) b.addAction(0, c.label, controlIntent(id, c, dismiss = nid))
        try { manager.notify(nid, b.build()) } catch (_: SecurityException) {}
    }

    fun dismiss(notificationId: Int) = manager.cancel(notificationId)

    companion object {
        const val CHANNEL_LIVE = "live"
        const val CHANNEL_ALERTS = "alerts"
        const val PROGRESS_MAX = 1000
        /** OwnWing's blue, when neither the activity nor the extension names a colour. */
        val DEFAULT_COLOR = Brand.blue.day.toArgb()
        fun ongoingId(id: String) = LiveMath.code("live:$id")
        fun alertNotificationId(id: String, alertId: String) = LiveMath.code("alert:$id:$alertId")
    }
}
