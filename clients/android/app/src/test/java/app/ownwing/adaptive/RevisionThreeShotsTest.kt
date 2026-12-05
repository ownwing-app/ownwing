package app.ownwing.adaptive

import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

/** Revision 3's charts (donut, gauge, sparklines, patterns, arcs), inputs (secret, tokens, searchable picker, camera) and actions, light and dark. */
class Rev3LightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.tall, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun charts() = Shots.take(paparazzi, "rev3_charts", "/api/ui/charts", false)
    @Test fun inputs() = Shots.take(paparazzi, "rev3_inputs", "/api/ui/inputs", false)
    @Test fun actions() = Shots.take(paparazzi, "rev3_actions", "/api/ui/actions", false)
    @Test fun accessory() = Shots.take(paparazzi, "rev3_accessory", "/api/ui/tasks", false, accessoryPath = "/api/ui/accessory")
}

class Rev3DarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.tall, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun charts() = Shots.take(paparazzi, "rev3_charts", "/api/ui/charts", true)
    @Test fun inputs() = Shots.take(paparazzi, "rev3_inputs", "/api/ui/inputs", true)
    @Test fun accessory() = Shots.take(paparazzi, "rev3_accessory", "/api/ui/tasks", true, accessoryPath = "/api/ui/accessory")
}

