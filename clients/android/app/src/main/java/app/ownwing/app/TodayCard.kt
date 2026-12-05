package app.ownwing.app

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.testTag
import app.ownwing.calendar.TodayFeed
import app.ownwing.calendar.TodayLine
import app.ownwing.calendar.Today
import app.ownwing.calendar.ui.CalFormat
import app.ownwing.core.ModuleID
import app.ownwing.core.t
import app.ownwing.ui.SettingsIcon
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.parseHex
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import java.time.Instant
import java.time.ZoneId

/** What the hub's Today card reads: Calendar's and Reminders' `GET /api/today`, each when it is connected. */
suspend fun AppModel.loadToday(): List<TodayLine> = coroutineScope {
    val calendarFeed = async { if (connected[ModuleID.CALENDAR] == true) runCatching { calendar.today() }.getOrNull() else null }
    val remindersFeed = async { if (connected[ModuleID.REMINDERS] == true) runCatching { reminders.calendar.today() }.getOrNull() else null }
    val feeds = listOfNotNull(calendarFeed.await()?.let { TodayFeed("calendar", it.items) }, remindersFeed.await()?.let { TodayFeed("reminders", it.items) })
    Today.lines(feeds)
}

/** The next events and the reminders due, from Calendar and Reminders (the iPhone's hub Today card), as a segmented group. */
@Composable
fun TodayGroup(lines: List<TodayLine>, open: (ModuleID) -> Unit, modifier: Modifier = Modifier) {
    val p = MaterialTheme.colorScheme
    val zone = ZoneId.systemDefault()
    OwnWingGroup(header = t("android.hub.today", "Today"), modifier = modifier.testTag("hub.today")) {
        lines.forEach { line ->
            val i = line.item
            val color = parseHex(i.color, p.primary)
            OwnWingRow(
                i.title, supporting = i.subtitle?.takeIf { it.isNotEmpty() },
                icon = { SettingsIcon(if (i.isReminder) Sym.TaskAlt else Sym.Event, color, if (color.luminance() > 0.5f) Color.Black else Color.White) },
                trailing = {
                    Text(
                        whenText(line, zone), style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"), color = if (line.overdue) p.error else p.onSurfaceVariant,
                    )
                },
                onClick = { ModuleID.of(line.app)?.let(open) },
            )
        }
    }
}

private fun whenText(line: TodayLine, zone: ZoneId): String {
    val i = line.item
    if (line.overdue) return t("android.hub.today.overdue", "Overdue")
    if (i.isAllDay) return t("android.hub.today.all_day", "All day")
    val ms = i.time ?: return t("android.hub.today.today", "Today")
    return CalFormat.time(Instant.ofEpochMilli(ms.toLong()), zone)
}
