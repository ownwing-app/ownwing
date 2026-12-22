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
import app.ownwing.app.HubResultGroup
import app.ownwing.app.HubResultRow
import app.ownwing.app.HubResults
import app.ownwing.app.TileMark
import app.ownwing.app.hubToday
import app.ownwing.app.HubToday
import androidx.compose.ui.graphics.Color
import app.ownwing.app.HubArrival
import android.graphics.BitmapFactory
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import app.ownwing.app.HubLayout
import app.ownwing.app.HubTile
import app.ownwing.app.SettingsApp
import app.ownwing.app.SettingsHome
import app.ownwing.app.SettingsHomeContent
import app.ownwing.app.SettingsPage
import app.ownwing.app.SignInForm
import app.ownwing.app.ServerAddressForm
import app.ownwing.core.HubData
import app.ownwing.core.Envelope
import app.ownwing.core.HomeText
import app.ownwing.core.WorkspaceResults
import app.ownwing.ui.MonogramMark
import app.ownwing.ui.MarkImage
import app.ownwing.core.I18n
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingJson
import app.ownwing.security.LockContent
import app.ownwing.security.PasscodeStepUpContent
import app.ownwing.ui.AccountEntry
import app.ownwing.ui.AccountItem
import app.ownwing.ui.AccountSheetContent
import app.ownwing.ui.AppCard
import app.ownwing.ui.EmptyState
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
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.TimeZone

/**
 * The hub, Settings, sign-in, lock, step-up and the account sheet as still pictures (`app/src/test/snapshots/images/`,
 * `app.ownwing_Hub*`): light, dark, 200 % font, Arabic right to left, and 840 dp wide for the hub and Settings.
 */
