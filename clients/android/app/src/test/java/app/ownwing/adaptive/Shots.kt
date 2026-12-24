package app.ownwing.adaptive

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.adaptive.expr.AndroidCldr
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.ui.AdaptiveEnvironment
import app.ownwing.adaptive.ui.AdaptiveNavigator
import app.ownwing.adaptive.ui.AdaptiveScreen
import app.ownwing.ui.OwnWingTheme

object NoNav : AdaptiveNavigator {
    override suspend fun navigate(to: String, present: String) {}
    override fun back() {}
    override fun wrote() {}
    override fun runDetached(block: suspend () -> Unit) {}
}

object NoEnv : AdaptiveEnvironment {
    override fun openUrl(url: String) {}
    override fun share(title: String?, text: String?, url: String?) {}
    override fun copy(text: String) {}
    override fun haptic(style: String) {}
    override suspend fun stepUp(reason: String): String? = null
    override fun update() {}
    override suspend fun deliver(file: java.io.File, name: String, mime: String, mode: String, saver: (suspend (String) -> android.net.Uri?)?): Boolean = true
}

/** The examples of packages/contracts/ui/examples/ as still pictures, light and dark (`Shots` + the two `*ShotsTest` classes). */
object Shots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5
    val tall: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 3600)

    fun take(p: Paparazzi, name: String, path: String, dark: Boolean, transport: FakeTransport = FakeTransport(Fixtures.routes()), accessoryPath: String? = null) {
        CldrHolder.cldr = try { AndroidCldr().also { it.formatNumber(1.0, app.ownwing.adaptive.expr.NumberOptions(), "en-US") } } catch (_: Throwable) { Icu4jCldr() }
        val model = Fixtures.open(path, transport)
        // a JVM test has no frame clock, so the 100 ms budget never renews: warm the formatters (class loading is slow) and start a new frame
        for (e in listOf("formatNumber(0.5, {style: 'percent'})", "formatNumber(1234.5, {style: 'currency', currency: 'EUR'})", "formatDate('2026-03-07', 'dayMonth')", "formatDuration(3600000, 'hm')", "formatRelative('2026-03-07T12:00:00Z')")) app.ownwing.adaptive.expr.Evaluator.evaluate(e, model.root, model.env)
        app.ownwing.adaptive.FrameBudget.main.newFrame()
        val accessory = accessoryPath?.let { ap ->
            val m = Fixtures.open(ap, transport)
            val h = app.ownwing.adaptive.ui.ScreenHostImpl(m, kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.Unconfined), NoNav, NoEnv, "Sample", androidx.compose.material3.SnackbarHostState(), java.io.File(System.getProperty("java.io.tmpdir")))
            app.ownwing.adaptive.ui.AccessoryHost(m, h)
        }
        p.snapshot(name) {
            OwnWingTheme(if (dark) "dark" else "light", mark = { h -> app.ownwing.ui.MonogramMark("Sample", null, h) }) {
              androidx.compose.runtime.CompositionLocalProvider(app.ownwing.adaptive.ui.LocalPreview provides true) {
                AdaptiveScreen(model, NoNav, NoEnv, "Sample", isRoot = true, inSheet = false, onClose = {}, accessory = accessory)
              }
            }
        }
    }

    val paths = linkedMapOf(
        "tasks" to "/api/ui/tasks",
        "task" to "/api/ui/task?id=7",
        "task_new" to "/api/ui/tasks/new",
        "settings" to "/api/ui/settings",
        "overview" to "/api/ui/overview",
        "planner_month" to "/api/ui/planner/month",
        "planner_week" to "/api/ui/planner/week",
        "fitness_today" to "/api/ui/fitness/today",
    )
}
