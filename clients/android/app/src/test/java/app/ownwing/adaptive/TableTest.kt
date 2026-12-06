package app.ownwing.adaptive

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TableTest {
    @Test fun numbersThenStringsThenBooleansThenOthers() {
        val keys = listOf("b", 2.0, true, "a", 1.0, false, mapOf("x" to 1.0), listOf(1.0))
        assertEquals(listOf(4, 1, 3, 0, 5, 2, 6, 7), TableMath.order(keys, false))
    }

    @Test fun nullsAreLastInBothDirections() {
        val keys = listOf(null, 3.0, 1.0, null, 2.0)
        assertEquals(listOf(2, 4, 1, 0, 3), TableMath.order(keys, false))
        assertEquals(listOf(1, 4, 2, 0, 3), TableMath.order(keys, true))
    }

    @Test fun theSortIsStableAlsoDescending() {
        val keys = listOf("x", "y", "x", "y", "x")
        assertEquals(listOf(0, 2, 4, 1, 3), TableMath.order(keys, false))
        assertEquals(listOf(1, 3, 0, 2, 4), TableMath.order(keys, true))
    }

    @Test fun stringsByCodePoint() {
        // "B" (66) before "a" (97); a supplementary character after a BMP one above the surrogates
        assertEquals(listOf(1, 0), TableMath.order(listOf("a", "B"), false))
    }

    @Test fun aHeaderTapCyclesAscDescSource() {
        assertEquals("date" to "asc", TableMath.nextSort(null, "asc", "date"))
        assertEquals("date" to "asc", TableMath.nextSort("amount", "desc", "date"))
        assertEquals("date" to "desc", TableMath.nextSort("date", "asc", "date"))
        assertNull(TableMath.nextSort("date", "desc", "date").first)
    }

    @Test fun fillColumnsShareWhatIsLeft() {
        val w = TableMath.widths(listOf(120.0, null, null, 90.0), listOf(90.0, 140.0, 140.0, 80.0), listOf(null, null, null, null), 600.0)
        assertEquals(listOf(120.0, 195.0, 195.0, 90.0), w)
        // never under the minimum
        assertEquals(listOf(120.0, 140.0, 140.0, 90.0), TableMath.widths(listOf(120.0, null, null, 90.0), listOf(90.0, 140.0, 140.0, 80.0), listOf(null, null, null, null), 300.0))
        // a resized fill column becomes fixed
        assertEquals(listOf(120.0, 300.0, 140.0, 90.0), TableMath.widths(listOf(120.0, null, null, 90.0), listOf(90.0, 140.0, 140.0, 80.0), listOf(null, 300.0, null, null), 600.0).let { listOf(it[0], it[1], it[2], it[3]) })
    }

    @Test fun rememberedWidthsKeepTheNewest200() {
        val s = TableWidths()
        for (i in 0 until 205) s.set("k$i", i.toDouble())
        assertEquals(200, s.snapshot().size)
        assertNull(s.get("k0")); assertNull(s.get("k4")); assertEquals(5.0, s.get("k5")!!, 0.0)
        s.set("k5", 7.0)  // touched: now the newest
        s.set("k205", 1.0)
        assertEquals(7.0, s.get("k5")!!, 0.0)
        assertNull(s.get("k6"))
        assertEquals("ext|/api/ui/x|entries|date", TableWidths.key("ext", "/api/ui/x?tab=1", "entries", "date"))
    }
}
