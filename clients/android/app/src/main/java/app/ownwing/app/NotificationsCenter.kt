package app.ownwing.app

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.ownwing.core.NotificationList
import app.ownwing.core.notifications

/**
 * The counts the bells show (Home's, each module's place) and the open app's look every 60 s
 * ([NotificationAlerts.look]): what's new becomes alerts when they are on, and the open lists reload ([revision]).
 */
class NotificationsCenter(private val app: AppModel) {
    /** Unread across every app: Home's badge. */
    var unread by mutableIntStateOf(0)
        private set
    /** Unread per app id: a module's badge. */
    var byApp by mutableStateOf<Map<String, Int>>(emptyMap())
        private set
    /** Goes up when a look found something new: an open list asks again. */
    var revision by mutableIntStateOf(0)
        private set
    private var person: String? = null
    private var newest = 0L

    fun unread(appId: String?): Int = if (appId == null) unread else byApp[appId] ?: 0

    /** OwnWing's answer for every app (a look, the inbox's first page): the counts follow it. */
    fun counts(list: NotificationList) {
        unread = list.unread
        byApp = list.apps.associate { it.app to it.unread }
    }

    /** A list read or cleared something: the counts again, from OwnWing (one small ask). */
    suspend fun recount() {
        try { counts(app.ownwingID.notifications(limit = 0)) } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) {}
    }

    /** One look: counts, alerts, and a new [revision] when something newer arrived. Never fails. */
    suspend fun look(context: Context) {
        val who = app.person?.username ?: return
        if (who != person) { person = who; unread = 0; byApp = emptyMap(); newest = 0L }
        val list = try { NotificationAlerts.look(context, app.ownwingID, who) } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { return }
        counts(list)
        val top = list.items.maxOfOrNull { it.time } ?: 0L
        if (top > newest) { if (newest != 0L) revision++; newest = top }
    }
}
