package app.ownwing

import androidx.compose.runtime.Composable
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.calendar.CalMode
import app.ownwing.core.ModuleID
import app.ownwing.photos.PhotosScenes
import app.ownwing.photos.PhotosShots
import app.ownwing.ui.OwnWingTheme
import org.junit.Rule
import org.junit.Test

/**
 * The store pictures (F-Droid's), 1080 x 2174 as a phone draws them: `clients/android/scripts/store-shots.sh` takes them
 * and puts them in fastlane/metadata/android/en-US/images/phoneScreenshots/, in this order.
 */
class StoreShotsTest {
    @get:Rule val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(screenWidth = 1080, screenHeight = 2174),
        theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1, useDeviceResolution = true,
    )

    private fun take(n: Int, screen: @Composable () -> Unit) = paparazzi.snapshot("store_$n") { screen() }

    @Test fun home() = take(1) { HubShots.Hub(false) }
    @Test fun photos() = take(2) { PhotosShots.Frame("light") { PhotosScenes.Library() } }
    @Test fun calendar() = take(3) { PimShots.CalendarHome(false, CalMode.MONTH) }
    @Test fun files() = take(4) { OwnWingTheme("light", module = ModuleID.FILES) { FilesShots.Drive(grid = true) } }
    @Test fun notes() = take(5) { OwnWingTheme("light", module = ModuleID.NOTES) { NotesShots.Home() } }
    @Test fun reminders() = take(6) { PimShots.RemindersToday(false, 2) }
}
