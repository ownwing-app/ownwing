package app.ownwing

import app.ownwing.core.OwnWingJson
import app.ownwing.photos.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The library's views, folder crumbs, the Desk, Similar, shares, Settings and Deleted in Photos (packages/contracts/photos/). */
class PhotosLibraryTest {
    private fun fixture(name: String): String = File(System.getProperty("ownwing.contracts") ?: "../../../packages/contracts", "photos/$name").readText()
    private inline fun <reified T> decode(name: String): T = OwnWingJson.decodeFromString(fixture(name))

    private fun item(id: Long, taken: Long, w: Int = 400, h: Int = 300, flags: Int = 0) =
        TimelineItem(id, id, taken, w, h, 0, flags, 0, 0x888888)

    private val day = 86400L

    // --- layout ---

    @Test fun every_view_places_every_photo_inside_the_width() {
        val items = (0 until 40).map { item(it.toLong(), 1_700_000_000L - it * 9000L, w = 300 + it * 7, h = 200 + (it % 5) * 60) }
        for (v in GridView.entries) {
            val l = GridLayout.make(items, 372f, v)
            assertEquals(v.toString(), items.size, l.boxes.size)
            assertTrue(l.height > 0)
            for (b in l.boxes) { assertTrue(v.toString() + b, b.x >= -0.5f && b.x + b.w <= 372.5f && b.w > 0 && b.h > 0) }
        }
    }

    @Test fun stories_lead_a_day_of_five_and_squares_are_square() {
        val one = (0 until 6).map { item(it.toLong(), 1_700_000_000L - it * 60L, flags = if (it == 3) 4 else 0) }
        val l = GridLayout.make(one, 372f, GridView.STORIES)
        assertEquals(1, l.sections.size)
        assertEquals(3, l.sections[0].lead) // the favourite leads
        assertEquals(372f, l.boxes[3].w, 0.01f) // full width on a phone
        val sq = GridLayout.make(one, 372f, GridView.SQUARES_M)
        assertTrue(sq.boxes.all { Math.abs(it.w - it.h) < 0.01f })
    }

    @Test fun sections_follow_the_day_or_the_month_and_undated_goes_last() {
        val d1 = 1_700_000_000L
        val items = listOf(item(1, d1), item(2, d1 - 40 * day), item(3, 0, flags = 64))
        assertEquals(listOf(GridLayout.dayOf(d1), GridLayout.dayOf(d1 - 40 * day), -1L), GridLayout.make(items, 372f, GridView.GRID_M).sections.map { it.key }.sortedByDescending { it != -1L }.let { it })
        val months = GridLayout.make(items, 372f, GridView.LIST).sections.map { it.key }
        assertEquals(3, months.size); assertEquals(-1L, months.last())
        assertEquals(2023L * 12 + 10, GridLayout.monthOf(1_700_000_000L)) // November 2023
        assertEquals(null, GridHeads.title(GridView.STORIES, -1L))
    }

    @Test fun pinch_steps_and_families() {
        assertEquals(GridView.GRID_L, GridView.STORIES.bigger)
        assertEquals(GridView.GRID_M, GridView.STORIES.smaller)
        assertEquals(GridView.SQUARES_S, GridView.SQUARES_M.smaller)
        assertEquals(GridView.LIST, GridView.LIST.bigger)
        assertEquals(GridView.GRID_M, GridView.defaultOf(GridView.Family.GRID))
        assertEquals(GridView.Family.SQUARES, GridView.of("squares-l").family)
        assertEquals(GridView.STORIES, GridView.of("nope"))
    }

    // --- folder path ---

    @Test fun folder_crumbs_and_jumps() {
        val p = FolderPath("2024/Trips/Paris")
        assertEquals(listOf("Photos", "2024", "Trips", "Paris"), p.segments.map { it.name })
        assertEquals(listOf("", "2024", "2024/Trips", "2024/Trips/Paris"), p.segments.map { it.path })
        assertTrue(p.segments.last().isCurrent && !p.segments[1].isCurrent)
        assertEquals("Photos", FolderPath("").name)
        assertTrue(FolderPath("").contains(p)); assertFalse(p.contains(p))
        // a parent already on the stack is popped back to
        assertEquals(FolderJump.Plan(2, false), FolderJump.plan(listOf(null, "2024", "2024/Trips"), "2024"))
        // otherwise the folders on top give way to it, what sits under them stays
        assertEquals(FolderJump.Plan(1, true), FolderJump.plan(listOf(null, "2024/Trips"), "2024"))
        assertEquals(FolderJump.Plan(0, true), FolderJump.plan(listOf("2024"), ""))
    }

    // --- the Desk ---

