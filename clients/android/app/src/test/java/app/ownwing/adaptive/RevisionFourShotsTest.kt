package app.ownwing.adaptive

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.adaptive.expr.AndroidCldr
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.model.EnvStore
import app.ownwing.adaptive.model.ExtensionInfo
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.ui.AdaptiveScreen
import app.ownwing.ui.OwnWingTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test

/** Revision 4's ambient screen (packages/contracts/ui/examples/ambient.json: a ring timer on a desk) as still pictures: portrait and landscape, light and dark. */
object AmbientShots {
    val portrait: DeviceConfig = DeviceConfig.PIXEL_5
    val landscape: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 2340, screenHeight = 1080, orientation = com.android.resources.ScreenOrientation.LANDSCAPE)

    fun take(p: Paparazzi, name: String, dark: Boolean) {
        CldrHolder.cldr = try { AndroidCldr().also { it.formatNumber(1.0, app.ownwing.adaptive.expr.NumberOptions(), "en-US") } } catch (_: Throwable) { Icu4jCldr() }
        // the example's round ends at 10:25: twelve minutes and 23 seconds before it
        val env = EnvStore(Fixtures.env + ("now" to "2026-12-06T10:12:37Z")).also { it.ticking = false }
        val transport = FakeTransport(mapOf("/api/ui/ambient" to Fixtures.example("ambient")))
        val model = ScreenModel("/api/ui/ambient", ExtensionInfo("sample", "Sample", "#E5533D", emptyMap()), transport, null, env, CoroutineScope(SupervisorJob() + Dispatchers.Default))
        runBlocking {
            model.load()
            var waited = 0
            while (model.phase is app.ownwing.adaptive.model.Phase.Loading && waited < 5000) { kotlinx.coroutines.delay(20); waited += 20 }
            model.awaitFirstValues()
        }
        app.ownwing.adaptive.FrameBudget.main.newFrame()
        // an ambient screen is dark by default; the light pictures are the screen switched to light (its sun button)
        app.ownwing.adaptive.ui.AmbientLook.set("sample", !dark)
        p.snapshot(name) {
            OwnWingTheme(if (dark) "dark" else "light", seed = androidx.compose.ui.graphics.Color(0xFFE5533D)) {
                androidx.compose.runtime.CompositionLocalProvider(app.ownwing.adaptive.ui.LocalPreview provides true) {
                    AdaptiveScreen(model, NoNav, NoEnv, "Sample", isRoot = true, inSheet = false, onClose = {})
                }
            }
        }
    }
}

class Rev4AmbientLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = AmbientShots.portrait, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun portrait() = AmbientShots.take(paparazzi, "rev4_ambient_portrait", false)
}

class Rev4AmbientDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = AmbientShots.portrait, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun portrait() = AmbientShots.take(paparazzi, "rev4_ambient_portrait", true)
}

class Rev4AmbientLandscapeLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = AmbientShots.landscape, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun landscape() = AmbientShots.take(paparazzi, "rev4_ambient_landscape", false)
}

class Rev4AmbientLandscapeDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = AmbientShots.landscape, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun landscape() = AmbientShots.take(paparazzi, "rev4_ambient_landscape", true)
}
