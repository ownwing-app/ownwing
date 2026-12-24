package app.ownwing.adaptive

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.R
import app.ownwing.adaptive.expr.AndroidCldr
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.NumberOptions
import app.ownwing.adaptive.model.EnvStore
import app.ownwing.adaptive.model.ExtensionInfo
import app.ownwing.adaptive.model.Phase
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.ui.AccessoryHost
import app.ownwing.adaptive.ui.AdaptiveScreen
import app.ownwing.adaptive.ui.LocalPreview
import app.ownwing.adaptive.ui.LocalStartAtEnd
import app.ownwing.adaptive.ui.ScreenHostImpl
import app.ownwing.ui.OwnWingTheme
import java.io.File
import java.time.Instant
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test

/**
 * Pomodoro, the example extension, as still pictures: its four tabs and its idle screen, portrait and landscape,
 * light and dark, with the accessory over the tabs. The documents and the data they read are answers of its dev
 * server on its demo data (src/test/resources/pomodoro/, written by extensions/pomodoro/scripts/screens-fixtures.mjs);
 * the clock stands where they were read, so the timer shows what it showed then.
 */
object PomodoroShots {
    val portrait: DeviceConfig = DeviceConfig.PIXEL_5
    val landscape: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2340, screenHeight = 1080, orientation = com.android.resources.ScreenOrientation.LANDSCAPE)
    private val pink = Color(0xFFEE5596)

    private fun file(name: String) = File("src/test/resources/pomodoro/$name").readText()

    private fun open(path: String, routes: Map<String, String>, now: String): ScreenModel {
        val env = EnvStore(Fixtures.env + mapOf("now" to now, "timeZone" to "Europe/Paris", "app" to linkedMapOf("id" to "pomodoro", "name" to "Pomodoro", "color" to "#EE5596"))).also { it.ticking = false }
        val m = ScreenModel(path, ExtensionInfo("pomodoro", "Pomodoro", "#EE5596", emptyMap()), FakeTransport(routes), null, env, CoroutineScope(SupervisorJob() + Dispatchers.Default))
        runBlocking {
            m.load()
            var waited = 0
            while (m.phase is Phase.Loading && waited < 5000) { delay(20); waited += 20 }
            if (m.phase is Phase.Ready) m.awaitFirstValues()
        }
        return m
    }

    /** `screen`: timer, tasks, stats, settings (the home screen on that tab), tasks-end (the tasks scrolled to their end, under the accessory) or idle. */
    fun take(p: Paparazzi, screen: String, landscape: Boolean, dark: Boolean) {
        val end = screen.endsWith("-end")
        val tab = screen.removeSuffix("-end")
        CldrHolder.cldr = try { AndroidCldr().also { it.formatNumber(1.0, NumberOptions(), "en-US") } } catch (_: Throwable) { Icu4jCldr() }
        val state = file("state.json")
        val now = Instant.ofEpochMilli(Regex("\"now\":\\s*(\\d+)").find(state)!!.groupValues[1].toLong()).toString()
        val routes = mapOf(
            "/api/ui/home" to file("home.json").replaceFirst("\"tab\": \"timer\"", "\"tab\": \"$tab\""),
            "/api/ui/idle" to file("idle.json"),
            "/api/ui/accessory" to file("accessory.json"),
            "/api/state" to state,
            "/api/stats" to file("stats.json"),
        )
        val path = if (screen == "idle") "/api/ui/idle" else "/api/ui/home"
        val model = open(path, routes, now)
        val accessory = if (screen == "idle") null else open("/api/ui/accessory", routes, now).let { m ->
            AccessoryHost(m, ScreenHostImpl(m, CoroutineScope(Dispatchers.Unconfined), NoNav, NoEnv, "Pomodoro", SnackbarHostState(), File(System.getProperty("java.io.tmpdir"))))
        }
        FrameBudget.main.newFrame()
        // the idle screen is dark by default; the light pictures are it switched to light (its sun button)
        app.ownwing.adaptive.ui.AmbientLook.set("pomodoro", !dark)
        p.snapshot("pomodoro_${screen}_${if (landscape) "landscape" else "portrait"}") {
            OwnWingTheme(if (dark) "dark" else "light", seed = pink, mark = { h -> Image(painterResource(R.drawable.mark_pomodoro), null, Modifier.size(h)) }) {
                CompositionLocalProvider(LocalPreview provides true, LocalStartAtEnd provides end) {
                    AdaptiveScreen(model, NoNav, NoEnv, "Pomodoro", isRoot = true, inSheet = false, onClose = {}, accessory = accessory)
                }
            }
        }
    }

    val screens = listOf("timer", "tasks", "tasks-end", "stats", "settings", "idle")
}

class PomodoroLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PomodoroShots.portrait, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun screens() = PomodoroShots.screens.forEach { PomodoroShots.take(paparazzi, it, false, false) }
}

class PomodoroDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PomodoroShots.portrait, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun screens() = PomodoroShots.screens.forEach { PomodoroShots.take(paparazzi, it, false, true) }
}

class PomodoroLandscapeLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PomodoroShots.landscape, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun screens() = PomodoroShots.screens.forEach { PomodoroShots.take(paparazzi, it, true, false) }
}

class PomodoroLandscapeDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = PomodoroShots.landscape, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun screens() = PomodoroShots.screens.forEach { PomodoroShots.take(paparazzi, it, true, true) }
}
