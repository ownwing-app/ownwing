package app.ownwing

import app.cash.paparazzi.Paparazzi
import app.ownwing.calendar.CalMode
import com.android.resources.LayoutDirection
import org.junit.Rule
import org.junit.Test

/** Calendar, Reminders and Contacts as pictures in `app/src/test/snapshots/images/`; look at them after changing those modules. */
class PimLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PimShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun calendarMonth() = paparazzi.snapshot("calendar_month_light") { PimShots.CalendarHome(false, CalMode.MONTH) }
    @Test fun calendarWeek() = paparazzi.snapshot("calendar_week_light") { PimShots.CalendarHome(false, CalMode.WEEK) }
    @Test fun calendarAgenda() = paparazzi.snapshot("calendar_agenda_light") { PimShots.CalendarHome(false, CalMode.LIST) }
    @Test fun calendarDetail() = paparazzi.snapshot("calendar_detail_light") { PimShots.CalendarDetail(false) }
    @Test fun calendarEditor() = paparazzi.snapshot("calendar_editor_light") { PimShots.CalendarEditor(false) }
    @Test fun remindersHome() = paparazzi.snapshot("reminders_home_light") { PimShots.RemindersHomePage(false) }
    @Test fun remindersToday() = paparazzi.snapshot("reminders_today_light") { PimShots.RemindersToday(false, 2) }
    @Test fun remindersTodayDone() = paparazzi.snapshot("reminders_today_done_light") { PimShots.RemindersToday(false, 5) }
    @Test fun remindersList() = paparazzi.snapshot("reminders_list_light") { PimShots.RemindersListPage(false) }
    @Test fun contactsList() = paparazzi.snapshot("contacts_list_light") { PimShots.ContactsListPage(false) }
    @Test fun contactsDetail() = paparazzi.snapshot("contacts_detail_light") { PimShots.ContactsDetailPage(false) }
    @Test fun contactsEditor() = paparazzi.snapshot("contacts_editor_light") { PimShots.ContactsEditorPage(false) }
    @Test fun contactsScroller() = paparazzi.snapshot("contacts_scroller_light") { PimShots.ContactsListPage(false, scrolling = true) }
    @Test fun calendarFabMenu() = paparazzi.snapshot("calendar_fab_menu_light") { PimShots.CalendarHome(false, CalMode.MONTH, menuOpen = true) }
    @Test fun remindersEditor() = paparazzi.snapshot("reminders_editor_light") { PimShots.ReminderEditorPage(false) }
}

class PimDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PimShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun calendarMonth() = paparazzi.snapshot("calendar_month_dark") { PimShots.CalendarHome(true, CalMode.MONTH) }
    @Test fun calendarWeek() = paparazzi.snapshot("calendar_week_dark") { PimShots.CalendarHome(true, CalMode.WEEK) }
    @Test fun calendarDetail() = paparazzi.snapshot("calendar_detail_dark") { PimShots.CalendarDetail(true) }
    @Test fun calendarAgenda() = paparazzi.snapshot("calendar_agenda_dark") { PimShots.CalendarHome(true, CalMode.LIST) }
    @Test fun calendarEditor() = paparazzi.snapshot("calendar_editor_dark") { PimShots.CalendarEditor(true) }
    @Test fun remindersHome() = paparazzi.snapshot("reminders_home_dark") { PimShots.RemindersHomePage(true) }
    @Test fun remindersToday() = paparazzi.snapshot("reminders_today_dark") { PimShots.RemindersToday(true, 2) }
    @Test fun remindersTodayDone() = paparazzi.snapshot("reminders_today_done_dark") { PimShots.RemindersToday(true, 5) }
    @Test fun remindersList() = paparazzi.snapshot("reminders_list_dark") { PimShots.RemindersListPage(true) }
    @Test fun contactsList() = paparazzi.snapshot("contacts_list_dark") { PimShots.ContactsListPage(true) }
    @Test fun contactsDetail() = paparazzi.snapshot("contacts_detail_dark") { PimShots.ContactsDetailPage(true) }
    @Test fun contactsEditor() = paparazzi.snapshot("contacts_editor_dark") { PimShots.ContactsEditorPage(true) }
    @Test fun remindersEditor() = paparazzi.snapshot("reminders_editor_dark") { PimShots.ReminderEditorPage(true) }
    @Test fun calendarFabMenu() = paparazzi.snapshot("calendar_fab_menu_dark") { PimShots.CalendarHome(true, CalMode.MONTH, menuOpen = true) }
}

class PimLargeFontShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PimShots.phone.copy(fontScale = 2f), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun calendarMonth() = paparazzi.snapshot("calendar_month_font200") { PimShots.CalendarHome(false, CalMode.MONTH) }
    @Test fun calendarDetail() = paparazzi.snapshot("calendar_detail_font200") { PimShots.CalendarDetail(false) }
    @Test fun remindersHome() = paparazzi.snapshot("reminders_home_font200") { PimShots.RemindersHomePage(false) }
    @Test fun remindersList() = paparazzi.snapshot("reminders_list_font200") { PimShots.RemindersListPage(false) }
    @Test fun contactsList() = paparazzi.snapshot("contacts_list_font200") { PimShots.ContactsListPage(false) }
    @Test fun contactsDetail() = paparazzi.snapshot("contacts_detail_font200") { PimShots.ContactsDetailPage(false) }
}

class PimArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PimShots.phone.copy(locale = "ar", layoutDirection = LayoutDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun calendarMonth() = paparazzi.snapshot("calendar_month_arabic_rtl") { PimShots.CalendarHome(false, CalMode.MONTH, rtl = true) }
    @Test fun calendarDetail() = paparazzi.snapshot("calendar_detail_arabic_rtl") { PimShots.CalendarDetail(false, rtl = true) }
    @Test fun remindersHome() = paparazzi.snapshot("reminders_home_arabic_rtl") { PimShots.RemindersHomePage(false, rtl = true) }
    @Test fun remindersList() = paparazzi.snapshot("reminders_list_arabic_rtl") { PimShots.RemindersListPage(false, rtl = true) }
    @Test fun contactsList() = paparazzi.snapshot("contacts_list_arabic_rtl") { PimShots.ContactsListPage(false, rtl = true) }
    @Test fun contactsDetail() = paparazzi.snapshot("contacts_detail_arabic_rtl") { PimShots.ContactsDetailPage(false, rtl = true) }
}

class PimWideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PimShots.wide, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun calendarMonth() = paparazzi.snapshot("calendar_month_wide") { PimShots.CalendarHome(false, CalMode.MONTH) }
    @Test fun remindersHome() = paparazzi.snapshot("reminders_home_wide") { PimShots.RemindersHomePage(false) }
    @Test fun contactsList() = paparazzi.snapshot("contacts_list_wide") { PimShots.ContactsListPage(false, selected = true) }
}
