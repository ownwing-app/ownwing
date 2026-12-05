package app.ownwing

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import app.ownwing.core.ModuleID
import app.ownwing.ui.ModuleSeed
import app.ownwing.ui.fidelityScheme
import com.materialkolor.hct.Hct
import kotlin.math.abs
import kotlin.math.pow
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Fidelity schemes grown from each place's seed: text reads at 4.5:1 on its surface, light and dark, and the primary keeps the seed's hue. */
class SchemeTest {
    private val seeds = listOf(ModuleSeed.OwnWing) + ModuleID.entries.map(ModuleSeed::of) + ModuleSeed.of("#8E24AA") + ModuleSeed.of(null)

    private fun lum(c: Color): Double {
        fun ch(v: Float): Double { val x = v.toDouble(); return if (x <= 0.03928) x / 12.92 else ((x + 0.055) / 1.055).pow(2.4) }
        return 0.2126 * ch(c.red) + 0.7152 * ch(c.green) + 0.0722 * ch(c.blue)
    }
    private fun contrast(a: Color, b: Color): Double { val l1 = lum(a); val l2 = lum(b); return (maxOf(l1, l2) + 0.05) / (minOf(l1, l2) + 0.05) }

    @Test fun textReadsOnItsSurface() {
        for (seed in seeds) for (dark in listOf(false, true)) {
            val s = fidelityScheme(seed, dark)
            val tag = "%08X %s".format(seed.toArgb(), if (dark) "dark" else "light")
            assertTrue("onSurface $tag", contrast(s.onSurface, s.surface) >= 7.0)
            assertTrue("onSurfaceVariant on surfaceContainer $tag", contrast(s.onSurfaceVariant, s.surfaceContainer) >= 4.5)
            assertTrue("onPrimary $tag", contrast(s.onPrimary, s.primary) >= 4.5)
            assertTrue("onPrimaryContainer $tag", contrast(s.onPrimaryContainer, s.primaryContainer) >= 4.5)
            assertTrue("onErrorContainer $tag", contrast(s.onErrorContainer, s.errorContainer) >= 4.5)
            assertTrue("primary on surface $tag", contrast(s.primary, s.surface) >= 3.0)
        }
    }

    @Test fun primaryKeepsTheSeedsHue() {
        for (seed in seeds) {
            val want = Hct.fromInt(seed.toArgb())
            if (want.chroma < 16) continue // greys have no hue to keep
            for (dark in listOf(false, true)) {
                val got = Hct.fromInt(fidelityScheme(seed, dark).primary.toArgb())
                val d = abs(got.hue - want.hue).let { minOf(it, 360 - it) }
                assertTrue("hue of %08X %s: %.0f vs %.0f".format(seed.toArgb(), if (dark) "dark" else "light", got.hue, want.hue), d < 12)
            }
        }
    }

    @Test fun surfacesGetOnlyAFaintTint() {
        for (seed in seeds) for (dark in listOf(false, true)) {
            val c = Hct.fromInt(fidelityScheme(seed, dark).surface.toArgb()).chroma
            assertTrue("surface chroma $c", c < 12)
        }
    }
}
