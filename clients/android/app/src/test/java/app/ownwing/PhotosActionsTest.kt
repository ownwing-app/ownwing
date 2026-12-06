package app.ownwing

import app.ownwing.core.OwnWingJson
import app.ownwing.photos.*
import app.ownwing.photos.ui.Coordinates
import app.ownwing.photos.ui.DateInput
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Photos' file and sharing actions: the request bodies the server reads, and what typed dates and places mean. */
class PhotosActionsTest {
    private fun fixture(name: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "photos/$name").readText()

    @Test fun meta_bodies() {
        assertEquals("""{"ids":[1,2],"taken_local":"2026-12-03T14:05:00","tz":"+02:00"}""", ActionBodies.date(listOf(1, 2), "2026-12-03T14:05:00", 120).toString())
        assertEquals("""{"ids":[3],"shift_secs":-3600}""", ActionBodies.shift(listOf(3), -3600).toString())
        assertEquals("""{"ids":[3],"gps":[33.97,-6.85]}""", ActionBodies.location(listOf(3), 33.97, -6.85).toString())
        assertEquals("""{"ids":[3],"clear_gps":true}""", ActionBodies.clearLocation(listOf(3)).toString())
        assertEquals("-04:30", ActionBodies.offset(-270))
        assertEquals("""{"ids":[4],"folder":"Trips/Rabat"}""", ActionBodies.move(listOf(4), "Trips/Rabat").toString())
        assertEquals("""{"ids":[4],"category":"screenshot"}""", ActionBodies.fileAs(listOf(4), "screenshot").toString())
    }

    @Test fun share_body_and_fixture() {
        assertEquals("""{"title":"Rabat","ids":[1],"password":"pw","expires_days":7,"allow_download":false}""", ActionBodies.share("Rabat", null, listOf(1), "pw", 7, false).toString())
        assertEquals("""{"album_id":9,"allow_download":true}""", ActionBodies.share("", 9, listOf(1), "", 0, true).toString())
        val c = OwnWingJson.decodeFromString<Created>(fixture("share_created.json"))
        assertTrue(!c.token.isNullOrEmpty())
    }

    @Test fun maybe_faces_and_assignment() {
        val faces = OwnWingJson.decodeFromString<MaybeFacesBox>(fixture("people_maybe.json")).faces
        assertEquals(2, faces.size); assertEquals(10L, faces[0].face); assertEquals(4242L, faces[0].asset)
        assertEquals("""{"person_id":5}""", ActionBodies.assign(5).toString())
        assertEquals("""{"person_id":null}""", ActionBodies.assign(null).toString())
        assertEquals("""{"person_id":5}""", ActionBodies.faceNot(5).toString())
    }

    @Test fun typed_dates_and_places() {
        assertEquals("2026-12-03T14:05:00", DateInput.local("2026-12-03", "14:05"))
        assertNull(DateInput.local("3/12/2026", "14:05"))
        assertEquals(5400L, DateInput.shiftSeconds("1.5"))
        assertNull(DateInput.shiftSeconds("x"))
        assertEquals(33.97 to -6.85, Coordinates.parse("33.97, -6.85"))
        assertEquals(33.97 to -6.85, Coordinates.parse("33.97 -6.85"))
        assertNull(Coordinates.parse("133.97, 6")); assertNull(Coordinates.parse("12"))
        assertFalse(FileAsOptions.all.isEmpty())
    }
}
