package app.ownwing.adaptive.ui

import app.ownwing.ui.isDark
import app.ownwing.ui.success
import app.ownwing.ui.warning
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.material3.ColorScheme
import androidx.compose.ui.graphics.toArgb
import com.materialkolor.hct.Hct

/** The extension's accent (its manifest colour, `launcher.color`): `accent`, and `accentSoft` its tint. */
val LocalAccent = compositionLocalOf<Color?> { null }

/** The document's colour, space, radius and text style tokens (README § 3) in OwnWing's values. */
object Tokens {
    // the system hues in Google's palette (the iPhone keeps Apple's), a step lighter in the dark scheme
    private val systemLight = mapOf(
        "red" to 0xFFD93025, "orange" to 0xFFE8710A, "yellow" to 0xFFF9AB00, "green" to 0xFF1E8E3E, "mint" to 0xFF00897B, "teal" to 0xFF129EAF,
        "cyan" to 0xFF1A9FD6, "blue" to 0xFF1A73E8, "indigo" to 0xFF5B5BD6, "purple" to 0xFF9334E6, "pink" to 0xFFD01884, "brown" to 0xFF8D6E63, "gray" to 0xFF80868B,
    )
    private val systemDark = mapOf(
        "red" to 0xFFF28B82, "orange" to 0xFFFCAD70, "yellow" to 0xFFFDD663, "green" to 0xFF81C995, "mint" to 0xFF5BD4C4, "teal" to 0xFF78D9EC,
        "cyan" to 0xFF8AB4F8, "blue" to 0xFF8AB4F8, "indigo" to 0xFFA0A0F0, "purple" to 0xFFD7AEFB, "pink" to 0xFFFF8BCB, "brown" to 0xFFBCAAA4, "gray" to 0xFF9AA0A6,
    )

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
            "accentSoft" -> a.copy(alpha = if (p.isDark) 0.22f else 0.14f)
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
            else -> (if (p.isDark) systemDark[s] else systemLight[s])?.let { Color(it) }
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

    /** A text style at the default size (sp: the font scale applies), on M3's type scale: the family is the theme's Google Sans Flex. */
    fun text(style: String?): TextStyle = when (style) {
        "largeTitle" -> TextStyle(fontSize = 32.sp, lineHeight = 40.sp, fontWeight = FontWeight.Bold)
        "title" -> TextStyle(fontSize = 28.sp, lineHeight = 36.sp, fontWeight = FontWeight.Bold)
        "title2" -> TextStyle(fontSize = 24.sp, lineHeight = 32.sp, fontWeight = FontWeight.Bold)
        "title3" -> TextStyle(fontSize = 20.sp, lineHeight = 28.sp, fontWeight = FontWeight.SemiBold)
        "headline" -> TextStyle(fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold)
        "callout" -> TextStyle(fontSize = 16.sp, lineHeight = 24.sp)
        "subheadline" -> TextStyle(fontSize = 14.sp, lineHeight = 20.sp)
        "footnote" -> TextStyle(fontSize = 12.sp, lineHeight = 16.sp)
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

/**
 * A document colour as a Material tonal pair (container, on-container), as Android 16's Settings circles do: the colour's hue
 * and chroma at fixed tones (light: container 90, glyph 10; dark: container 30, glyph 90). A near-grey colour stays grey.
 * Never a saturated fill with a white glyph.
 */
fun tonalPair(c: Color, dark: Boolean): Pair<Color, Color> {
    val h = Hct.fromInt(c.copy(alpha = 1f).toArgb())
    val chroma = h.chroma.coerceAtMost(40.0)
    fun tone(t: Double) = Color(Hct.from(h.hue, chroma, t).toInt())
    return if (dark) tone(30.0) to tone(90.0) else tone(90.0) to tone(10.0)
}

/** [tonalPair] in the current scheme's mode. */
@Composable
fun tonal(c: Color): Pair<Color, Color> {
    val dark = MaterialTheme.colorScheme.isDark
    return androidx.compose.runtime.remember(c, dark) { tonalPair(c, dark) }
}
