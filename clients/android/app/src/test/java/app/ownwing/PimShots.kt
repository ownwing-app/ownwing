package app.ownwing

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import app.cash.paparazzi.DeviceConfig
import app.ownwing.calendar.CalCalendars
import app.ownwing.calendar.CalCounts
import app.ownwing.calendar.CalEventDraft
import app.ownwing.calendar.CalEvents
import app.ownwing.calendar.CalKind
import app.ownwing.calendar.CalMode
import app.ownwing.calendar.CalPeople
import app.ownwing.calendar.CalendarAPI
import app.ownwing.calendar.CalendarModel
import app.ownwing.calendar.ui.CalGo
import app.ownwing.calendar.ui.CalNow
import app.ownwing.calendar.ui.CalendarMain
import app.ownwing.calendar.ui.EventDetail
import app.ownwing.calendar.ui.EventEditor
import app.ownwing.contacts.ConBooks
import app.ownwing.contacts.ConContacts
import app.ownwing.contacts.ConDraft
import app.ownwing.contacts.ConGroups
import app.ownwing.contacts.ConName
import app.ownwing.contacts.ContactsAPI
import app.ownwing.contacts.ContactsModel
import app.ownwing.contacts.ui.ConYou
import app.ownwing.contacts.ui.ContactsHome
import app.ownwing.contacts.ui.DetailScreen
import app.ownwing.contacts.ui.EditorScreen
import app.ownwing.core.ApiClient
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingJson
import app.ownwing.reminders.RemindersAPI
import app.ownwing.reminders.RemindersAnswer
import app.ownwing.reminders.RemindersModel
import app.ownwing.reminders.ui.HomeScreen as RemindersHome
import app.ownwing.reminders.ui.ListScreen as RemindersList
import app.ownwing.reminders.ui.RemGo
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.parseHex
import app.ownwing.ui.rememberOwnWingSnackbar
import java.io.File
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime

