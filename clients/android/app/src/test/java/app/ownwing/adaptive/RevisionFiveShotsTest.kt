package app.ownwing.adaptive

import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

/**
 * Revision 5's `scanner` (packages/contracts/ui/examples/scanner.json), light and dark. The camera can't run in
 * Paparazzi, as on a phone without one: the example draws its `fallback` (a text field), and a scanner with none the plate.
 */
object ScannerShots {
    private const val PLATE = """{"version":1,"title":"Scan","state":{"code":null},"body":{"type":"vstack","padding":"md","children":[{"type":"scanner","bind":"code","cornerRadius":"card"}]}}"""

    fun transport() = FakeTransport(Fixtures.routes() + ("/api/ui/scanner/plate" to PLATE))
}

class Rev5LightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun scanner() = Shots.take(paparazzi, "rev5_scanner", "/api/ui/scanner", false)
    @Test fun plate() = Shots.take(paparazzi, "rev5_scanner_plate", "/api/ui/scanner/plate", false, ScannerShots.transport())
}

class Rev5DarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun scanner() = Shots.take(paparazzi, "rev5_scanner", "/api/ui/scanner", true)
    @Test fun plate() = Shots.take(paparazzi, "rev5_scanner_plate", "/api/ui/scanner/plate", true, ScannerShots.transport())
}
