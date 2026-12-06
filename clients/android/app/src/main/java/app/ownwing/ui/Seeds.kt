package app.ownwing.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import android.os.Build
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import app.ownwing.core.ModuleID
import com.materialkolor.dynamiccolor.DynamicColor
import com.materialkolor.dynamiccolor.MaterialDynamicColors
import com.materialkolor.hct.Hct
import com.materialkolor.scheme.DynamicScheme
import com.materialkolor.scheme.SchemeFidelity
import com.materialkolor.scheme.SchemeTonalSpot

/**
 * The seed colour of each place: a full tonal scheme grows from it (`fidelityScheme`). OwnWing blue for
 * the hub, Settings and OwnWing ID, each module its own brand colour, an extension its `launcher.color`
 * (the table is in `.claude/skills/ownwing-android/references/material.md`).
 */
object ModuleSeed {
    val OwnWing = Color(0xFF1068F0)
    private val neutral = Color(0xFF5B6983)

    fun of(m: ModuleID): Color = when (m) {
        ModuleID.FILES -> Color(0xFF5B6CFF)
        ModuleID.PHOTOS -> Color(0xFFFF8A3D)
        ModuleID.NOTES -> Color(0xFFBF4E0A)
        ModuleID.CALENDAR -> Color(0xFFC8282E)
        ModuleID.REMINDERS -> Color(0xFF008474)
        ModuleID.CONTACTS -> Color(0xFF5B6983)
    }

    /** An app OwnWing ID lists with its own `#rrggbb` colour, else a calm slate. */
    fun of(hex: String?): Color =
        hex?.removePrefix("#")?.takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) } ?: neutral
}

/**
 * A Material 3 `ColorScheme` from a seed in the Fidelity style (Material Color Utilities' `SchemeFidelity`):
 * the primary stays the brand colour. Surfaces, outlines and the neutral roles come from the same seed's
 * Tonal Spot scheme (neutral chroma 6), as Google's own apps do: Fidelity's neutrals follow the seed's chroma and
 * turn a strong brand colour (Calendar's red) into a pink page. Light or dark.
 */
fun fidelityScheme(seed: Color, dark: Boolean, contrast: Double = 0.0): ColorScheme {
    val s: DynamicScheme = SchemeFidelity(Hct.fromInt(seed.toArgb()), dark, contrast)
    val n: DynamicScheme = SchemeTonalSpot(Hct.fromInt(seed.toArgb()), dark, contrast)
    val c = MaterialDynamicColors()
    fun r(d: DynamicColor) = Color(d.getArgb(s))
    fun q(d: DynamicColor) = Color(d.getArgb(n))
    return (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = r(c.primary()), onPrimary = r(c.onPrimary()), primaryContainer = r(c.primaryContainer()), onPrimaryContainer = r(c.onPrimaryContainer()), inversePrimary = r(c.inversePrimary()),
        secondary = r(c.secondary()), onSecondary = r(c.onSecondary()), secondaryContainer = r(c.secondaryContainer()), onSecondaryContainer = r(c.onSecondaryContainer()),
        tertiary = r(c.tertiary()), onTertiary = r(c.onTertiary()), tertiaryContainer = r(c.tertiaryContainer()), onTertiaryContainer = r(c.onTertiaryContainer()),
        background = q(c.background()), onBackground = q(c.onBackground()),
        surface = q(c.surface()), onSurface = q(c.onSurface()), surfaceVariant = q(c.surfaceVariant()), onSurfaceVariant = q(c.onSurfaceVariant()), surfaceTint = r(c.surfaceTint()),
        inverseSurface = q(c.inverseSurface()), inverseOnSurface = q(c.inverseOnSurface()),
        error = r(c.error()), onError = r(c.onError()), errorContainer = r(c.errorContainer()), onErrorContainer = r(c.onErrorContainer()),
        outline = q(c.outline()), outlineVariant = q(c.outlineVariant()), scrim = r(c.scrim()),
        surfaceBright = q(c.surfaceBright()), surfaceDim = q(c.surfaceDim()), surfaceContainer = q(c.surfaceContainer()), surfaceContainerHigh = q(c.surfaceContainerHigh()),
        surfaceContainerHighest = q(c.surfaceContainerHighest()), surfaceContainerLow = q(c.surfaceContainerLow()), surfaceContainerLowest = q(c.surfaceContainerLowest()),
    )
}

/**
 * The hue pairs of [SettingsIcon] (Android 16 Settings' circles): a fixed seed each, run through Material Color
 * Utilities (the seed's hue and chroma at fixed tones): light = container tone 90 with a tone 10 glyph, dark = container
 * tone 30 with a tone 90 glyph. With Settings › Appearance › Wallpaper colours on, [colors] is the dynamic scheme's own
 * primary, secondary and tertiary containers instead ([role]).
 */
enum class SettingsHue(private val seed: Color, private val role: Int) {
    Blue(Color(0xFF1A73E8), 0), Green(Color(0xFF1E8E3E), 1), Yellow(Color(0xFFF9AB00), 2), Pink(Color(0xFFD01884), 2),
    Purple(Color(0xFF8430CE), 0), Teal(Color(0xFF12A4AF), 1), Orange(Color(0xFFE8710A), 2), Grey(Color(0xFF5F6368), 3);

    /** The container and glyph colours in a light or dark scheme (`SettingsHue` from its seed's hue and chroma). */
    fun pair(dark: Boolean): Pair<Color, Color> {
        val h = Hct.fromInt(seed.toArgb())
        val chroma = if (this == Grey) 8.0 else h.chroma.coerceAtMost(40.0)
        fun tone(t: Double) = Color(Hct.from(h.hue, chroma, t).toInt())
        return if (dark) tone(30.0) to tone(90.0) else tone(90.0) to tone(10.0)
    }

    /** What to draw now: [pair] in the current scheme's mode, or the wallpaper scheme's containers when the person chose wallpaper colours. */
    @Composable
    fun colors(): Pair<Color, Color> {
        val scheme = MaterialTheme.colorScheme
        val dark = scheme.isDark
        if (LocalThemeSettings.current.wallpaperColors && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) return when (role) {
            0 -> scheme.primaryContainer to scheme.onPrimaryContainer
            1 -> scheme.secondaryContainer to scheme.onSecondaryContainer
            2 -> scheme.tertiaryContainer to scheme.onTertiaryContainer
            else -> scheme.surfaceVariant to scheme.onSurfaceVariant
        }
        return remember(this, dark) { pair(dark) }
    }
}
