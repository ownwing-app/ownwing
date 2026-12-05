package app.ownwing

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import app.ownwing.ui.OwnWingSwitch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.app.HubAction
import app.ownwing.app.HubLayout
import app.ownwing.app.HubRecent
import app.ownwing.app.HubTile
import app.ownwing.app.SettingsApp
import app.ownwing.app.SettingsHome
import app.ownwing.app.SettingsHomeContent
import app.ownwing.app.SettingsPage
import app.ownwing.app.SignInForm
import app.ownwing.app.ServerAddressForm
import app.ownwing.calendar.TodayItem
import app.ownwing.calendar.TodayLine
import app.ownwing.core.I18n
import app.ownwing.core.ModuleID
import app.ownwing.files.FilesKind
import app.ownwing.core.OwnWingJson
import app.ownwing.security.LockContent
import app.ownwing.security.PasscodeStepUpContent
import app.ownwing.ui.AccountEntry
import app.ownwing.ui.AccountItem
import app.ownwing.ui.AccountSheetContent
import app.ownwing.ui.AppMark
import app.ownwing.ui.AppTile
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ModuleLook
import app.ownwing.ui.ModuleMark
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingMark
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.EmphasizedRootTopBar
import app.ownwing.ui.TonalPushedTopBar
import app.ownwing.ui.Avatar
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import com.android.resources.LayoutDirection as AndroidLayoutDirection
import org.junit.After
import org.junit.Rule
import org.junit.Test
import java.io.File

/**
 * The hub, Settings, sign-in, lock, step-up and the account sheet as still pictures (`app/src/test/snapshots/images/`,
 * `app.ownwing_Hub*`): light, dark, 200 % font, Arabic right to left, and 840 dp wide for the hub and Settings.
 */
