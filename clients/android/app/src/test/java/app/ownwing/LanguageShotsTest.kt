package app.ownwing

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.Paparazzi
import app.ownwing.app.LanguageList
import app.ownwing.core.LanguageApp
import app.ownwing.core.LanguageRules
import app.ownwing.core.t
import app.ownwing.ui.LanguageNotice
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.TonalPushedTopBar
import org.junit.Rule
import org.junit.Test

/** Settings › Language with an app that has two languages and one that has none, and the notice that one shows (decision 0024). */
private object LanguageShots {
    private val apps = listOf(
        LanguageApp("OwnWing") { it in setOf("en", "fr", "ar", "ja") },
        LanguageApp("Pomodoro", LanguageRules.speaksTags(listOf("fr", "ar"))),
        LanguageApp("Sample Notes", LanguageRules.speaksTags(emptyList())),
    )

    @Composable
    fun Page(dark: Boolean) {
        HubShots
        OwnWingTheme(if (dark) "dark" else "light") {
            Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
                Box(Modifier.fillMaxSize()) {
                    Column {
                        TonalPushedTopBar(t("android.settings.language", "Language"), onBack = {}, scrollBehavior = null, container = MaterialTheme.colorScheme.surface)
                        Column(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) { LanguageList("fr", LanguageRules.coverage(apps, "fr"), null) {} }
                    }
                    LanguageNotice("Sample Notes", LanguageRules.match("fr")!!, Modifier.align(Alignment.BottomCenter).padding(16.dp)) {}
                }
            }
        }
    }
}

class LanguageLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun language() = paparazzi.snapshot("language_light") { LanguageShots.Page(false) }
}

class LanguageDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = HubShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun language() = paparazzi.snapshot("language_dark") { LanguageShots.Page(true) }
}
