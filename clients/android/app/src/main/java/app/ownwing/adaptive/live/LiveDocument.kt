package app.ownwing.adaptive.live

import app.ownwing.adaptive.TimerMath
import app.ownwing.adaptive.TimerSpec
import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.net.Paths

/**
 * The live document (packages/contracts/ui/README.md § 2.2): what an extension's `ui.live` path answers, shown outside the
 * app (Android: an ongoing notification, alerts, a focus sound). Plain data, never expressions. Pure Kotlin, tested on the JVM.
 */
data class LiveDocument(val activity: LiveActivity?, val alerts: List<LiveAlert>, val refreshAt: Long?)

data class LiveActivity(
    val id: String,
    val title: String,
    val subtitle: String?,
    val icon: String,
    /** `#RRGGBB`, or null: the extension's colour */
    val color: String?,
    val timer: LiveTimer?,
    val actions: List<LiveControl>,
    /** the screen a tap opens; null: the manifest's `ui.entry` */
    val open: String?,
    /** `white`, `pink`, `brown`, `tick` or null */
    val sound: String?,
    /** 0 to 1 */
    val volume: Double,
)

/** A counter with the `timer` block's arithmetic (§ 4.7), instants in epoch ms; [total] what a full round is, null when not given. */
data class LiveTimer(val since: Long?, val until: Long?, val running: Boolean, val base: Double, val total: Double?) {
    val countdown: Boolean get() = until != null
    fun spec() = TimerSpec(countdown, until ?: since, running, base)
}

/** A control: the platform calls [path] on the extension with [method] and [body] (JSON), as the person. */
data class LiveControl(val id: String, val label: String, val icon: String?, val path: String, val method: String, val body: Any?) {
    /** The control as JSON, to ride in a notification action's intent. */
    fun json(): String = JsonValues.stringify(linkedMapOf("id" to id, "label" to label, "icon" to icon, "path" to path, "method" to method, "body" to body))

    companion object {
        fun fromJson(text: String?): LiveControl? = text?.let { runCatching { LiveDocuments.control(JsonValues.parse(it)) }.getOrNull() }
    }
}

data class LiveAlert(val id: String, val at: Long, val title: String, val body: String?, val sound: Boolean, val actions: Boolean)

object LiveDocuments {
    const val VERSION = 1
    /** The activity's JSON budget (the iPhone's Live Activity), § 2.2 Limits. */
    const val MAX_ACTIVITY_BYTES = 4096
    const val MAX_ACTIONS = 3
    const val MAX_ALERTS = 16
    val SOUNDS = setOf("white", "pink", "brown", "tick")
    val METHODS = setOf("POST", "PUT", "PATCH", "DELETE")
    private val ACTIVITY_ID = Regex("^[a-z][A-Za-z0-9_-]{0,63}$")
    private val CONTROL_ID = Regex("^[a-z][A-Za-z0-9_]{0,63}$")
    private val ALERT_ID = Regex("^[A-Za-z0-9_.:-]{1,64}$")

    /**
     * Reads a live document; null when it is not one this app reads (not JSON, no `version`, a newer version), which the
     * caller treats as a failed fetch (what is shown stays). Inside it, a part that is invalid is dropped, never fatal:
     * an activity without its `id` or `title` (or beyond 4 KB) is none, a control or an alert without its required keys is skipped.
     */
    fun parse(text: String): LiveDocument? {
        val root = try { JsonValues.parse(text) } catch (_: Exception) { return null } as? Map<*, *> ?: return null
        val version = (root["version"] as? Double)?.toInt() ?: return null
        if (version > VERSION || version < 1) return null
        val activity = (root["activity"] as? Map<*, *>)?.let { a ->
            if (JsonValues.stringify(a).toByteArray().size > MAX_ACTIVITY_BYTES) null else activity(a)
        }
        val alerts = (root["alerts"] as? List<*>)?.mapNotNull { alert(it) }?.distinctBy { it.id }?.take(MAX_ALERTS) ?: emptyList()
        val refreshAt = (root["refreshAt"] as? Double)?.takeIf { it.isFinite() && it > 0 }?.toLong()
        return LiveDocument(activity, alerts, refreshAt)
    }

    private fun text(v: Any?, max: Int): String? = (v as? String)?.takeIf { it.isNotBlank() }?.let { s ->
        if (s.codePointCount(0, s.length) <= max) s else s.substring(0, s.offsetByCodePoints(0, max))
    }

    private fun epoch(v: Any?): Long? = (v as? Double)?.takeIf { it.isFinite() && it >= 0 }?.toLong()

    private fun activity(a: Map<*, *>): LiveActivity? {
        val id = (a["id"] as? String)?.takeIf { ACTIVITY_ID.matches(it) } ?: return null
        val title = text(a["title"], 80) ?: return null
        val color = (a["color"] as? String)?.takeIf { Regex("^#[0-9A-Fa-f]{6}$").matches(it) }
        val actions = (a["actions"] as? List<*>)?.mapNotNull { control(it) }?.distinctBy { it.id }?.take(MAX_ACTIONS) ?: emptyList()
        val open = (a["open"] as? String)?.takeIf { Paths.valid(it) }
        val sound = (a["sound"] as? String)?.takeIf { it in SOUNDS }
        val volume = (a["volume"] as? Double)?.takeIf { it.isFinite() }?.coerceIn(0.0, 1.0) ?: 0.5
        return LiveActivity(id, title, text(a["subtitle"], 120), (a["icon"] as? String)?.takeIf { it.isNotEmpty() } ?: "timer", color, timer(a["timer"]), actions, open, sound, volume)
    }

