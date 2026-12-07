package app.ownwing.ui

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import app.ownwing.R

/**
 * OwnWing's typeface on Android: **Google Sans Flex** (variable, SIL OFL 1.1, `res/font/google_sans_flex.ttf`,
 * licence in `assets/licenses/`). One family per text size so its optical-size axis (`opsz`) follows the size.
 */
object BrandFont {
    private val weights = listOf(400, 500, 600, 700, 800)
    private val cache = HashMap<Float, FontFamily>()

    /** The family for text of [size] (its `opsz`); the weights M3's styles use: 400, 500, 600, 700, 800. */
    fun family(size: TextUnit): FontFamily = cache.getOrPut(size.value) {
        FontFamily(weights.map { w ->
            Font(
                R.font.google_sans_flex, FontWeight(w),
                variationSettings = FontVariation.Settings(FontVariation.weight(w), FontVariation.opticalSizing(size)),
            )
        })
    }
}

/** The emphasized variant of a style: a heavier weight, same family and size (M3 Expressive's `…Emphasized`). */
private fun TextStyle.brand(weight: Int): TextStyle = copy(fontFamily = BrandFont.family(fontSize), fontWeight = FontWeight(weight))

/** Numbers that change (counts, sizes, times) keep their width: add to a style with `merge`. */
val TabularNumbers = TextStyle(fontFeatureSettings = "tnum")

/** M3's type scale in the brand font, plus the emphasized styles (heavier weights for titles, numbers and the hub's greeting). */
val OwnWingType: Typography = Typography().let { d ->
    d.copy(
        displayLarge = d.displayLarge.brand(400), displayMedium = d.displayMedium.brand(400), displaySmall = d.displaySmall.brand(400),
        headlineLarge = d.headlineLarge.brand(400), headlineMedium = d.headlineMedium.brand(400), headlineSmall = d.headlineSmall.brand(400),
        titleLarge = d.titleLarge.brand(400), titleMedium = d.titleMedium.brand(500), titleSmall = d.titleSmall.brand(500),
        bodyLarge = d.bodyLarge.brand(400), bodyMedium = d.bodyMedium.brand(400), bodySmall = d.bodySmall.brand(400),
        labelLarge = d.labelLarge.brand(500), labelMedium = d.labelMedium.brand(500), labelSmall = d.labelSmall.brand(500),
        displayLargeEmphasized = d.displayLarge.brand(800), displayMediumEmphasized = d.displayMedium.brand(800), displaySmallEmphasized = d.displaySmall.brand(800),
        headlineLargeEmphasized = d.headlineLarge.brand(700), headlineMediumEmphasized = d.headlineMedium.brand(700), headlineSmallEmphasized = d.headlineSmall.brand(700),
        titleLargeEmphasized = d.titleLarge.brand(700), titleMediumEmphasized = d.titleMedium.brand(700), titleSmallEmphasized = d.titleSmall.brand(700),
        bodyLargeEmphasized = d.bodyLarge.brand(600), bodyMediumEmphasized = d.bodyMedium.brand(600), bodySmallEmphasized = d.bodySmall.brand(600),
        labelLargeEmphasized = d.labelLarge.brand(700), labelMediumEmphasized = d.labelMedium.brand(700), labelSmallEmphasized = d.labelSmall.brand(700),
    )
}
