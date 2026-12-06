package app.ownwing.calendar.ui

import app.ownwing.ui.extended
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingRow
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.calendar.CalBusy
import app.ownwing.calendar.CalDates
import app.ownwing.calendar.CalEventDraft
import app.ownwing.calendar.CalFind
import app.ownwing.calendar.CalFreeBusyPerson
import app.ownwing.calendar.CalMode
import app.ownwing.calendar.CalSearchItem
import app.ownwing.calendar.CalendarModel
import app.ownwing.core.t
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.FormColumn
import app.ownwing.ui.ModuleLook
import app.ownwing.core.ModuleID
import app.ownwing.ui.PimBar
import app.ownwing.ui.PimField
import app.ownwing.ui.OwnWingGroup
import kotlinx.coroutines.delay

/** Search inside Calendar: `GET /api/search`, a tap opens the event. */
@Composable
internal fun CalendarSearchScreen(app: AppModel, model: CalendarModel, go: CalGo) {
    val p = MaterialTheme.colorScheme
    var q by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<CalSearchItem>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    val run = rememberRunner { error = it }
    LaunchedEffect(q) {
        if (q.isBlank()) { hits = emptyList(); return@LaunchedEffect }
        delay(250)
        try { hits = model.search(q); error = null } catch (e: Exception) { error = e.sentence }
    }
    Column(Modifier.fillMaxSize()) {
        PimBar(t("android.calendar.search", "Search"), go.pop)
        FormColumn {
            error?.let { ErrorBanner(it, Modifier.padding(bottom = 12.dp)) }
            OwnWingGroup { PimField(q, { q = it }, t("android.calendar.search_events", "Search events")) }
            if (q.isNotBlank() && hits.isEmpty() && error == null) Text(t("android.calendar.search_none", "No events found."), color = p.onSurfaceVariant, modifier = Modifier.padding(16.dp))
            if (hits.isNotEmpty()) OwnWingGroup {
                hits.forEach { h ->
                    val day = CalFind.day(h, model.zone)
                    OwnWingRow(
                        h.title.ifEmpty { t("android.calendar.untitled", "Untitled") },
                        supporting = listOfNotNull(day?.let { CalFormat.dayYear(it) }, h.subtitle.takeIf { it.isNotEmpty() }).joinToString(" · ").ifEmpty { null },
                        onClick = { run({ val e = model.api.event(h.id); go.push(CalPlace.Detail(e)) }) {} },
                    )
                }
            }
        }
    }
}

/**
 * Who is free when: a row per invitee (and you) over the event's day, busy stretches filled and the
 * event's own time outlined, "Busy then" or "Free" (the web's `FreeBusy.tsx`, `GET /api/freebusy`).
 */
@Composable
internal fun FreeBusySection(me: String?, model: CalendarModel, d: CalEventDraft) {
    val p = MaterialTheme.colorScheme
    val people = (d.attendees + listOfNotNull(me)).distinct()
    var rows by remember { mutableStateOf<List<CalFreeBusyPerson>>(emptyList()) }
    val zone = d.zone
    val day = d.start.toLocalDate()
    LaunchedEffect(day, people, d.allDay) {
        if (d.attendees.isEmpty() || d.allDay) { rows = emptyList(); return@LaunchedEffect }
        rows = runCatching { model.api.freeBusy(CalDates.startOfDay(day, zone), CalDates.startOfDay(day.plusDays(1), zone), people) }.getOrDefault(emptyList())
    }
    if (d.attendees.isEmpty() || d.allDay || rows.isEmpty()) return
    val dayStart = CalDates.startOfDay(day, zone)
    val dayEnd = CalDates.startOfDay(day.plusDays(1), zone)
    val s = d.start.atZone(zone).toInstant()
    val e = d.end.atZone(zone).toInstant()
    OwnWingGroup(header = t("android.calendar.freebusy", "Availability")) {
        rows.forEach { r ->
            val bars = CalBusy.bars(r.busy, dayStart, dayEnd, zone)
            val clash = CalBusy.busyThen(r.busy, s, e, zone)
            val name = r.name.ifEmpty { model.people.firstOrNull { it.sub == r.sub }?.display ?: "" }
            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(name, color = p.onSurface, fontSize = 15.sp, modifier = Modifier.weight(1f))
                    Text(if (clash) t("android.calendar.busy_then", "Busy then") else t("android.calendar.free_then", "Free"), color = if (clash) p.error else MaterialTheme.extended.success, fontSize = 13.sp)
                }
                BoxWithConstraints(Modifier.fillMaxWidth().padding(top = 6.dp).height(10.dp).clip(RoundedCornerShape(3.dp)).background(p.surfaceContainerHigh)) {
                    val w = maxWidth
                    bars.forEach { b -> Box(Modifier.offset(x = w * b.from.toFloat()).width(w * (b.to - b.from).toFloat()).height(10.dp).background(p.primary.copy(alpha = 0.55f))) }
                    val f = ((s.epochSecond - dayStart.epochSecond).toDouble() / (dayEnd.epochSecond - dayStart.epochSecond)).coerceIn(0.0, 1.0)
                    val t2 = ((e.epochSecond - dayStart.epochSecond).toDouble() / (dayEnd.epochSecond - dayStart.epochSecond)).coerceIn(0.0, 1.0)
                    Box(Modifier.offset(x = w * f.toFloat()).width(w * (t2 - f).toFloat().coerceAtLeast(0.01f)).height(10.dp).border(1.5.dp, p.onSurface, RoundedCornerShape(2.dp)))
                }
            }
        }
    }
}