/** Calendar, Reminders and Contacts as still pictures from the contract fixtures (`packages/contracts/calendar`, `packages/contracts/contacts`), light, dark, 200 % font, Arabic and 840 dp wide. */
object PimShots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 2400)
    val tall: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 3000)
    /** 840 dp wide, 2.75 px per dp. */
    val wide: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2310, screenHeight = 1700, orientation = com.android.resources.ScreenOrientation.LANDSCAPE)

    fun fixture(path: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path).readText()
    inline fun <reified T> fx(path: String): T = OwnWingJson.decodeFromString<T>(fixture(path))

    @Composable
    fun Page(dark: Boolean, module: ModuleID, rtl: Boolean = false, content: @Composable () -> Unit) {
        CompositionLocalProvider(LocalLayoutDirection provides if (rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) {
            OwnWingTheme(if (dark) "dark" else "light", module = module) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) { content() }
            }
        }
    }

    // --- Calendar ---

    val today: LocalDate = LocalDate.of(2026, 12, 4)

    fun calendarModel(mode: CalMode): CalendarModel {
        CalNow = { LocalDateTime.of(today, LocalTime.of(10, 30)) }
        val m = CalendarModel(CalendarAPI(ApiClient(null)))
        m.calendars = fx<CalCalendars>("calendar/calendars.json").calendars
        m.events = fx<CalEvents>("calendar/events.json").events
        m.people = fx<CalPeople>("calendar/people.json").people
        m.anchor = today
        m.mode = mode
        m.loaded = true
        return m
    }

    internal val go = CalGo({}, {}, {}, {})
    internal val conGo = app.ownwing.contacts.ui.ConGo({}, {}, {}, {})

    @Composable
    fun CalendarHome(dark: Boolean, mode: CalMode, rtl: Boolean = false, menuOpen: Boolean = false) {
        val m = calendarModel(mode)
        Page(dark, ModuleID.CALENDAR, rtl) { CalendarMain(m, go, onNewReminder = if (menuOpen) ({}) else null, initialMenuOpen = menuOpen) }
    }

    @Composable
    fun CalendarDetail(dark: Boolean, rtl: Boolean = false) {
        val m = calendarModel(CalMode.MONTH)
        val e = m.events.first { it.title == "Dinner at Grandma's" }
        Page(dark, ModuleID.CALENDAR, rtl) { EventDetail("owner", m, e, go) }
    }

    @Composable
    fun CalendarEditor(dark: Boolean, rtl: Boolean = false) {
        val m = calendarModel(CalMode.MONTH)
        val e = m.events.first { it.title == "Dentist" }
        Page(dark, ModuleID.CALENDAR, rtl) { EventEditor("owner", m, CalEventDraft.of(e, m.zone), e, go) }
    }

    // --- Reminders ---

    fun remindersModel(): RemindersModel {
        val client = ApiClient(null)
        val m = RemindersModel(RemindersAPI(CalendarAPI(client)), CalendarAPI(client))
        m.lists = fx<CalCalendars>("calendar/calendars.json").calendars.filter { it.kind == CalKind.REMINDERS }
        m.counts = fx<CalCounts>("calendar/counts.json")
        m.people = fx<CalPeople>("calendar/people.json").people
        m.loaded = true
        return m
    }

    @Composable
    fun RemindersHomePage(dark: Boolean, rtl: Boolean = false) {
        val m = remindersModel()
        val snack = rememberOwnWingSnackbar()
        Page(dark, ModuleID.REMINDERS, rtl) { RemindersHome(m, null, RemGo({}, {}, {}, snack)) }
    }

    @Composable
    fun RemindersListPage(dark: Boolean, rtl: Boolean = false) {
        val m = remindersModel()
        val snack = rememberOwnWingSnackbar()
        val list = m.lists.first { it.id == "alex/reminders" }
        val base = fx<RemindersAnswer>("calendar/reminders.json").reminders.filter { it.listId == list.id }
        val first = base.first()
        fun more(n: String, title: String, due: String?, done: Boolean = false, flagged: Boolean = false) =
            first.copy(id = first.id + n, uid = n, title = title, notes = "", due = due, allDay = true, flagged = flagged, completed = done, priority = 0, parent = null, rrule = null, repeat = null)
        val items = base + listOf(more("a", "Call the bank", "2026-12-03"), more("b", "Renew the passport", "2026-12-05", flagged = true), more("c", "Book the dentist", null, done = true))
        m.showCompleted = true
        Page(dark, ModuleID.REMINDERS, rtl) { RemindersList(m, list.name, parseHex(list.color), null, list, RemGo({}, {}, {}, snack), {}, initial = items) { items } }
    }

    /** Today with [done] of its five completed since midnight. */
    @Composable
    fun RemindersToday(dark: Boolean, done: Int, rtl: Boolean = false) {
        val m = remindersModel()
        val snack = rememberOwnWingSnackbar()
        val first = fx<RemindersAnswer>("calendar/reminders.json").reminders.first { it.listId == "alex/reminders" }
        val items = listOf("Pick up the parcel", "Send the school form", "Take the bins out", "Water the plants", "Reply to Omar").mapIndexed { i, title ->
            first.copy(id = "t$i", uid = "t$i", title = title, notes = "", due = "2026-12-04", allDay = true, flagged = i == 0, completed = i >= 5 - done, priority = 0, parent = null, rrule = null, repeat = null)
        }
        Page(dark, ModuleID.REMINDERS, rtl) { RemindersList(m, "Today", null, app.ownwing.reminders.SmartList.TODAY, null, RemGo({}, {}, {}, snack), {}, initial = items) { items } }
    }

    @Composable
    fun ReminderEditorPage(dark: Boolean, rtl: Boolean = false) {
        val m = remindersModel()
        val snack = rememberOwnWingSnackbar()
        val list = m.lists.first { it.id == "alex/reminders" }
        val r = fx<RemindersAnswer>("calendar/reminders.json").reminders.first { it.listId == list.id }.copy(flagged = true, priority = 1)
        Page(dark, ModuleID.REMINDERS, rtl) { app.ownwing.reminders.ui.ReminderEditor(m, app.ownwing.reminders.ui.RemPlace.Editor(r, r.listId, null, null), RemGo({}, {}, {}, snack)) }
    }

    // --- Contacts ---

    fun contactsModel(): ContactsModel {
        val m = ContactsModel(ContactsAPI(ApiClient(null)))
        val base = fx<ConContacts>("contacts/contacts.json").contacts
        val people = listOf("Amira Haddad", "Ben Carter", "Chloe Martin", "Daniel Okafor", "Elena Rossi", "Farid Nasser", "Grace Liu")
        m.contacts = base + people.map { n ->
            val (given, family) = n.split(' ')
            base.first().copy(id = "alex/contacts/$n", uid = n, displayName = n, name = ConName(given = given, family = family), favorite = false, hasPhoto = false, photosPerson = null, title = "", company = if (given.length % 2 == 0) "Example Co" else "")
        }
        m.books = fx<ConBooks>("contacts/books.json").books
        m.groups = fx<ConGroups>("contacts/groups.json").groups
        m.loaded = true
        return m
    }

    @Composable
    fun ContactsListPage(dark: Boolean, rtl: Boolean = false, selected: Boolean = false, scrolling: Boolean = false) {
        val m = contactsModel()
        WithRegistry { Page(dark, ModuleID.CONTACTS, rtl) { ContactsHome(m, null, ConYou("Alex", "owner"), conGo, if (selected) m.contacts.first().id else null, scrolling) {} } }
    }

    /** The photo picker of a contact's card needs an activity result registry; a still picture has none to launch. */
    @Composable
    fun WithRegistry(content: @Composable () -> Unit) {
        val owner = object : androidx.activity.result.ActivityResultRegistryOwner {
            override val activityResultRegistry = object : androidx.activity.result.ActivityResultRegistry() {
                override fun <I, O> onLaunch(requestCode: Int, contract: androidx.activity.result.contract.ActivityResultContract<I, O>, input: I, options: androidx.core.app.ActivityOptionsCompat?) {}
            }
        }
        CompositionLocalProvider(androidx.activity.compose.LocalActivityResultRegistryOwner provides owner, content = content)
    }

    @Composable
    fun ContactsDetailPage(dark: Boolean, rtl: Boolean = false) {
        val m = contactsModel()
        WithRegistry { Page(dark, ModuleID.CONTACTS, rtl) { DetailScreen(m, m.contacts.first().id, conGo) {} } }
    }

    @Composable
    fun ContactsEditorPage(dark: Boolean, rtl: Boolean = false) {
        val m = contactsModel()
        val c = m.contacts.first()
        WithRegistry { Page(dark, ModuleID.CONTACTS, rtl) { EditorScreen(m, ConDraft.of(c), c, conGo) } }
    }
}
