package app.ownwing

import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesEditing
import app.ownwing.notes.NotesRules
import app.ownwing.notes.NotesRun
import app.ownwing.notes.NotesTables
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Links, tables and shared text: the rules the Notes editor uses (plain Kotlin). */
class NotesEditTest {
    private val hello = listOf(NotesRun("Hello big world"))

    @Test fun a_link_goes_on_the_selected_words_only() {
        val r = NotesEditing.link("https://example.com", hello, 6, 9)
        assertEquals(listOf("Hello ", "big", " world"), r.map { it.text })
        assertEquals(listOf(null, "https://example.com", null), r.map { it.link })
    }

    @Test fun no_selection_links_the_whole_block_or_edits_the_link_under_the_cursor() {
        assertEquals(listOf("https://a.example"), NotesEditing.link("https://a.example", hello, 3, 3).map { it.link })
        val linked = NotesEditing.link("https://a.example", hello, 6, 9)
        assertEquals("https://a.example", NotesEditing.linkAt(linked, 7, 7))
        assertNull(NotesEditing.linkAt(linked, 2, 2))
        val changed = NotesEditing.link("https://b.example", linked, 7, 7)
        assertEquals(listOf(null, "https://b.example", null), changed.map { it.link })
        assertEquals(hello, NotesEditing.link(null, linked, 7, 7))
    }

    @Test fun addresses_are_made_sensible() {
        assertEquals("https://example.com", NotesEditing.normalizedURL(" example.com "))
        assertEquals("http://example.com/a", NotesEditing.normalizedURL("http://example.com/a"))
        assertEquals("mailto:a@example.com", NotesEditing.normalizedURL("mailto:a@example.com"))
        assertNull(NotesEditing.normalizedURL("javascript:alert(1)"))
        assertNull(NotesEditing.normalizedURL("two words.com"))
        assertNull(NotesEditing.normalizedURL("nodot"))
    }

    @Test fun a_table_grows_and_shrinks_by_rows_and_columns() {
        var t = NotesTables.blank(2, 2)
        t = NotesTables.setCell(t, 0, 1, "Name")
        t = NotesTables.addRow(t, 0)
        assertEquals(listOf(listOf("", "Name"), listOf("", ""), listOf("", "")), t)
        t = NotesTables.addColumn(t, 0)
        assertEquals(listOf("", "", "Name"), t[0])
        t = NotesTables.removeColumn(t, 0)
        assertEquals(listOf("", "Name"), t[0])
        t = NotesTables.removeRow(t, 1)
        assertEquals(2, t.size)
        assertEquals(emptyList<List<String>>(), NotesTables.removeRow(listOf(listOf("a")), 0))
        assertEquals(emptyList<List<String>>(), NotesTables.removeColumn(listOf(listOf("a"), listOf("b")), 0))
    }

    @Test fun a_ragged_table_is_squared_when_a_cell_changes() {
        val t = NotesTables.setCell(listOf(listOf("a", "b"), listOf("c")), 1, 0, "z")
        assertEquals(listOf(listOf("a", "b"), listOf("z", "")), t)
    }

    @Test fun shared_text_becomes_a_title_paragraphs_and_a_link() {
        val b = NotesRules.sharedText("A page", "Worth reading\nhttps://example.com/x")
        assertEquals("heading", b[0].type)
        assertEquals("A page", b[0].plainText)
        assertEquals("paragraph", b[1].type)
        assertEquals("https://example.com/x", b[2].runs!!.single().link)
        assertEquals(1, NotesRules.sharedText("", "just words").size)
    }
}
