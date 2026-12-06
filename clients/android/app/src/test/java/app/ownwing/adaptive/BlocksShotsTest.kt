package app.ownwing.adaptive

import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

/** The `map` (the plate where an install has no basemap, as in a preview) and `media` blocks. */
class BlocksShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)

    private fun routes() = FakeTransport(mapOf("/api/ui/media" to Fixtures.resource("media.json")))

    @Test fun mapAndMedia() = Shots.take(paparazzi, "map_media", "/api/ui/media", false, routes())
}
