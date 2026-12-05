package app.ownwing.adaptive

import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

private val rev2 = linkedMapOf(
    "timer" to "/api/ui/timer", "document" to "/api/ui/document", "table" to "/api/ui/table", "richtext" to "/api/ui/richtext", "gradients" to "/api/ui/gradients",
)

/** Revision 2's examples (timer, document, table, richtext, gradients) light and dark; a document is the viewer's chrome and blank pages here (`PdfRenderer` is native). */
class Rev2LightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.tall, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun timer() = Shots.take(paparazzi, "rev2_timer", rev2.getValue("timer"), false)
    @Test fun document() = Shots.take(paparazzi, "rev2_document", rev2.getValue("document"), false)
    @Test fun table() = Shots.take(paparazzi, "rev2_table", rev2.getValue("table"), false)
    @Test fun richtext() = Shots.take(paparazzi, "rev2_richtext", rev2.getValue("richtext"), false)
    @Test fun gradients() = Shots.take(paparazzi, "rev2_gradients", rev2.getValue("gradients"), false)
}

class Rev2DarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.tall, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun timer() = Shots.take(paparazzi, "rev2_timer", rev2.getValue("timer"), true)
    @Test fun document() = Shots.take(paparazzi, "rev2_document", rev2.getValue("document"), true)
    @Test fun table() = Shots.take(paparazzi, "rev2_table", rev2.getValue("table"), true)
    @Test fun richtext() = Shots.take(paparazzi, "rev2_richtext", rev2.getValue("richtext"), true)
    @Test fun gradients() = Shots.take(paparazzi, "rev2_gradients", rev2.getValue("gradients"), true)
}

/** The table's grid, at a tablet's width (a phone gets the `compact` rows). */
class Rev2WideShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = app.cash.paparazzi.DeviceConfig.NEXUS_10.copy(screenHeight = 1000), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun table() = Shots.take(paparazzi, "rev2_table_wide", rev2.getValue("table"), false)
}
