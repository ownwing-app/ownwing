package app.ownwing.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import app.ownwing.core.ModuleID

/** The one bright colour of each place; [RoomColors] works everything else out. */
object ModuleSeed {
    fun of(m: ModuleID): Color = Brand.pieces.getValue(m.id)

    /** An app OwnWing lists with its own `#rrggbb` colour, else steel. */
    fun of(hex: String?): Color =
        hex?.removePrefix("#")?.takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) } ?: Brand.pieces.getValue("steel")
}

/** The Material roles of a room: the sheet, its wells and lines from [Brand], the accents from the room's colour. */
fun roomScheme(room: RoomColors, dark: Boolean): ColorScheme {
    fun DayNight.now() = of(dark)
    val b = Brand
    val text = room.text.now()
    val soft = room.soft.now()
    return (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = text, onPrimary = b.surface.now(), primaryContainer = soft, onPrimaryContainer = text, inversePrimary = b.onBar.now(),
        secondary = b.ink2.now(), onSecondary = b.surface.now(), secondaryContainer = soft, onSecondaryContainer = text,
        tertiary = b.ink.now(), onTertiary = b.onInk.now(), tertiaryContainer = b.well.now(), onTertiaryContainer = b.ink.now(),
        background = b.ground.now(), onBackground = b.ink.now(),
        surface = b.surface.now(), onSurface = b.ink.now(), surfaceVariant = b.well.now(), onSurfaceVariant = b.ink2.now(), surfaceTint = b.surface.now(),
        inverseSurface = b.bar.now(), inverseOnSurface = b.onBar.now(),
        error = b.danger.now(), onError = b.surface.now(), errorContainer = b.dangerSoft.now(), onErrorContainer = b.danger.now(),
        outline = b.edge.now(), outlineVariant = b.line.now(), scrim = b.ground.night,
        surfaceBright = b.surface.now(), surfaceDim = b.well.now(),
        // tiles lie on the sheet in the ground's colour; sheets, menus and dialogs are the sheet's own; wells are for fields and presses
        surfaceContainerLowest = b.surface.now(), surfaceContainerLow = b.surface.now(), surfaceContainer = b.ground.now(),
        surfaceContainerHigh = b.well.now(), surfaceContainerHighest = b.well.now(),
        primaryFixed = room.soft.day, primaryFixedDim = room.soft.day, onPrimaryFixed = b.ink.day, onPrimaryFixedVariant = room.text.day,
        secondaryFixed = b.well.day, secondaryFixedDim = b.line.day, onSecondaryFixed = b.ink.day, onSecondaryFixedVariant = b.ink2.day,
        tertiaryFixed = b.goldSoft.day, tertiaryFixedDim = b.gold.day, onTertiaryFixed = b.ink.day, onTertiaryFixedVariant = b.ink.day,
    )
}

/**
 * What Material has no role for: the [wall] of the room (its pale colour behind the top row, [ink] on it), the [paint] of its main
 * button and what stands on it, its bright [piece], the [ink] capsule of the open
 * place on the wall, the floating [bar], and the quiet [ground] a bird or the house stands in front of.
 */
@Immutable
class Room(
    val paint: Color, val onPaint: Color, val piece: Color, val onPiece: Color, val ink: Color, val onInk: Color,
    val bar: Color, val onBar: Color, val ground: Color, val wall: Color,
) {
    companion object {
        fun of(c: RoomColors, dark: Boolean) = Room(
            c.paint.of(dark), c.on.of(dark), c.piece, Brand.ink.day, Brand.ink.of(dark), Brand.onInk.of(dark),
            Brand.bar.of(dark), Brand.onBar.of(dark), if (dark) Brand.dusk.night else Brand.blueSoft.day, c.soft.of(dark),
        )

        /** The same parts from the phone's wallpaper. */
        fun of(s: ColorScheme) = Room(
            s.primary, s.onPrimary, s.primary, s.onPrimary, s.onSurface, s.surface,
            s.inverseSurface, s.inverseOnSurface, if (s.isDark) s.surfaceContainerHigh else s.background, s.primaryContainer,
        )
    }
}