    @Test fun desk_fixtures_decode() {
        val s = decode<SorterStatus>("sorter.json")
        assertEquals("shadow", s.mode); assertEquals(6, s.categories.size)
        assertEquals(1, s.agreement?.agree); assertEquals(0.96, s.learned?.accuracy ?: 0.0, 0.001)
        assertEquals("Camera/2025", s.recent.first().dest); assertEquals("IMG_0420.HEIC", s.recent.first().name)
        val plan = decode<List<SorterPlanItem>>("sorter_plan.json")
        assertTrue(plan.isNotEmpty())
        assertEquals(plan.filter { it.moves }.size, Sorting.byDestination(plan).sumOf { it.second })
        val r = decode<SorterReview>("sorter_review.json")
        assertTrue(r.items.isNotEmpty()); assertNotNull(r.items.first().suggest)
    }

    @Test fun review_labels_are_kept_toggled_and_grouped() {
        var l = Sorting.decodeLabels(null)
        assertTrue(l.isEmpty())
        l = Sorting.toggled(l, 5, "camera"); l = Sorting.toggled(l, 6, "camera"); l = Sorting.toggled(l, 7, "trash")
        assertEquals(mapOf("camera" to listOf(5L, 6L), "trash" to listOf(7L)), Sorting.groups(l))
        assertFalse(Sorting.toggled(l, 5, "camera").containsKey("5")) // the same label again takes it off
        assertEquals("camera", Sorting.toggled(l, 5, "meme").let { Sorting.decodeLabels(Sorting.encodeLabels(l))["5"] })
        assertEquals(l, Sorting.decodeLabels(Sorting.encodeLabels(l)))
        assertTrue(Sorting.decodeLabels("not json").isEmpty())
        val items = listOf(SorterReview.Item(id = 1, confident = true, suggest = "screenshot"), SorterReview.Item(id = 2, confident = false, suggest = "meme"), SorterReview.Item(id = 5, confident = true, suggest = "meme"))
        val pre = Sorting.prefill(mapOf("5" to "camera"), items)
        assertEquals(mapOf("5" to "camera", "1" to "screenshot"), pre) // a label of yours is kept, an unsure one is not filled
    }

    @Test fun ago_wording() {
        assertEquals("just now", Sorting.ago(1000, now = 1030))
        assertEquals("5 min ago", Sorting.ago(1000, now = 1300))
        assertEquals("3 h ago", Sorting.ago(0, now = 3 * 3600))
        assertEquals("2 d ago", Sorting.ago(0, now = 2 * 86400))
    }

    // --- Similar ---

    @Test fun similar_keeps_one_per_group() {
        val s = decode<SimilarGroups>("similar.json")
        val groups = SimilarRules.visible(s, emptySet())
        assertTrue(groups.isNotEmpty())
        val g = groups.first()
        assertEquals(g.id, SimilarRules.keep(g, emptyMap()))
        assertEquals(g.photos.size - 1, SimilarRules.extra(g, emptyMap()).size)
        val other = g.photos[1].id
        assertEquals(other, SimilarRules.keep(g, mapOf(g.id to other)))
        assertTrue(g.id in SimilarRules.extra(g, mapOf(g.id to other)))
        assertTrue(SimilarRules.visible(s, setOf(g.id)).none { it.id == g.id })
        assertEquals(groups.sumOf { it.photos.size - 1 }, SimilarRules.totalExtra(groups))
        assertTrue(g.photos[0].aspect in 0.5f..1.8f)
    }

    // --- shares, settings, deleted in Photos ---

    @Test fun shares_settings_and_gone() {
        val shares = decode<List<Share>>("shares.json")
        assertEquals(2, shares.size); assertTrue(shares[0].password); assertEquals(2L, shares[1].album_id)
        val note = SettingsText.shareNote(shares[0]) { "D$it" }
        assertTrue(note.contains("password") && note.contains("downloads on") && note.contains("made D1764665139"))
        assertTrue(SettingsText.shareNote(shares[1]) { "D" }.startsWith("Album"))
        val extra = decode<SettingsExtra>("settings.json")
        assertEquals("0.1.0", extra.version); assertEquals(true, extra.ml)
        assertEquals(3203072L + 154406186L + 26079751L, extra.storage.total)
        assertEquals("/users/alex/Photos", extra.library.path)
        assertEquals(listOf(7, 14, 30, 60, 90), SettingsText.trashChoices(30))
        assertEquals(listOf(7, 14, 30, 45, 60, 90), SettingsText.trashChoices(45))
        val gone = GoneRules.photos(decode<BackupGone>("backup_gone.json").gone, mapOf("A1B2C3D4-0004/L0/001" to "IMG_1.HEIC"))
        assertEquals(3, gone.size); assertTrue(gone[0].inTrash); assertFalse(gone[1].inTrash)
        assertEquals("IMG_1.HEIC", gone[0].name)
        assertTrue(GoneRules.summary(3, 1).contains("1 in the trash")) // the plain formatter keeps {n} plurals out of it
    }
}