    private fun timer(v: Any?): LiveTimer? {
        val t = v as? Map<*, *> ?: return null
        val since = epoch(t["since"]); val until = epoch(t["until"])
        // exactly one of `since` and `until`
        if ((since == null) == (until == null)) return null
        val base = (t["base"] as? Double)?.takeIf { it.isFinite() }?.coerceAtLeast(0.0) ?: 0.0
        val total = (t["total"] as? Double)?.takeIf { it.isFinite() && it > 0 }
        return LiveTimer(since, until, t["running"] as? Boolean ?: true, base, total)
    }

    internal fun control(v: Any?): LiveControl? {
        val c = v as? Map<*, *> ?: return null
        val id = (c["id"] as? String)?.takeIf { CONTROL_ID.matches(it) } ?: return null
        val label = text(c["label"], 80) ?: return null
        val path = (c["path"] as? String)?.takeIf { Paths.valid(it) && it.length <= 2000 } ?: return null
        val method = when (val m = c["method"]) { null -> "POST"; is String -> m.uppercase().takeIf { it in METHODS } ?: return null; else -> return null }
        return LiveControl(id, label, c["icon"] as? String, path, method, c["body"])
    }

    private fun alert(v: Any?): LiveAlert? {
        val a = v as? Map<*, *> ?: return null
        val id = (a["id"] as? String)?.takeIf { ALERT_ID.matches(it) } ?: return null
        val at = epoch(a["at"]) ?: return null
        val title = text(a["title"], 80) ?: return null
        return LiveAlert(id, at, title, text(a["body"], 240), a["sound"] as? Boolean ?: true, a["actions"] as? Boolean ?: false)
    }
}

/** What the platform makes of a live document at an instant: the counter, the progress, the sound, the alarms. */
object LiveMath {
    /** The counter's value now (ms), rounded as the `timer` block's `auto` format rounds it. */
    fun shown(t: LiveTimer, now: Long): Double = TimerMath.shown(t.spec(), now, "auto")

    /** A countdown that has reached its end: it shows 0 until the next fetch. */
    fun ended(t: LiveTimer, now: Long): Boolean = t.countdown && t.running && (t.until ?: 0) <= now

    /** Whether the counter moves now (a running count up, or a running countdown before its end). */
    fun ticking(t: LiveTimer?, now: Long): Boolean = t != null && t.running && !ended(t, now)

    /**
     * The instant a system `Chronometer` counts from (`setWhen`), while it ticks: a countdown's `until`; a count up's
     * `since - base` (so it shows `base + now - since`). Null: it doesn't tick, the value is shown as text.
     */
    fun chronometerWhen(t: LiveTimer?, now: Long): Long? {
        if (t == null || !ticking(t, now)) return null
        return if (t.countdown) t.until else (t.since ?: return null) - t.base.toLong()
    }

    /** How far along a round is, 0 to 1 (a countdown's elapsed part, a count up's value), from `total`; null without one. */
    fun progress(t: LiveTimer?, now: Long): Double? {
        val total = t?.total ?: return null
        val v = TimerMath.millis(t.spec(), now)
        val done = if (t.countdown) total - v else v
        return (done / total).coerceIn(0.0, 1.0)
    }

    /** The focus sound to make now: the activity's, only while its timer ticks (paused, ended or no timer: silence). */
    fun sound(a: LiveActivity?, now: Long): String? = a?.sound?.takeIf { ticking(a.timer, now) }

    /** The alerts to schedule: those still ahead, at most 16, by time. */
    fun alerts(doc: LiveDocument, now: Long): List<LiveAlert> = doc.alerts.filter { it.at > now }.sortedBy { it.at }.take(LiveDocuments.MAX_ALERTS)

    /**
     * When to fetch again by itself: `refreshAt`, or a running countdown's end when it comes first (so the counter that
     * reached 0 is drawn still, and the next round shows); null: nothing ahead.
     */
    fun nextWake(doc: LiveDocument, now: Long): Long? {
        val end = doc.activity?.timer?.takeIf { it.countdown && it.running }?.until?.takeIf { it > now }
        val refresh = doc.refreshAt?.takeIf { it > now }
        return listOfNotNull(end, refresh).minOrNull()
    }

    /** A stable number for a notification or a request code from a name (`live:<extension>`). */
    fun code(name: String): Int = name.hashCode() and 0x7fffffff
}

/**
 * `env.notifications` (README § 8.3) on Android: `granted` when notifications show; below Android 13 they are on unless the
 * person turned them off (`denied`); from 13 the permission is asked once: `default` before, `denied` after a no.
 */
object NotificationStatus {
    fun of(sdk: Int, enabled: Boolean, asked: Boolean, supported: Boolean = true): String = when {
        !supported -> "unsupported"
        enabled -> "granted"
        sdk >= 33 && !asked -> "default"
        else -> "denied"
    }
}
