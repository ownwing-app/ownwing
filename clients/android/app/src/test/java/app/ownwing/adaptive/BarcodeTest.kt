package app.ownwing.adaptive

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Revision 5's `scanner` (README § 4.13): `barcodes` in packages/contracts/ui/vectors.json, and "once while in view". */
class BarcodeTest {
    private val contracts = File(System.getProperty("ownwing.contracts"))

    @Test fun barcodeVectors() {
        val cases = Json.parseToJsonElement(File(contracts, "ui/vectors.json").readText()).jsonObject["barcodes"]!!.jsonObject["cases"]!!.jsonArray
        assertTrue(cases.size >= 57)
        val failures = ArrayList<String>()
        for (c in cases) {
            val o = c.jsonObject
            val text = o["text"]!!.jsonPrimitive.content
            val format = o["format"]!!.jsonPrimitive.content
            val formats = o["formats"]?.takeIf { it !is JsonNull }?.jsonArray?.map { it.jsonPrimitive.content }
            val want = o["expect"]!!.takeIf { it !is JsonNull }?.jsonObject?.let { Barcode.Scanned(it["code"]!!.jsonPrimitive.content, it["format"]!!.jsonPrimitive.content) }
            val got = Barcode.normalize(text, format, formats)
            if (got != want) failures += "${text.take(40)} ($format, $formats): $got, expected $want"
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    @Test fun theCheckDigitAndUpcE() {
        assertEquals(1, Barcode.gtinCheckDigit("400638133393"))
        assertEquals("042100005264", Barcode.upceToUpca("04252614"))
        assertNull(Barcode.upceToUpca("24252614"))
        assertEquals(Barcode.DEFAULT_FORMATS, Barcode.formatsOf(null))
        assertEquals(listOf("qr", "ean13"), Barcode.formatsOf(listOf("qr", "QR", "ean13", "qr")))
    }

    private fun code(s: String) = Barcode.Scanned(s, "ean13")

    @Test fun aCodeIsReportedOnceWhileInView() {
        val once = ScanOnce()
        assertEquals(code("A"), once.frame(listOf(code("A")), 0, true))
        assertNull(once.frame(listOf(code("A")), 1000, true))
        assertNull(once.frame(listOf(code("A")), 2400, true)) // seen 1.4 s after the last sighting: still in view
        assertNull(once.frame(emptyList(), 3000, true))
        assertEquals(code("A"), once.frame(listOf(code("A")), 4000, true)) // out of view for more than 1.5 s
    }

    @Test fun anotherCodeIsReportedAtOnceAndThenTheFirstAgain() {
        val once = ScanOnce()
        assertEquals(code("A"), once.frame(listOf(code("A")), 0, true))
        assertEquals(code("B"), once.frame(listOf(code("A"), code("B")), 100, true))
        assertEquals(code("A"), once.frame(listOf(code("A")), 200, true))
    }

    @Test fun oneCodeAFrame() {
        val once = ScanOnce()
        assertEquals(code("A"), once.frame(listOf(code("A"), code("B")), 0, true))
        assertEquals(code("B"), once.frame(listOf(code("A"), code("B")), 50, true))
    }

    @Test fun whileNotReportingTheLastCodeStaysFreshAndOthersAreDropped() {
        val once = ScanOnce()
        assertEquals(code("A"), once.frame(listOf(code("A")), 0, true))
        assertNull(once.frame(listOf(code("A"), code("B")), 1000, false))
        assertNull(once.frame(listOf(code("A")), 2000, false))
        assertNull(once.frame(listOf(code("A")), 3000, false))
        // reporting again with A still in view: not reported again; B, dropped while paused, is reported now
        assertNull(once.frame(listOf(code("A")), 3200, true))
        assertEquals(code("B"), once.frame(listOf(code("B")), 3300, true))
    }
}
