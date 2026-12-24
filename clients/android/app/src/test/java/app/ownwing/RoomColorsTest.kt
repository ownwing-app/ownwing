package app.ownwing

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import app.ownwing.core.ModuleID
import app.ownwing.ui.Brand
import app.ownwing.ui.DayNight
import app.ownwing.ui.ModuleSeed
import app.ownwing.ui.Room
import app.ownwing.ui.RoomColors
import app.ownwing.ui.roomScheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A room's colours: the port of `app()` gives what `node docs/brand/system/tokens.mjs` prints, and every pair that carries words reads at 4.5:1. */
class RoomColorsTest {
    private fun hex(c: Color) = "#%06X".format(c.toArgb() and 0xFFFFFF)
    private fun hex(d: DayNight) = "${hex(d.day)} ${hex(d.night)}"

    /** Piece; paint, text and soft by day and by night. */
    private val expected = mapOf(
        "#FF7FA8" to listOf("#FF7FA8", "#FF7FA8 #A15376", "#975279 #FF8CB1", "#FFE8EF #4D3257"),
        "#36A9FF" to listOf("#36A9FF", "#36A9FF #266FAF", "#286CAD #4AB2FF", "#DBF0FF #1D3C6C"),
        "#9A7BFF" to listOf("#9A7BFF", "#9A7BFF #6F5ABE", "#6B58BB #AD94FF", "#EDE7FF #35316C"),
        "#FF6152" to listOf("#FF6152", "#FF6152 #B64845", "#A8464A #FF7769", "#FFE3E0 #4D2B42"),
        "#2DBE8D" to listOf("#2DBE8D", "#2DBE8D #207A65", "#22746A #42C598", "#D9F3EA #1B4150"),
        "#17B8C4" to listOf("#17B8C4", "#17B8C4 #127788", "#167189 #2EBFCA", "#D5F2F4 #15405D"),
        "#EE5596" to listOf("#EE5596", "#EE5596 #AA3F74", "#A54178 #F275AA", "#FCE0EC #492852"),
        // too dark for ink: lightened first
        "#2A8240" to listOf("#48945B", "#48945B #356C4B", "#3A7253 #71AC80", "#DEECE1 #213744"),
        "#5B5BD6" to listOf("#7979DD", "#7979DD #5859A6", "#5D5EB0 #9999E5", "#E7E7F9 #2D3163"),
    )

    @Test fun theSameColoursAsTheTokens() {
        for ((given, want) in expected) {
            val r = RoomColors.of(ModuleSeed.of(given))
            assertEquals(given, want, listOf(hex(r.piece), hex(r.paint), hex(r.text), hex(r.soft)))
            assertEquals("#14183D #FFFFFF", hex(r.on))
        }
    }

    @Test fun everyModuleHasItsPiece() {
        assertEquals("#FF7FA8", hex(ModuleSeed.of(ModuleID.PHOTOS)))
        assertEquals(ModuleID.entries.size, ModuleID.entries.map(ModuleSeed::of).toSet().size)
        assertEquals(Brand.pieces["steel"], ModuleSeed.of(null as String?))
    }

    @Test fun wordsReadOnWhatTheyStandOn() {
        val rooms = listOf(RoomColors.OwnWing) + ModuleID.entries.map { RoomColors.of(ModuleSeed.of(it)) } +
            listOf(null, "#8E24AA", "#000000", "#FFFFFF", "#FFEE00", "#2A8240").map { RoomColors.of(ModuleSeed.of(it)) }
        for (room in rooms) for (dark in listOf(false, true)) {
            val tag = "${hex(room.piece)} ${if (dark) "dark" else "light"}"
            fun reads(what: String, on: Color, ground: Color) = RoomColors.contrast(on, ground).let { assertTrue("$what $tag: $it", it >= 4.5) }
            val s = roomScheme(room, dark)
            reads("onPrimary", s.onPrimary, s.primary)
            reads("onPrimaryContainer", s.onPrimaryContainer, s.primaryContainer)
            reads("onSecondary", s.onSecondary, s.secondary)
            reads("onSecondaryContainer", s.onSecondaryContainer, s.secondaryContainer)
            reads("onTertiary", s.onTertiary, s.tertiary)
            reads("onTertiaryContainer", s.onTertiaryContainer, s.tertiaryContainer)
            reads("onError", s.onError, s.error)
            reads("onErrorContainer", s.onErrorContainer, s.errorContainer)
            reads("inverseOnSurface", s.inverseOnSurface, s.inverseSurface)
            reads("inversePrimary", s.inversePrimary, s.inverseSurface)
            reads("onSurfaceVariant on surfaceVariant", s.onSurfaceVariant, s.surfaceVariant)
            for (ground in listOf(s.background, s.surface, s.surfaceContainerLowest, s.surfaceContainerLow, s.surfaceContainer, s.surfaceContainerHigh, s.surfaceContainerHighest, s.surfaceBright, s.surfaceDim)) {
                reads("onSurface", s.onSurface, ground)
                reads("onSurfaceVariant", s.onSurfaceVariant, ground)
                reads("primary", s.primary, ground)
                if (ground != s.surfaceDim) reads("error", s.error, ground)
            }
            reads("onPrimaryFixed", s.onPrimaryFixed, s.primaryFixed)
            reads("onPrimaryFixedVariant", s.onPrimaryFixedVariant, s.primaryFixed)
            reads("onSecondaryFixed", s.onSecondaryFixed, s.secondaryFixedDim)
            reads("onSecondaryFixedVariant", s.onSecondaryFixedVariant, s.secondaryFixedDim)
            reads("onTertiaryFixed", s.onTertiaryFixed, s.tertiaryFixedDim)
            val r = Room.of(room, dark)
            reads("onPaint", r.onPaint, r.paint)
            reads("onPiece", r.onPiece, r.piece)
            reads("onInk", r.onInk, r.ink)
            reads("onBar", r.onBar, r.bar)
        }
    }
}
