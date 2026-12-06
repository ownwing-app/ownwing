package app.ownwing.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.ownwing.core.ModuleID

/** A module's brand colours, for marks (`AppMark`) and the adaptive renderer's colour tokens. Screens use `MaterialTheme.colorScheme` roles, never these. */
data class ModuleLook(val accent: Color, val accent2: Color, val accentInk: Color, val accentSoftLight: Color, val accentSoftDark: Color) {
    companion object {
        fun of(m: ModuleID): ModuleLook = when (m) {
            ModuleID.FILES -> ModuleLook(Color(0xFF5B6CFF), Color(0xFF4338CA), Color.White, Color(0xFFE8EAFF), Color(0xFF1E2147))
            ModuleID.PHOTOS -> ModuleLook(Color(0xFFFF8A3D), Color(0xFFE5484D), Color.White, Color(0xFFFFEEDF), Color(0xFF3A2314))
            ModuleID.CALENDAR -> ModuleLook(Color(0xFFC8282E), Color(0xFFA81F25), Color.White, Color(0xFFFDECEC), Color(0xFF3A1616))
            ModuleID.REMINDERS -> ModuleLook(Color(0xFF008474), Color(0xFF006B5E), Color.White, Color(0xFFE0F4F0), Color(0xFF0F2E2A))
            ModuleID.CONTACTS -> ModuleLook(Color(0xFF5B6983), Color(0xFF46536A), Color.White, Color(0xFFECEFF4), Color(0xFF232831))
            ModuleID.NOTES -> ModuleLook(Color(0xFFBF4E0A), Color(0xFFA23E08), Color.White, Color(0xFFFFEBDD), Color(0xFF3A2414))
        }
        /** An app OwnWing ID lists with its own colour (a web app, an extension), else grey. */
        fun of(hex: String?): ModuleLook {
            val c = hex?.removePrefix("#")?.takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) } ?: Color(0xFF8E8E94)
            return ModuleLook(c, c.copy(alpha = 1f).darken(), Color.White, Color(0xFFEDEDF0), Color(0xFF2A2A2E))
        }
        private fun Color.darken() = Color(red * 0.8f, green * 0.8f, blue * 0.8f, alpha)
    }
}

/**
 * The spacing scale, the same lengths as the web's `--space-*` and the iPhone's `Space` (ownwing-design tokens.md
 * § Spacing and components; the adaptive UI's README § 3). Every distance between things is one of these.
 */
object Space {
    val xxs = 2.dp
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 24.dp
    val xxl = 32.dp
}

/**
 * The components' own measures: 16 dp page margins; 28 dp from a group (or its footer) to the next group's title,
 * which is [groupGap] plus the header's own 8 dp; 8 dp between controls; the segmented control's 40 dp.
 */
object Metrics {
    val pageMargin = Space.lg
    val groupGap = 20.dp
    val controlGap = Space.sm
    val tile = 40.dp
    val segmentHeight = 40.dp
}

/** Roles Material has no name for: the green of "done" and the amber of "careful", with their containers; tones chosen per mode. */
@Immutable
class ExtendedColors(
    val success: Color, val onSuccess: Color, val successContainer: Color, val onSuccessContainer: Color,
    val warning: Color, val onWarning: Color, val warningContainer: Color, val onWarningContainer: Color,
) {
    companion object {
        val light = ExtendedColors(
            Color(0xFF1B7A32), Color(0xFFFFFFFF), Color(0xFFB8F0BF), Color(0xFF00210A),
            Color(0xFF8A5100), Color(0xFFFFFFFF), Color(0xFFFFDDB6), Color(0xFF2C1700),
        )
        val dark = ExtendedColors(
            Color(0xFF7DDB8F), Color(0xFF00390F), Color(0xFF0A5322), Color(0xFFB8F0BF),
            Color(0xFFFFB95C), Color(0xFF492900), Color(0xFF673D00), Color(0xFFFFDDB6),
        )
    }
}

private val LocalExtendedColors = staticCompositionLocalOf { ExtendedColors.light }

/** `MaterialTheme.extended.success` and the other extended roles. */
val MaterialTheme.extended: ExtendedColors @Composable @ReadOnlyComposable get() = LocalExtendedColors.current

/** The extended `success` and `warning` roles of this scheme's mode, for code that has a `ColorScheme` and no composition. */
val ColorScheme.success: Color get() = (if (isDark) ExtendedColors.dark else ExtendedColors.light).success
val ColorScheme.warning: Color get() = (if (isDark) ExtendedColors.dark else ExtendedColors.light).warning

/** True for a dark scheme (its surface is dark): what the adaptive renderer and a few custom drawings ask. */
val ColorScheme.isDark: Boolean get() = surface.luminance() < 0.5f

/** The person's two appearance choices, read by every (nested) `OwnWingTheme`. */
@Immutable
class ThemeSettings(val appearance: String = "system", val wallpaperColors: Boolean = false)

val LocalThemeSettings = staticCompositionLocalOf { ThemeSettings() }

/**
 * The app's look: `MaterialExpressiveTheme` with a Fidelity scheme from [seed] (or the [module]'s seed, else
 * OwnWing blue), light or dark by [appearance] (`system` follows the phone), expressive motion, the shape
 * scale and the brand type scale. With [wallpaperColors] (Android 12+) the scheme is the phone's wallpaper's.
 * The outermost call sets [appearance] and [wallpaperColors]; a nested one (a module's) only changes the seed.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun OwnWingTheme(
    appearance: String? = null,
    wallpaperColors: Boolean? = null,
    module: ModuleID? = null,
    seed: Color? = null,
    content: @Composable () -> Unit,
) {
    val inherited = LocalThemeSettings.current
    val settings = if (appearance == null && wallpaperColors == null) inherited
    else ThemeSettings(appearance ?: inherited.appearance, wallpaperColors ?: inherited.wallpaperColors)
    val dark = when (settings.appearance) {
        "light" -> false
        "dark" -> true
        else -> isSystemInDarkTheme()
    }
    val base = seed ?: module?.let(ModuleSeed::of) ?: ModuleSeed.OwnWing
    val context = LocalContext.current
    val wallpaper = settings.wallpaperColors && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val scheme = remember(base, dark, wallpaper) {
        if (wallpaper) (if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)) else fidelityScheme(base, dark)
    }
    CompositionLocalProvider(LocalThemeSettings provides settings, LocalExtendedColors provides if (dark) ExtendedColors.dark else ExtendedColors.light) {
        MaterialExpressiveTheme(colorScheme = scheme, motionScheme = MotionScheme.expressive(), shapes = OwnWingShapes, typography = OwnWingType) {
            if (appearance != null || wallpaperColors != null) SystemBarIcons(!dark)
            content()
        }
    }
}
