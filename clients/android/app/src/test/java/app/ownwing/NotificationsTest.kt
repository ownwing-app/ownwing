package app.ownwing

import app.ownwing.core.AppNotification
import app.ownwing.core.NotificationsRules
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneOffset

/** The notifications' rules every system shares (the design's references/notifications.md). */
class NotificationsTest {
    private val day = 86_400_000L
    /** Monday 2026-12-07, 09:00 UTC. */
    private val now = 1796634000000L
    private fun n(id: String, app: String, time: Long, read: Boolean = false) = AppNotification(id = id, app = app, title = id, time = time, read = read)

    @Test fun rows_by_day_then_by_app_in_the_order_of_their_newest() {
        val items = listOf(
            n("a", "files", now - 1000), n("b", "photos", now - 2000), n("c", "files", now - 3000),
            n("d", "photos", now - day), n("e", "ownwing", now - 3 * day),
        )
        val days = NotificationsRules.days(items, ZoneOffset.UTC, byApp = true)
        assertEquals(listOf(LocalDate.of(2026, 12, 7), LocalDate.of(2026, 12, 6), LocalDate.of(2026, 12, 4)), days.map { it.date })
        assertEquals(listOf("files", "photos"), days[0].groups.map { it.app })
        assertEquals(listOf("a", "c"), days[0].groups[0].items.map { it.id })
        // an app's own place: one group a day, no heading
        val place = NotificationsRules.days(items, ZoneOffset.UTC, byApp = false)
        assertEquals(listOf(null), place[0].groups.map { it.app })
        assertEquals(listOf("a", "b", "c"), place[0].groups[0].items.map { it.id })
    }

    @Test fun day_titles() {
        val today = LocalDate.of(2026, 12, 7)
        val f = { d: LocalDate, year: Boolean -> if (year) "$d y" else "$d" }
        assertEquals("Today", NotificationsRules.dayTitle(today, today, f))
        assertEquals("Yesterday", NotificationsRules.dayTitle(today.minusDays(1), today, f))
        assertEquals("2026-12-04", NotificationsRules.dayTitle(today.minusDays(3), today, f))
        assertEquals("2025-12-31 y", NotificationsRules.dayTitle(LocalDate.of(2025, 12, 31), today, f))
    }

    @Test fun the_badge() {
        assertEquals(null, NotificationsRules.badge(0))
        assertEquals("7", NotificationsRules.badge(7))
        assertEquals("99", NotificationsRules.badge(99))
        assertEquals("99+", NotificationsRules.badge(100))
    }

    @Test fun alerts_are_the_new_unread_ones_five_at_most() {
        val items = (1..8).map { n("n$it", "files", now + it * 1000L) } + n("old", "files", now - 1000) + n("seen", "files", now + 500, read = true)
        // the first look shows nothing: what was there before isn't news
        assertTrue(NotificationsRules.alerts(items, null).isEmpty)
        val b = NotificationsRules.alerts(items, now)
        assertEquals(listOf("n8", "n7", "n6", "n5", "n4"), b.shown.map { it.id })
        assertEquals(3, b.more)
        assertEquals(0, NotificationsRules.alerts(items.take(2), now).more)
        assertEquals(now + 8000, NotificationsRules.seen(items, now, now))
        assertEquals(now, NotificationsRules.seen(emptyList(), now, now + 5))
        assertEquals(now + 5, NotificationsRules.seen(emptyList(), null, now + 5))
    }
}