object HubShots {
    init { I18n.formatter = { pattern, vars -> com.ibm.icu.text.MessageFormat(pattern, Locale.ENGLISH).format(vars) } }
    /** 390 dp wide, like the web's and the iPhone's shots (2.75 × 390 = 1072.5 px). */
    val phone: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 1073, screenHeight = 2321)
    val tall: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 6200)
    val wide: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2310, screenHeight = 2300)

    @Composable
    private fun Rtl(on: Boolean, content: @Composable () -> Unit) =
        CompositionLocalProvider(LocalLayoutDirection provides if (on) LayoutDirection.Rtl else LayoutDirection.Ltr, content = content)

    /** The Arabic these pictures draw, a fixture of their own: no language has to ship for a right-to-left screen to be seen. */
    private fun arabic(on: Boolean) {
        I18n.catalog = if (on) {
            OwnWingJson.decodeFromString<Map<String, String>>(File("src/test/resources/hub-arabic.json").readText())
        } else emptyMap()
    }

    /** Home's fixed moment, the web's and the iPhone's: Monday 2026-12-07, 09:00 UTC. */
    const val NOW = 1796634000000L

    private fun contract(path: String) = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", path)

    /** Pomodoro's mark as `/api/apps` serves it (packages/contracts/auth/pomodoro-mark.png), decoded as the app would. */
    private val pomodoroMark: ImageBitmap? by lazy {
        contract("auth/pomodoro-mark.png").takeIf { it.exists() }?.readBytes()?.let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() }
    }

    /** Home's Workspace, all ready unless [dimmed]: the six of OwnWing in their order. */
    private fun workspace(dimmed: ModuleID?): List<HubTile> =
        listOf(ModuleID.PHOTOS, ModuleID.FILES, ModuleID.NOTES, ModuleID.CALENDAR, ModuleID.REMINDERS, ModuleID.CONTACTS).map { m ->
            HubTile("module-${m.id}", m.title, m == dimmed, {}) { ModuleMark(m, TileMark) }
        }

    /** Home's More apps: Pomodoro with its own mark. */
    private fun more(): List<HubTile> = listOf(
        HubTile("adaptive-pomodoro", "Pomodoro", false, {}) { pomodoroMark?.let { MarkImage(it, TileMark) } ?: MonogramMark("Pomodoro", "#EE5596", TileMark) },
    )

    /** Today from OwnWing's answer (packages/contracts/auth/hub.json), at [NOW], as the bento draws it. */
    private fun today(): HubToday {
        val items = OwnWingJson.decodeFromString(Envelope.serializer(HubData.serializer()), contract("auth/hub.json").readText()).data!!.today
        return hubToday(items, NOW, ZoneOffset.UTC, { id -> ModuleID.of(id)?.title ?: id }, { id -> { size -> ModuleID.of(id)?.let { ModuleMark(it, size) } } }, {}, {})
    }

    /** OwnWing's search answer for "lease" (packages/contracts/auth/search.json), the marks standing in for thumbnails. */
    private fun results(): HubResults {
        val r = OwnWingJson.decodeFromString(Envelope.serializer(WorkspaceResults.serializer()), contract("auth/search.json").readText()).data!!
        return HubResults(
            "lease", false,
            r.groups.map { g ->
                val m = ModuleID.of(g.app)
                HubResultGroup(g.app, g.name, { size -> if (m != null) ModuleMark(m, size) else MonogramMark(g.name, null, size) }, g.items.map { h ->
                    HubResultRow("${g.app}/${h.id}", h.title, h.subtitle, null) {}
                })
            },
            r.unavailable,
        )
    }

    /** Home drawn on the fixtures, for Alice Martin at [NOW] in UTC (`TimeZone` set here, put back by each test's `@After`). */
    @Composable
    fun Hub(dark: Boolean, rtl: Boolean = false, searching: Boolean = false, dimmed: ModuleID? = null, arrival: HubArrival? = null) {
        arabic(rtl)
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"))
        val at = Instant.ofEpochMilli(NOW).atZone(ZoneOffset.UTC)
        Rtl(rtl) {
            OwnWingTheme(if (dark) "dark" else "light") {
                HubLayout(
                    hello = HomeText.hello(at.hour), name = HomeText.firstName("Alice Martin"), spoken = HomeText.greeting(at.hour, HomeText.firstName("Alice Martin")),
                    date = at.format(DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.US)),
                    avatar = { Avatar("Alice Martin", "a", 40.dp, own = true) },
                    query = if (searching) "lease" else "", onQuery = {},
                    results = if (searching) results() else null,
                    today = today(), workspace = workspace(dimmed), more = more(),
                    refreshing = false, onRefresh = {}, arrival = arrival,
                    bell = { app.ownwing.app.NotificationsBellButton(3, {}) },
                )
            }
        }
    }

    /** The moments of the entrance strip (ms after Home appears). */
    val entranceFrames = listOf(0, 200, 400, 700, 1000, 1500)
    /** The strip: six 390 × 720 dp frames side by side at 1 px per dp, 12 dp apart, each labelled with its time. */
    val strip: DeviceConfig = DeviceConfig.PIXEL_5.copy(
        screenWidth = 12 + entranceFrames.size * (390 + 12), screenHeight = 760,
        density = com.android.resources.Density.MEDIUM, xdpi = 160, ydpi = 160, orientation = com.android.resources.ScreenOrientation.LANDSCAPE,
    )

    /** Home's entrance at each of [entranceFrames], driven by a fixed clock instead of the frames. */
    @Composable
    fun Entrance() {
        OwnWingTheme("light") {
            Row(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceContainerHighest).padding(start = 12.dp, top = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                entranceFrames.forEach { ms ->
                    Column(Modifier.width(390.dp)) {
                        androidx.compose.material3.Text("$ms ms", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.padding(bottom = 8.dp))
                        Box(Modifier.width(390.dp).fillMaxHeight().padding(bottom = 12.dp).clip(MaterialTheme.shapes.large)) {
                            Hub(false, arrival = HubArrival({ ms.toFloat() }))
                        }
                    }
                }
            }
        }
    }

    private val zone: TimeZone = TimeZone.getDefault()
    fun restoreZone() = TimeZone.setDefault(zone)

    private fun home(): SettingsHome = SettingsHome(
        name = "Alice Martin", username = "alice", sub = "a", accounts = 2,
        apps = ModuleID.entries.map { m -> SettingsApp("m-${m.id}", m.title, null, { ModuleMark(m, 40.dp) }) {} },
        passkeys = "2", twoStep = t("android.settings.on", "On"), devices = "3", showPasscode = true, admin = true, syncOn = true,
        appearance = t("android.settings.appearance.automatic", "Automatic"), language = "English",
        host = "ownwing.example.com", version = "1.4.0", idMark = { OwnWingMark(40.dp) },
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
            SignInForm("ownwing.example.com", "alice", {}, "secret", {}, if (twoStep) "12" else null, {}, if (twoStep) "That code didn't work. Try the next one." else null, false, {}, true, {}, "Sara Lee", {}, {})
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
        OwnWingTheme("light") { Row { AppCard("Files", false, {}, Color.White) { ModuleMark(ModuleID.FILES, TileMark) }; AppCard("Photos", true, {}, Color.White) { ModuleMark(ModuleID.PHOTOS, TileMark) } } }
    }
}

class HubLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { I18n.catalog = emptyMap(); HubShots.restoreZone() }
    @Test fun hub() = paparazzi.snapshot("hub_light") { HubShots.Hub(false) }
    @Test fun hubSearch() = paparazzi.snapshot("hub_search_light") { HubShots.Hub(false, searching = true) }
    @Test fun hubNotReady() = paparazzi.snapshot("hub_not_ready_light") { HubShots.Hub(false, dimmed = ModuleID.FILES) }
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
    @After fun reset() { HubShots.restoreZone() }
    @Test fun hub() = paparazzi.snapshot("hub_dark") { HubShots.Hub(true) }
    @Test fun hubSearch() = paparazzi.snapshot("hub_search_dark") { HubShots.Hub(true, searching = true) }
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
    @After fun reset() { HubShots.restoreZone() }
    @Test fun hub() = paparazzi.snapshot("hub_font200") { HubShots.Hub(false) }
    @Test fun settings() = paparazzi.snapshot("settings_font200") { HubShots.Settings(false) }
    @Test fun signIn() = paparazzi.snapshot("signin_font200") { HubShots.SignIn(false) }
    @Test fun lock() = paparazzi.snapshot("lock_font200") { HubShots.Lock(false) }
    @Test fun account() = paparazzi.snapshot("account_font200") { HubShots.Account(false) }
}

class HubArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.tall.copy(locale = "ar", layoutDirection = AndroidLayoutDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { I18n.catalog = emptyMap(); HubShots.restoreZone() }
    @Test fun hub() = paparazzi.snapshot("hub_arabic_rtl") { HubShots.Hub(false, rtl = true) }
    @Test fun settings() = paparazzi.snapshot("settings_arabic_rtl") { HubShots.Settings(false, rtl = true) }
    @Test fun signIn() = paparazzi.snapshot("signin_arabic_rtl") { HubShots.SignIn(false, rtl = true) }
    @Test fun lock() = paparazzi.snapshot("lock_arabic_rtl") { HubShots.Lock(false, rtl = true) }
    @Test fun stepUp() = paparazzi.snapshot("stepup_arabic_rtl") { HubShots.StepUp(false, rtl = true) }
    @Test fun account() = paparazzi.snapshot("account_arabic_rtl") { HubShots.Account(false, rtl = true) }
}

class HubEntranceShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.strip, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1, useDeviceResolution = true)
    @After fun reset() { HubShots.restoreZone() }
    @Test fun entrance() = paparazzi.snapshot("hub_entrance") { HubShots.Entrance() }
}

class HubWideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.wide, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @After fun reset() { HubShots.restoreZone() }
    @Test fun hub() = paparazzi.snapshot("hub_wide") { HubShots.Hub(false) }
    @Test fun settings() = paparazzi.snapshot("settings_wide") { HubShots.SettingsWide(false) }
}
