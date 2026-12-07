package app.ownwing.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

// Notifications (packages/contracts/notifications/README.md, decision 0019): one feed in OwnWing that every app posts
// into. The inbox is the whole list, an app's own place the same list for that app (`app=`); the phone asks OwnWing
// directly with its access token, as Home's search does. Times are ms since 1970.

/** A link under a notification (`Try again`, `Open album`): opened the way the notification itself is. */
@Serializable
data class NotificationAction(val id: String = "", val title: String = "", val url: String = "")

/** One notification: [app] the client id that posted it (`ownwing` for OwnWing's own); [url] absolute on its app's origin. */
@Serializable
data class AppNotification(
    val id: String = "",
    val app: String = "",
    val kind: String = "",
    val title: String = "",
    val body: String? = null,
    val url: String? = null,
    val time: Long = 0,
    val read: Boolean = false,
    val actions: List<NotificationAction> = emptyList(),
)

/** An app present in the person's notifications: its launcher name, address and colour, and its unread count. */
@Serializable
data class NotificationApp(val app: String = "", val name: String = "", val url: String = "", val color: String? = null, val unread: Int = 0)

/** `GET /api/notifications`: newest first; [unread] counts the whole view, [next] the `before` of the next page. */
@Serializable
data class NotificationList(
    val items: List<AppNotification> = emptyList(),
    val unread: Int = 0,
    val apps: List<NotificationApp> = emptyList(),
    val next: Long? = null,
)

/** An app in Settings › Notifications, with its switch. */
@Serializable
data class NotificationAppSetting(val app: String = "", val name: String = "", val url: String = "", val color: String? = null, val on: Boolean = true)

/** `GET /api/notifications/settings`: every app that may notify the person, OwnWing's own first. */
@Serializable
data class NotificationSettings(val apps: List<NotificationAppSetting> = emptyList())

/** What `read` and `clear` answer: what stays unread in that view. */
@Serializable
data class UnreadCount(val unread: Int = 0)

/** OwnWing's own notifications (a new device, an agent connected) carry this app id. */
const val OWNWING_APP = "ownwing"

/** A day of the list, newest first: its [date], and its rows in [groups] (one per app in the inbox, one in an app's place). */
data class NotificationDay(val date: LocalDate, val groups: List<NotificationGroup>)

/** The rows of one app within a day (in an app's place, the day's rows with [app] null: no heading). */
data class NotificationGroup(val app: String?, val items: List<AppNotification>)

/** What is new to show as alerts: at most [NotificationsRules.MAX_ALERTS] notifications, and how many more there were. */
data class AlertBatch(val shown: List<AppNotification>, val more: Int) {
    val isEmpty: Boolean get() = shown.isEmpty()
}

/** The rules every system shares (the design's references/notifications.md), apart from Android so the JVM tests read them. */
object NotificationsRules {
    /** A page of the list. */
    const val PAGE = 50
    /** Alerts shown at once; past it, one `{count} more notifications`. */
    const val MAX_ALERTS = 5
    /** How often an open app asks for what's new. */
    const val POLL_MS = 60_000L

    /**
     * The rows by day (newest first), and within a day by app when [byApp] (the inbox): groups ordered by their newest
     * one, each row keeping the list's order (newest first).
     */
    fun days(items: List<AppNotification>, zone: ZoneId, byApp: Boolean): List<NotificationDay> {
        val days = LinkedHashMap<LocalDate, MutableList<AppNotification>>()
        for (n in items.sortedByDescending { it.time }) days.getOrPut(Instant.ofEpochMilli(n.time).atZone(zone).toLocalDate()) { mutableListOf() } += n
        return days.map { (date, rows) ->
            val groups = if (!byApp) listOf(NotificationGroup(null, rows))
            else {
                val by = LinkedHashMap<String, MutableList<AppNotification>>()
                for (n in rows) by.getOrPut(n.app) { mutableListOf() } += n
                by.map { (app, list) -> NotificationGroup(app, list) }
            }
            NotificationDay(date, groups)
        }
    }

    /** A day's heading: `Today`, `Yesterday`, else [formatDate] (weekday, day and month; the year only when it isn't this year). */
    fun dayTitle(date: LocalDate, today: LocalDate, formatDate: (LocalDate, Boolean) -> String): String = when (date) {
        today -> t("android.notifications.today", "Today")
        today.minusDays(1) -> t("android.notifications.yesterday", "Yesterday")
        else -> formatDate(date, date.year != today.year)
    }

    /** The bell's badge: nothing at 0, `99+` above 99. */
    fun badge(count: Int): String? = when {
        count <= 0 -> null
        count > 99 -> "99+"
        else -> count.toString()
    }

    /**
     * What becomes alerts after a look: the unread ones newer than [seen] (the newest time an earlier look showed),
     * the newest [MAX_ALERTS] of them, the rest counted. Nothing on the first look ([seen] null): what was there
     * before the phone looked isn't news.
     */
    fun alerts(items: List<AppNotification>, seen: Long?): AlertBatch {
        if (seen == null) return AlertBatch(emptyList(), 0)
        val fresh = items.filter { !it.read && it.time > seen }.sortedByDescending { it.time }
        return AlertBatch(fresh.take(MAX_ALERTS), (fresh.size - MAX_ALERTS).coerceAtLeast(0))
    }

    /** The newest time the phone has now seen: what [alerts] compares the next look with. */
    fun seen(items: List<AppNotification>, before: Long?, now: Long): Long =
        maxOf(before ?: now, items.maxOfOrNull { it.time } ?: 0L)
}

private fun idsBody(ids: List<String>?, app: String?) = buildJsonObject {
    if (ids != null) put("ids", JsonArray(ids.map { JsonPrimitive(it) }))
    if (app != null) put("app", app)
}

/** The person's notifications: every app's ([app] null, the inbox) or one app's (its place); [limit] 0 asks only the counts. */
suspend fun OwnWingID.notifications(app: String? = null, since: Long? = null, before: Long? = null, limit: Int? = null): NotificationList {
    val q = listOfNotNull(
        app?.let { "app=${java.net.URLEncoder.encode(it, "UTF-8")}" }, since?.let { "since=$it" }, before?.let { "before=$it" }, limit?.let { "limit=$it" },
    ).joinToString("&")
    return data(call("GET", "/api/notifications" + if (q.isEmpty()) "" else "?$q"))
}

/** Marks [ids] read (null: all of [app], or of every app); what stays unread in that view. */
suspend fun OwnWingID.markNotificationsRead(ids: List<String>? = null, app: String? = null): Int =
    data<UnreadCount>(call("POST", "/api/notifications/read", idsBody(ids, app))).unread

/** Removes [ids] for good (null: all of [app], or of every app); what stays unread in that view. */
suspend fun OwnWingID.clearNotifications(ids: List<String>? = null, app: String? = null): Int =
    data<UnreadCount>(call("POST", "/api/notifications/clear", idsBody(ids, app))).unread

/** Settings › Notifications: every app with its switch. */
suspend fun OwnWingID.notificationSettings(): NotificationSettings = data(call("GET", "/api/notifications/settings"))

/** Turns one app's notifications on or off for this person, on every system; the list again. */
suspend fun OwnWingID.setNotificationsOn(app: String, on: Boolean): NotificationSettings =
    data(call("PUT", "/api/notifications/settings", buildJsonObject { put("app", app); put("on", on) }))