object HubShots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 3000)
    val tall: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 6200)
    val wide: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2310, screenHeight = 2300)

    @Composable
    private fun Rtl(on: Boolean, content: @Composable () -> Unit) =
        CompositionLocalProvider(LocalLayoutDirection provides if (on) LayoutDirection.Rtl else LayoutDirection.Ltr, content = content)

    private fun arabic(on: Boolean) {
        I18n.catalog = if (on) {
            val f = File("src/main/assets/locales/ar.json")
            if (f.exists()) OwnWingJson.decodeFromString<Map<String, String>>(f.readText()) else emptyMap()
        } else emptyMap()
    }

    private val now = System.currentTimeMillis().toDouble()

    @Composable
    fun Hub(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        fun tile(m: ModuleID, status: String? = null) = HubTile("m-${m.id}", m.title, status, {}, { ModuleMark(m, 64.dp) })
        Rtl(rtl) {
            OwnWingTheme(if (dark) "dark" else "light") {
                HubLayout(
                    greeting = t("android.hub.good_morning", "Good morning"),
                    subtitle = "Friday, December 4 · all 6 apps connected",
                    avatar = { Avatar("Alice Martin", "a", 32.dp); Box(Modifier.width(12.dp)) },
                    query = "", onQuery = {},
                    actions = listOf(
                        HubAction(t("android.notes.quick.title", "Quick note"), Sym.EditNote, {}, "a"),
                        HubAction(t("android.hub.upload", "Upload"), Sym.CloudUpload, {}, "b"),
                        HubAction(t("android.hub.new_event", "New event"), Sym.Event, {}, "c"),
                    ),
                    today = listOf(
                        TodayLine("calendar", TodayItem("1", "Team standup", "event", subtitle = "Room 4", start = now + 3_600_000, color = "#C8282E"), false),
                        TodayLine("reminders", TodayItem("2", "Renew the passport", "reminder", due = now + 7_200_000, color = "#008474"), false),
                        TodayLine("reminders", TodayItem("3", "Pay the rent", "reminder", due = now - 3_600_000, color = "#008474"), true),
                    ),
                    openModule = {},
                    recent = listOf("Trip plan.pdf" to FilesKind.PDF, "Holiday.mp4" to FilesKind.VIDEO, "Budget 2027.xlsx" to FilesKind.SHEET, "Notes" to FilesKind.FOLDER, "Receipt.png" to FilesKind.IMAGE, "Letter.docx" to FilesKind.DOC).mapIndexed { i, (n, k) -> HubRecent("r$i", n, k) { null } },
                    searching = false, results = {}, extra = {},
                    core = ModuleID.entries.mapIndexed { i, m -> tile(m, if (i == 4) "Connecting…" else null) },
                    more = listOf(
                        HubTile("adaptive-dashboard", "Dashboard", null, {}, { AppMark(ModuleLook.of("#7B3FC4"), null, "Dashboard", 64.dp) }),
                        HubTile("web-wiki", "Wiki", null, {}, { AppMark(ModuleLook.of("#1B7A3A"), null, "Wiki", 64.dp) }),
                    ),
                    tagline = t("android.hub.tagline", "Your agentic private cloud."),
                    refreshing = false, onRefresh = {},
                )
            }
        }
    }

    private fun home(): SettingsHome = SettingsHome(
        name = "Alice Martin", username = "alice", sub = "a", accounts = 2,
        apps = ModuleID.entries.map { m -> SettingsApp("m-${m.id}", m.title, null, { ModuleMark(m, 40.dp) }) {} },
        passkeys = "2", twoStep = t("android.settings.on", "On"), devices = "3", showPasscode = true, admin = true, syncOn = true,
        appearance = t("android.settings.appearance.automatic", "Automatic"), language = "English",
        host = "id.example.com", version = "1.4.0", idMark = { OwnWingMark(40.dp) },
        faceRow = { icon -> OwnWingRow(t("android.settings.face_sign_in", "Sign in with Fingerprint"), icon = icon, trailing = { OwnWingSwitch(true, {}) }) },
        lockRow = { icon -> OwnWingRow(t("android.settings.app_lock", "App Lock"), icon = icon, trailing = { OwnWingSwitch(false, {}) }) },
        search = {},
    )

    @Composable
    fun SettingsList() {
        Column(Modifier.fillMaxSize()) {
            EmphasizedRootTopBar(t("android.settings.title", "Settings"), navigationIcon = { androidx.compose.material3.IconButton({}) { androidx.compose.material3.Icon(Sym.Logout, null) } })
            Column(Modifier.padding(horizontal = 16.dp).verticalScroll(rememberScrollState())) { SettingsHomeContent(home(), {}, {}) }
        }
    }

    @Composable
    fun Settings(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) { SettingsList() } } }
    }

    @Composable
    private fun AppearanceMock(container: androidx.compose.ui.graphics.Color) {
        Column(Modifier.fillMaxSize()) {
            TonalPushedTopBar(t("android.settings.appearance", "Appearance"), onBack = {}, scrollBehavior = null, container = container)
            Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
                OwnWingGroup(footer = t("android.settings.appearance.footer", "Automatic follows the phone. The choice is one for every OwnWing app, on this phone and on the web.")) {
                    listOf("system" to t("android.settings.appearance.automatic", "Automatic"), "light" to t("android.settings.appearance.light", "Light"), "dark" to t("android.settings.appearance.dark", "Dark")).forEach { (k, l) ->
                        OwnWingRow(l, onClick = {}, trailing = { RadioButton(k == "system", {}) })
                    }
                }
                OwnWingGroup(footer = t("android.settings.wallpaper_colors.footer", "Draw every OwnWing app in the colours of your wallpaper instead of each app's own. This phone only.")) {
                    OwnWingRow(t("android.settings.wallpaper_colors", "Wallpaper colours"), onClick = {}, trailing = { OwnWingSwitch(true, {}) })
                }
                OwnWingGroup(header = t("android.settings.server", "Server")) {
                    OwnWingRow(t("android.settings.app.use_address", "Use This Address"), titleColor = MaterialTheme.colorScheme.primary, onClick = {})
                    OwnWingRow(t("android.settings.sign_out", "Sign Out"), titleColor = MaterialTheme.colorScheme.error, onClick = {})
                }
            }
        }
    }

    @Composable
    fun Page(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) { AppearanceMock(MaterialTheme.colorScheme.surface) } } }
    }

    @Composable
    fun SettingsWide(dark: Boolean) {
        OwnWingTheme(if (dark) "dark" else "light") {
            Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
                Row(Modifier.fillMaxSize()) {
                    Box(Modifier.width(380.dp).fillMaxHeight()) { SettingsList() }
                    Box(Modifier.weight(1f).fillMaxHeight().padding(top = 8.dp, end = 8.dp, bottom = 8.dp).clip(MaterialTheme.shapes.extraLarge).background(MaterialTheme.colorScheme.surfaceContainerLow)) {
                        AppearanceMock(MaterialTheme.colorScheme.surfaceContainerLow)
                    }
                }
            }
        }
    }

    @Composable
    fun SignIn(dark: Boolean, rtl: Boolean = false, twoStep: Boolean = true) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
            SignInForm("id.example.com", "alice", {}, "secret", {}, if (twoStep) "12" else null, {}, if (twoStep) "That code didn't work. Try the next one." else null, false, {}, true, {}, "Sara Lee", {}, {})
        } } }
    }

    @Composable
    fun Address(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) { ServerAddressForm("id.exa", {}, null, false, {}) } } }
    }

    @Composable
    fun Lock(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { LockContent(t("android.lock.title", "OwnWing is locked"), t("android.lock.reason", "Unlock to open your apps."), {}) } }
    }

    @Composable
    fun StepUp(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surfaceContainerLow) {
            Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.Bottom) {
                PasscodeStepUpContent("Delete 3 people? OwnWing asks for your passcode first.", false, "", {}, "", {}, false, {}, {})
            }
        } } }
    }

    @Composable
    fun Account(dark: Boolean, rtl: Boolean = false) {
        arabic(rtl)
        Rtl(rtl) { OwnWingTheme(if (dark) "dark" else "light") { Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surfaceContainerLow) {
            Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.Bottom) {
                AccountSheetContent(
                    AccountEntry("Alice Martin", "alice", "a"), listOf(AccountEntry("Sara Lee", "sara", "b"), AccountEntry("Omar Khaled", "omar", "c")),
                    listOf(AccountItem("Backup", Sym.CloudUpload) {}), true, {}, {}, {}, {}, {}, {},
                )
            }
        } } }
    }

    @Composable
    fun Tiles() {
        OwnWingTheme("light") { Row { AppTile("Files", null, {}) { ModuleMark(ModuleID.FILES, 64.dp) }; AppTile("Photos", "Can't connect", {}) { ModuleMark(ModuleID.PHOTOS, 64.dp) } } }
    }
}

class HubLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { I18n.catalog = emptyMap() }
    @Test fun hub() = paparazzi.snapshot("hub_light") { HubShots.Hub(false) }
    @Test fun signIn() = paparazzi.snapshot("signin_light") { HubShots.SignIn(false) }
    @Test fun address() = paparazzi.snapshot("address_light") { HubShots.Address(false) }
    @Test fun lock() = paparazzi.snapshot("lock_light") { HubShots.Lock(false) }
    @Test fun stepUp() = paparazzi.snapshot("stepup_light") { HubShots.StepUp(false) }
    @Test fun account() = paparazzi.snapshot("account_light") { HubShots.Account(false) }
    @Test fun page() = paparazzi.snapshot("settings_page_light") { HubShots.Page(false) }
}

class HubLightTallShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.tall, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun settings() = paparazzi.snapshot("settings_light") { HubShots.Settings(false) }
}

class HubDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun hub() = paparazzi.snapshot("hub_dark") { HubShots.Hub(true) }
    @Test fun signIn() = paparazzi.snapshot("signin_dark") { HubShots.SignIn(true) }
    @Test fun lock() = paparazzi.snapshot("lock_dark") { HubShots.Lock(true) }
    @Test fun stepUp() = paparazzi.snapshot("stepup_dark") { HubShots.StepUp(true) }
    @Test fun account() = paparazzi.snapshot("account_dark") { HubShots.Account(true) }
    @Test fun page() = paparazzi.snapshot("settings_page_dark") { HubShots.Page(true) }
}

class HubDarkTallShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.tall, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun settings() = paparazzi.snapshot("settings_dark") { HubShots.Settings(true) }
}

class HubLargeFontShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone.copy(fontScale = 2f, screenHeight = 6000), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun hub() = paparazzi.snapshot("hub_font200") { HubShots.Hub(false) }
    @Test fun settings() = paparazzi.snapshot("settings_font200") { HubShots.Settings(false) }
    @Test fun signIn() = paparazzi.snapshot("signin_font200") { HubShots.SignIn(false) }
    @Test fun lock() = paparazzi.snapshot("lock_font200") { HubShots.Lock(false) }
    @Test fun account() = paparazzi.snapshot("account_font200") { HubShots.Account(false) }
}

class HubArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.tall.copy(locale = "ar", layoutDirection = AndroidLayoutDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { I18n.catalog = emptyMap() }
    @Test fun hub() = paparazzi.snapshot("hub_arabic_rtl") { HubShots.Hub(false, rtl = true) }
    @Test fun settings() = paparazzi.snapshot("settings_arabic_rtl") { HubShots.Settings(false, rtl = true) }
    @Test fun signIn() = paparazzi.snapshot("signin_arabic_rtl") { HubShots.SignIn(false, rtl = true) }
    @Test fun lock() = paparazzi.snapshot("lock_arabic_rtl") { HubShots.Lock(false, rtl = true) }
    @Test fun stepUp() = paparazzi.snapshot("stepup_arabic_rtl") { HubShots.StepUp(false, rtl = true) }
    @Test fun account() = paparazzi.snapshot("account_arabic_rtl") { HubShots.Account(false, rtl = true) }
}

class HubWideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.wide, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun hub() = paparazzi.snapshot("hub_wide") { HubShots.Hub(false) }
    @Test fun settings() = paparazzi.snapshot("settings_wide") { HubShots.SettingsWide(false) }
}
