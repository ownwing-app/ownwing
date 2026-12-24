package app.ownwing.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LocalContentColor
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
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.ownwing.core.ModuleID

/**
 * The spacing scale, the same lengths as the web's `--space-*` and the iPhone's `Space` (the design system's
 * tokens; the adaptive UI's README § 3). Every distance between things is one of these.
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
    val segmentHeight = 44.dp
}

/** Roles Material has no name for: the green of "done" and the gold ground of "careful", with their containers. */
@Immutable
class ExtendedColors(
    val success: Color, val onSuccess: Color, val successContainer: Color, val onSuccessContainer: Color,
    val warning: Color, val onWarning: Color, val warningContainer: Color, val onWarningContainer: Color,
) {
    companion object {
        private fun of(dark: Boolean) = ExtendedColors(
            Brand.success.of(dark), Brand.surface.of(dark), if (dark) Color(0xFF123F3B) else Color(0xFFD5F3E6), Brand.success.of(dark),
            // gold is no colour for words: a warning is written in ink, and its ground is gold's soft one
            Brand.ink.of(dark), Brand.onInk.of(dark), Brand.goldSoft.of(dark), Brand.ink.of(dark),
        )
        val light = of(false)
        val dark = of(true)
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

private val LocalRoom = staticCompositionLocalOf { Room.of(RoomColors.OwnWing, false) }
private val LocalRoomColors = staticCompositionLocalOf { RoomColors.OwnWing }

/** The room's own colours beside Material's roles: `MaterialTheme.room.wall`, `.paint`, `.piece`, `.bar`. */
val MaterialTheme.room: Room @Composable @ReadOnlyComposable get() = LocalRoom.current

/** The logo at the start of the room's top row, drawn at the height asked: the module's, an extension's, or OwnWing's own. */
val LocalRoomMark = staticCompositionLocalOf<@Composable (Dp) -> Unit> { { h -> OwnWingMark(h) } }

/** The person's two appearance choices, read by every (nested) `OwnWingTheme`. */
@Immutable
class ThemeSettings(val appearance: String = "system", val wallpaperColors: Boolean = false)

val LocalThemeSettings = staticCompositionLocalOf { ThemeSettings() }

/**
 * The app's look: `MaterialExpressiveTheme` painted in the [module]'s colour, or an extension's [seed], else the colour
 * around it (OwnWing's own at the top); light or dark by [appearance] (`system` follows the phone). With [wallpaperColors] (Android 12+) the scheme and the
 * paint are the phone's wallpaper's. [mark] is the logo of the room, the module's own unless given.
 * The outermost call sets [appearance] and [wallpaperColors]; a nested one (a module's) only changes the room.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun OwnWingTheme(
    appearance: String? = null,
    wallpaperColors: Boolean? = null,
    module: ModuleID? = null,
    seed: Color? = null,
    mark: (@Composable (Dp) -> Unit)? = null,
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
    val colors = (seed ?: module?.let(ModuleSeed::of))?.let(RoomColors::of) ?: LocalRoomColors.current
    val context = LocalContext.current
    val wallpaper = settings.wallpaperColors && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val (scheme, room) = remember(colors, dark, wallpaper) {
        if (wallpaper) (if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)).let { it to Room.of(it) }
        else roomScheme(colors, dark) to Room.of(colors, dark)
    }
    val logo = mark ?: module?.let { m -> @Composable { h: Dp -> ModuleMark(m, h) } } ?: LocalRoomMark.current
    CompositionLocalProvider(
        LocalThemeSettings provides settings, LocalExtendedColors provides if (dark) ExtendedColors.dark else ExtendedColors.light,
        LocalRoom provides room, LocalRoomColors provides colors, LocalRoomMark provides logo, LocalRoomFrame provides null, LocalOnWall provides false,
    ) {
        MaterialExpressiveTheme(colorScheme = scheme, motionScheme = MotionScheme.expressive(), shapes = OwnWingShapes, typography = if (LocalLayoutDirection.current == LayoutDirection.Rtl) OwnWingTypeJoined else OwnWingType) {
            CompositionLocalProvider(LocalContentColor provides scheme.onSurface, LocalTextSelectionColors provides TextSelectionColors(scheme.primary, Brand.gold.day.copy(alpha = if (dark) 0.35f else 0.6f))) {
                if (appearance != null || wallpaperColors != null) SystemBarIcons(!dark)
                content()
            }
        }
    }
}
