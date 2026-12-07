package app.ownwing.adaptive.live

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.ownwing.adaptive.doc.JsonValues
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * What a live activity does with the app in the background (README § 2.2): a control tapped in the shade or on the lock
 * screen (the call as the person, then the document again), an alert's time, a `refreshAt`. Not exported: only this app's
 * own notifications and alarms reach it.
 */
class LiveReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra(EXTRA_APP) ?: return
        val center = LiveCenter.get(context)
        val pending = goAsync()
        center.scope.launch {
            try {
                // a receiver has about ten seconds
                withTimeoutOrNull(9_000) {
                    when (intent.action) {
                        CONTROL -> {
                            intent.getIntExtra(EXTRA_DISMISS, 0).takeIf { it != 0 }?.let { center.notifications.dismiss(it) }
                            LiveControl.fromJson(intent.getStringExtra(EXTRA_CONTROL))?.let { center.control(id, it) }
                        }
                        ALERT -> {
                            val alertId = intent.getStringExtra(EXTRA_ALERT) ?: return@withTimeoutOrNull
                            val controls = (runCatching { JsonValues.parse(intent.getStringExtra(EXTRA_CONTROLS) ?: "[]") }.getOrNull() as? List<*>)
                                ?.mapNotNull { LiveDocuments.control(it) } ?: emptyList()
                            val e = center.entry(id)
                            center.notifications.alert(
                                id, alertId, intent.getStringExtra(EXTRA_TITLE) ?: return@withTimeoutOrNull, intent.getStringExtra(EXTRA_BODY),
                                intent.getBooleanExtra(EXTRA_SOUND, true), controls, intent.getStringExtra(EXTRA_COLOR), center.notifications.openIntent(id, e?.ui?.entry),
                            )
                        }
                        WAKE -> center.fetch(id)
                    }
                }
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        const val CONTROL = "app.ownwing.live.CONTROL"
        const val ALERT = "app.ownwing.live.ALERT"
        const val WAKE = "app.ownwing.live.WAKE"
        const val EXTRA_APP = "app"
        const val EXTRA_CONTROL = "control"
        const val EXTRA_CONTROLS = "controls"
        const val EXTRA_DISMISS = "dismiss"
        const val EXTRA_ALERT = "alert"
        const val EXTRA_TITLE = "title"
        const val EXTRA_BODY = "body"
        const val EXTRA_SOUND = "sound"
        const val EXTRA_COLOR = "color"
    }
}
