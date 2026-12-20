package app.ownwing.adaptive

import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.doc.JsonValues
import app.ownwing.adaptive.model.EnvStore
import app.ownwing.adaptive.ui.AdaptiveIcons
import app.ownwing.ui.symbols.Sym
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The layout rules the Compose views follow (packages/contracts/ui/README.md § 4.3, § 4.4, § 5): the tabs' rail on a
 * phone on its side, `grow` through an `if`, the buttons' sizes, the tab page as `env`'s size, the filled glyphs.
 */
class AdaptiveLayoutTest {
    private val contracts = File(System.getProperty("ownwing.contracts")!!)

    @Test fun tabsTakeARailOnlyOnAPhoneOnItsSide() {
        assertTrue(LayoutMath.tabsRail(851.0, 393.0)) // a Pixel 5 on its side
        assertFalse(LayoutMath.tabsRail(393.0, 851.0)) // upright
        assertFalse(LayoutMath.tabsRail(1280.0, 800.0)) // a tablet on its side: tall enough for the bar
        assertFalse(LayoutMath.tabsRail(470.0, 470.0)) // square
    }

    @Test fun growReadsThroughIfAndSwitch() {
        // the raw values stand in for the evaluated properties
        val prop = { b: Block, k: String -> b[k] }
        val text = """{"type":"text","text":"Write","grow":1}"""
        val shownIf = Block.asBlock(JsonValues.parse("""{"type":"if","cond":true,"then":$text,"else":{"type":"spacer"}}"""))!!
        assertEquals(1f, LayoutMath.grow(shownIf, prop))
        val hiddenIf = Block.asBlock(JsonValues.parse("""{"type":"if","cond":false,"then":$text,"else":{"type":"spacer"}}"""))!!
        assertEquals(0f, LayoutMath.grow(hiddenIf, prop))
        assertEquals("spacer", LayoutMath.shown(hiddenIf, prop)?.type)
        val noElse = Block.asBlock(JsonValues.parse("""{"type":"if","cond":false,"then":$text}"""))!!
        assertNull(LayoutMath.shown(noElse, prop))
        val sw = Block.asBlock(JsonValues.parse("""{"type":"switch","value":"a","cases":{"a":{"type":"vstack","grow":2}},"default":{"type":"text","text":"x"}}"""))!!
        assertEquals(2f, LayoutMath.grow(sw, prop))
    }

    @Test fun buttonsAreTheWebsAndTheIPhonesSize() {
        assertEquals(44, LayoutMath.buttonSize(null).height)
        assertEquals(44, LayoutMath.buttonSize("regular").height)
        assertEquals(32, LayoutMath.buttonSize("small").height)
        assertEquals(52, LayoutMath.buttonSize("large").height)
        assertEquals(20, LayoutMath.buttonSize("regular").padding)
    }

    @Test fun aTabPageIsTheBodysSpaceWhileItIsDrawn() {
        val env = EnvStore(Fixtures.env).also { it.ticking = false }
        env.setScreen(393.0, 760.0)
        env.setTabPage(393.0 to 680.0)
        assertEquals(680.0, env.height.value, 0.0)
        env.setScreen(393.0, 700.0) // the screen changes under it: the page still wins
        assertEquals(680.0, env.height.value, 0.0)
        env.setTabPage(null)
        assertEquals(700.0, env.height.value, 0.0)
    }

    @Test fun theGlyphsThatAreFilledOnTheIPhoneAreFilledHere() {
        val icons = Json.parseToJsonElement(File(contracts, "ui/icons.json").readText()).jsonObject["icons"]!!.jsonObject
        val filled = icons.filter { (_, v) -> v.jsonObject["sf"]!!.jsonPrimitive.content.endsWith(".fill") }.keys
        assertTrue(filled.containsAll(listOf("play", "pause", "stop", "skip")))
        val fills = Sym::class.java.methods.filter { it.name.startsWith("get") && it.name.endsWith("Fill") && it.parameterCount == 0 }.map { it.invoke(Sym) }.toSet()
        for (name in filled) assertTrue("$name is drawn filled", AdaptiveIcons.of(name) in fills)
        assertSame(Sym.PauseFill, AdaptiveIcons.of("pause"))
        assertSame(Sym.PlayArrowFill, AdaptiveIcons.of("play"))
    }

    @Test fun everyGlyphOfTheSetIsDrawn() {
        val icons = Json.parseToJsonElement(File(contracts, "ui/icons.json").readText()).jsonObject["icons"]!!.jsonObject
        // `circle` is the fallback itself; every other name has its own Material Symbol (revision 5 added `barcode` and `scale`)
        for (name in icons.keys - "circle") assertNotSame("$name has its glyph", Sym.RadioButtonUnchecked, AdaptiveIcons.of(name))
        assertSame(Sym.BarcodeScanner, AdaptiveIcons.of("barcode"))
        assertSame(Sym.Scale, AdaptiveIcons.of("scale"))
    }
}
