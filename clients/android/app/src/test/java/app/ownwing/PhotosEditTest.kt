package app.ownwing

import app.ownwing.core.OwnWingJson
import app.ownwing.photos.*
import kotlinx.serialization.json.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import app.ownwing.photos.ui.centredCrop
import app.ownwing.photos.ui.cropOrNull
import app.ownwing.photos.ui.dragCorner
import app.ownwing.photos.ui.inQuad
import app.ownwing.photos.ui.EditTool
import app.ownwing.photos.ui.withMuted
import java.io.File
import kotlin.math.abs

/** The editor's math against the server's own numbers (`packages/contracts/photos/edit-golden.json`), and the small decoders. */
class PhotosEditTest {
    private val golden = OwnWingJson.parseToJsonElement(
        File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "photos/edit-golden.json").readText(),
    ).jsonObject

    private fun ints(a: JsonElement) = a.jsonArray.map { it.jsonPrimitive.int }

    @Test fun golden_vectors() {
        val size = ints(golden["size"]!!)
        val positions = golden["positions"]!!.jsonArray.map { ints(it) }
        val colors = golden["colors"]!!.jsonArray.map { ints(it) }
        val autos = golden["auto_images"]!!.jsonArray.map { o ->
            ByteArray(o.jsonObject["pixels"]!!.jsonArray.size) { i -> o.jsonObject["pixels"]!!.jsonArray[i].jsonPrimitive.int.toByte() }
        }
        val cases = golden["cases"]!!.jsonArray
        assertTrue(cases.size > 20)
        for (c in cases) {
            val o = c.jsonObject
            val name = o["name"]!!.jsonPrimitive.content
            val edit = OwnWingJson.decodeFromJsonElement(PhotoEdit.serializer(), o["edit"]!!)
            val (e, mono) = EditMath.effective(edit)
            assertEquals(name, o["adjusting"]!!.jsonPrimitive.boolean, EditMath.adjusting(e, mono))
            val lv = o["levels"]!!.jsonArray.map { it.jsonPrimitive.double }
            val levels = if (e.auto) EditMath.autoLevels(EditMath.histogram(autos[o["auto_image"]!!.jsonPrimitive.int], 3)) else EditMath.Levels.NONE
            assertEquals("$name black", lv[0], levels.black, 1e-6); assertEquals("$name white", lv[1], levels.white, 1e-6); assertEquals("$name gamma", lv[2], levels.gamma, 1e-6)
            val lut = EditMath.lut(e, levels)
            ints(o["lut"]!!).forEachIndexed { i, v -> assertTrue("$name lut[$i] $v vs ${lut[i]}", abs(v - lut[i]) <= 1) }
            val shade = EditMath.Shade(e, mono, levels, size[0].toDouble(), size[1].toDouble())
            o["out"]!!.jsonArray.forEachIndexed { pi, row ->
                row.jsonArray.forEachIndexed { ci, px ->
                    val want = ints(px)
                    val got = shade.pixel(colors[ci][0], colors[ci][1], colors[ci][2], positions[pi][0], positions[pi][1])
                    val have = listOf((got shr 16) and 255, (got shr 8) and 255, got and 255)
                    for (k in 0..2) assertTrue("$name p$pi c$ci ch$k want ${want[k]} got ${have[k]}", abs(want[k] - have[k]) <= 1)
                }
            }
        }
    }

    @Test fun edit_json_defaults_and_identity() {
        val e = OwnWingJson.decodeFromString<PhotoEdit>("""{"exposure":0.3,"filter":"noir","unknown":1}""")
        assertEquals(0.3, e.exposure, 0.0); assertEquals(1.0, e.filter_amount, 0.0); assertFalse(e.isIdentity)
        assertTrue(PhotoEdit().isIdentity)
        assertNull(OwnWingJson.decodeFromString<EditState>("{}").edit)
    }

    @Test fun inscribed_rectangle_fits() {
        val (w, h) = EditMath.inscribed(400.0, 300.0, 10.0)
        assertTrue(w < 400 && h < 300 && w > 250 && h > 180)
        val (w0, h0) = EditMath.inscribed(400.0, 300.0, 0.0001)
        assertEquals(400.0, w0, 1.0); assertEquals(300.0, h0, 1.0)
    }

    @Test fun text_lines_decode() {
        val l = OwnWingJson.decodeFromString<AssetLines>("""{"lines":[{"t":"Hello world","q":[0.1,0.1,0.5,0.1,0.5,0.2,0.1,0.2],"w":[[0,0.45],[0.55,1]],"r":0}]}""").lines.single()
        assertEquals(listOf("Hello", "world"), l.words); assertNotNull(l.corners); assertFalse(l.isRightToLeft)
    }

    @Test fun coordinates() {
        assertEquals(45.5019 to -73.5674, parseCoordinates("45.5019, -73.5674"))
        assertEquals(1.0 to 2.0, parseCoordinates("1 2"))
        assertNull(parseCoordinates("91, 0")); assertNull(parseCoordinates("12"))
        assertEquals("45.50190, -73.56740", formatCoordinates(45.5019, -73.5674))
    }

    @Test fun crop_geometry() {
        val sq = centredCrop(400.0, 300.0, 1.0)
        assertEquals(0.75, sq[2], 1e-9); assertEquals(1.0, sq[3], 1e-9); assertEquals(0.125, sq[0], 1e-9)
        assertNull(cropOrNull(doubleArrayOf(0.0, 0.0, 1.0, 1.0))); assertNotNull(cropOrNull(sq))
        // dragging the bottom-right corner with the top-left fixed, free and at 1:1 of a 400 x 300 picture
        val free = dragCorner(0.1, 0.1, 0.6, 0.5, null)
        assertEquals(0.5, free[2], 1e-9); assertEquals(0.4, free[3], 1e-9)
        val k = 400.0 / 300.0 / 1.0
        val fixed = dragCorner(0.1, 0.1, 0.6, 0.9, k)
        assertEquals(fixed[2] * k, fixed[3], 1e-9)
        // past the edge it stops at the edge; dragging up-left flips the rectangle
        assertEquals(0.9, dragCorner(0.1, 0.1, 2.0, 0.5, null)[2], 1e-9)
        val up = dragCorner(0.5, 0.5, 0.2, 0.1, null)
        assertEquals(0.2, up[0], 1e-9); assertEquals(0.1, up[1], 1e-9)
    }

    @Test fun muted_tools_are_zero_and_quads_hit() {
        val e = PhotoEdit(exposure = 0.5, auto = true, contrast = 0.2).withMuted(setOf(EditTool.EXPOSURE, EditTool.AUTO))
        assertEquals(0.0, e.exposure, 0.0); assertFalse(e.auto); assertEquals(0.2, e.contrast, 0.0)
        val quad = listOf(0.1 to 0.1, 0.5 to 0.1, 0.5 to 0.2, 0.1 to 0.2)
        assertTrue(inQuad(0.3, 0.15, quad)); assertFalse(inQuad(0.3, 0.3, quad))
    }
}
