package app.ownwing.ui

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.ownwing.R

/**
 * OwnWing's two typefaces on Android, both variable and under the SIL OFL 1.1 (`res/font/`, licences in `assets/licenses/`):
 * **Gabarito** 800 for what names things (titles, buttons, tabs, chips, app names, big numbers) and **Google Sans Flex** for
 * what is read. Flex gets one family per text size so its optical-size axis (`opsz`) follows the size.
 */
object BrandFont {
    private val weights = listOf(400, 500, 600, 700, 800)
    private val cache = HashMap<Float, FontFamily>()

    /** Gabarito: one weight does everything it is for. */
    val display: FontFamily = FontFamily(Font(R.font.gabarito, FontWeight.ExtraBold, variationSettings = FontVariation.Settings(FontVariation.weight(800))))

    /** The reading family for text of [size] (its `opsz`); the weights M3's styles use: 400, 500, 600, 700, 800. */
    fun family(size: TextUnit): FontFamily = cache.getOrPut(size.value) {
        FontFamily(weights.map { w ->
            Font(
                R.font.google_sans_flex, FontWeight(w),
                variationSettings = FontVariation.Settings(FontVariation.weight(w), FontVariation.opticalSizing(size)),
            )
        })
    }
}

private fun TextStyle.read(weight: Int): TextStyle = copy(fontFamily = BrandFont.family(fontSize), fontWeight = FontWeight(weight), letterSpacing = 0.sp)

/** A style in Gabarito 800, tracked tighter the larger it is. */
private fun TextStyle.name(tracking: Double, size: Int? = null, line: Int? = null): TextStyle = copy(
    fontFamily = BrandFont.display, fontWeight = FontWeight.ExtraBold, letterSpacing = tracking.em,
    fontSize = size?.sp ?: fontSize, lineHeight = line?.sp ?: lineHeight,
)

/** Numbers that change (counts, sizes, times) keep their width: add to a style with `merge`. */
val TabularNumbers = TextStyle(fontFeatureSettings = "tnum")

/**
 * M3's type scale in the two typefaces: display, headline, title and `labelLarge` (buttons, chips, tabs) name things,
 * body and the small labels are read. The large title is 40 sp ([Typography.displaySmall]).
 */
val OwnWingType: Typography = brandType(1.0)

/** The same scale for right-to-left scripts, whose letters join and are never tracked. */
val OwnWingTypeJoined: Typography = brandType(0.0)

private fun brandType(tight: Double): Typography = Typography().let { d ->
    val displayLarge = d.displayLarge.name(-0.04 * tight)
    val displayMedium = d.displayMedium.name(-0.035 * tight, 44, 46)
    val displaySmall = d.displaySmall.name(-0.03 * tight, 40, 44)
    val headlineLarge = d.headlineLarge.name(-0.03 * tight, 34, 36)
    val headlineMedium = d.headlineMedium.name(-0.02 * tight, 28, 32)
    val headlineSmall = d.headlineSmall.name(-0.02 * tight, 24, 28)
    val titleLarge = d.titleLarge.name(-0.015 * tight)
    val titleMedium = d.titleMedium.name(-0.01 * tight, 17, 22)
    val titleSmall = d.titleSmall.name(-0.005 * tight, 15, 20)
    val labelLarge = d.labelLarge.name(0.0, 15, 20)
    d.copy(
        displayLarge = displayLarge, displayMedium = displayMedium, displaySmall = displaySmall,
        headlineLarge = headlineLarge, headlineMedium = headlineMedium, headlineSmall = headlineSmall,
        titleLarge = titleLarge, titleMedium = titleMedium, titleSmall = titleSmall,
        bodyLarge = d.bodyLarge.read(400), bodyMedium = d.bodyMedium.read(400), bodySmall = d.bodySmall.read(500).copy(fontSize = 13.sp, lineHeight = 18.sp),
        labelLarge = labelLarge, labelMedium = d.labelMedium.read(500), labelSmall = d.labelSmall.read(500),
        displayLargeEmphasized = displayLarge, displayMediumEmphasized = displayMedium, displaySmallEmphasized = displaySmall,
        headlineLargeEmphasized = headlineLarge, headlineMediumEmphasized = headlineMedium, headlineSmallEmphasized = headlineSmall,
        titleLargeEmphasized = titleLarge, titleMediumEmphasized = titleMedium, titleSmallEmphasized = titleSmall,
        bodyLargeEmphasized = d.bodyLarge.read(600), bodyMediumEmphasized = d.bodyMedium.read(600), bodySmallEmphasized = d.bodySmall.read(600),
        labelLargeEmphasized = labelLarge, labelMediumEmphasized = d.labelMedium.read(700), labelSmallEmphasized = d.labelSmall.read(700),
    )
}
