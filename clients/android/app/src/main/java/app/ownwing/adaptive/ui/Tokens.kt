package app.ownwing.adaptive.ui

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.ui.BrandFont
import app.ownwing.ui.RoomColors
import app.ownwing.ui.isDark
import app.ownwing.ui.success
import app.ownwing.ui.warning

/** The `accent` token: the paint of the extension's room (its manifest colour, `launcher.color`), for fills; `accentSoft` is its soft ground. */
val LocalAccent = compositionLocalOf<Color?> { null }

/** The document's colour, space, radius and text style tokens (README § 3) in OwnWing's values. */
object Tokens {
    /** The colours a document names, each one of the brand's (README § 3): a room's `paint` as a fill, its `text` as words and glyphs. */
    val named = mapOf(
        "red" to 0xFFFF6152, "orange" to 0xFFFF9A3D, "yellow" to 0xFFFFC83D, "green" to 0xFF2DBE8D, "mint" to 0xFFA3D43B, "teal" to 0xFF17B8C4,
        "cyan" to 0xFF36A9FF, "blue" to 0xFF3B6CFF, "indigo" to 0xFF323B78, "purple" to 0xFF9A7BFF, "pink" to 0xFFFF7FA8, "brown" to 0xFFD9A066, "gray" to 0xFF8FA9CC,
    ).mapValues { RoomColors.of(Color(it.value)) }

    /** The colour as words or a thin glyph (4.5:1 on every ground); [color] is the same one as a fill. */
    fun words(v: Any?, p: ColorScheme, accent: Color?): Color? =
        if (v == "accent") p.primary else named[v]?.text?.of(p.isDark) ?: color(v, p, accent)

    /** A colour token or `#RRGGBB[AA]`; null for anything else (the property takes its default). */
    fun color(v: Any?, p: ColorScheme, accent: Color?): Color? {
        val s = v as? String ?: return null
        if (s.startsWith("#")) {
            val h = s.substring(1)
            val n = h.toLongOrNull(16) ?: return null
            return when (h.length) {
                6 -> Color(0xFF000000 or n)
                8 -> Color(((n and 0xFF) shl 24) or (n shr 8))
                else -> null
            }
        }
        val a = accent ?: p.primary
        return when (s) {
            "accent" -> a
            "accentSoft" -> p.primaryContainer
            "ink" -> p.onSurface
            "ink2" -> p.onSurfaceVariant
            "ink3" -> p.outline
            "canvas" -> p.surface
            "surface" -> p.surfaceContainer
            "surface2" -> p.surfaceContainerHigh
            "surface3" -> p.surfaceContainerHighest
            "line" -> p.outlineVariant
            "lineStrong" -> p.outline
            "primary" -> p.onSurface
            "primaryInk" -> p.surface
            "danger" -> p.error
            "success" -> p.success
            "warning" -> p.warning
            "clear" -> Color.Transparent
            else -> named[s]?.paint?.of(p.isDark)
        }
    }

    fun space(v: Any?): Dp? = when (v) {
        is Double -> v.dp
        "none" -> 0.dp; "xxs" -> 2.dp; "xs" -> 4.dp; "sm" -> 8.dp; "md" -> 12.dp; "lg" -> 16.dp; "xl" -> 24.dp; "xxl" -> 32.dp
        else -> null
    }

    fun radius(v: Any?, height: Dp? = null): Dp? = when (v) {
        is Double -> v.dp
        "none" -> 0.dp; "small" -> 8.dp; "control" -> 16.dp; "card" -> 24.dp; "sheet" -> 28.dp
        "pill" -> height?.div(2) ?: 999.dp
        else -> null
    }

    const val READABLE = 680

    /** A text style at the default size (sp: the font scale applies), on M3's type scale: titles in Gabarito, what is read in Google Sans Flex. */
    fun text(style: String?): TextStyle = plain(style).let { if (it.fontFamily == null) it.copy(fontFamily = BrandFont.family(it.fontSize)) else it }

    private fun plain(style: String?): TextStyle = when (style) {
        "largeTitle" -> TextStyle(fontSize = 32.sp, lineHeight = 40.sp, fontFamily = BrandFont.display, fontWeight = FontWeight.ExtraBold)
        "title" -> TextStyle(fontSize = 28.sp, lineHeight = 36.sp, fontFamily = BrandFont.display, fontWeight = FontWeight.ExtraBold)
        "title2" -> TextStyle(fontSize = 24.sp, lineHeight = 32.sp, fontFamily = BrandFont.display, fontWeight = FontWeight.ExtraBold)
        "title3" -> TextStyle(fontSize = 20.sp, lineHeight = 28.sp, fontFamily = BrandFont.display, fontWeight = FontWeight.ExtraBold)
        "headline" -> TextStyle(fontSize = 16.sp, lineHeight = 24.sp, fontFamily = BrandFont.display, fontWeight = FontWeight.ExtraBold)
        "callout" -> TextStyle(fontSize = 16.sp, lineHeight = 24.sp)
        "subheadline" -> TextStyle(fontSize = 14.sp, lineHeight = 20.sp)
        "footnote" -> TextStyle(fontSize = 13.sp, lineHeight = 16.sp)
        "caption" -> TextStyle(fontSize = 12.sp, lineHeight = 16.sp)
        "caption2" -> TextStyle(fontSize = 11.sp, lineHeight = 16.sp)
        else -> TextStyle(fontSize = 16.sp, lineHeight = 24.sp)
    }

    fun weight(v: Any?): FontWeight? = when (v) {
        "ultraLight" -> FontWeight.ExtraLight; "thin" -> FontWeight.Thin; "light" -> FontWeight.Light; "regular" -> FontWeight.Normal
        "medium" -> FontWeight.Medium; "semibold" -> FontWeight.SemiBold; "bold" -> FontWeight.Bold; "heavy" -> FontWeight.ExtraBold; "black" -> FontWeight.Black
        else -> null
    }

    /** `padding`: a space, or `{all, horizontal, vertical, top, bottom, start, end}` (later keys win). */
    fun padding(v: Any?, dir: LayoutDirection): PaddingValues? {
        Tokens.space(v)?.let { return PaddingValues(it) }
        val m = v as? Map<*, *> ?: return null
        var top = 0.dp; var bottom = 0.dp; var start = 0.dp; var end = 0.dp
        for ((k, x) in m) {
            val d = space(x) ?: continue
            when (k) {
                "all" -> { top = d; bottom = d; start = d; end = d }
                "horizontal" -> { start = d; end = d }
                "vertical" -> { top = d; bottom = d }
                "top" -> top = d
                "bottom" -> bottom = d
                "start" -> start = d
                "end" -> end = d
            }
        }
        return PaddingValues(start = start, top = top, end = end, bottom = bottom)
    }
}

@Composable
fun palette(): ColorScheme = MaterialTheme.colorScheme.withInk(LocalInk.current)

/** A document colour as a soft ground and what stands on it: worked out as a room's own (`RoomColors`), so the glyph always reads. */
fun tonalPair(c: Color, dark: Boolean): Pair<Color, Color> = RoomColors.of(c.copy(alpha = 1f)).let { it.soft.of(dark) to it.text.of(dark) }

/** [tonalPair] in the current scheme's mode. */
@Composable
fun tonal(c: Color): Pair<Color, Color> = tonalPair(c, MaterialTheme.colorScheme.isDark)
