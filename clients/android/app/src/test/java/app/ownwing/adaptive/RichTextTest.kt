package app.ownwing.adaptive

import app.ownwing.adaptive.doc.JsonValues
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class RichTextTest {
    private fun doc(json: String) = JsonValues.parse(json)

    @Test fun linksAreCheckedAgain() {
        for (ok in listOf("https://example.com/a", "http://example.com", "mailto:a@example.com", "HTTPS://example.com")) assertTrue(ok, RichTexts.safeHref(ok))
        for (bad in listOf("javascript:alert(1)", "java\nscript:x", "data:text/html,x", "//example.com", "/relative", "https://exa mple.com", "ftp://x", "https://" + "a".repeat(2000), " https://x.com")) assertFalse(bad, RichTexts.safeHref(bad))
    }

    @Test fun imagesAreAPathOrASmallDataImage() {
        assertTrue(RichTexts.safeSrc("/api/mail/1/logo.png"))
        assertTrue(RichTexts.safeSrc("data:image/png;base64,iVBORw0KGgo="))
        for (bad in listOf("https://example.com/x.png", "//example.com/x.png", "data:image/svg+xml;base64,PHN2Zz4=", "data:text/html;base64,AAAA", "/a b", "/../x://y", "cid:1")) assertFalse(bad, RichTexts.safeSrc(bad))
    }

    @Test fun unknownAndUnsafeThingsAreDropped() {
        val blocks = RichTexts.parse(doc("""{"blocks":[
          {"type":"script","inline":["x"]},
          {"type":"paragraph","inline":["Hi ",{"type":"link","href":"javascript:evil()","inline":[{"type":"text","text":"click","bold":true}]},{"type":"blink","text":"no"},{"type":"text","text":"c","color":"expression(x)"}]},
          {"type":"image","src":"https://tracker.example.com/p.gif","alt":"x"},
          {"type":"image","src":"/api/x.png"},
          {"type":"image","src":"/api/x.png","decorative":true},
          {"type":"heading","level":4,"inline":["no"]}]}"""))
        assertEquals(2, blocks.size)
        val p = blocks[0] as RtBlock.Paragraph
        assertEquals(listOf("Hi ", "click", "c"), p.inline.map { (it as RtInline.Text).text })  // the link's text stays, with no link; the unknown inline is gone
        assertEquals(null, (p.inline[2] as RtInline.Text).color)
        assertTrue((p.inline[1] as RtInline.Text).bold)
        assertTrue(blocks[1] is RtBlock.Image)
    }

    @Test fun limitsDrawWhatFits() {
        val deep = (1..12).fold("""{"type":"paragraph","inline":["x"]}""") { acc, _ -> """{"type":"quote","blocks":[$acc]}""" }
        var d = 0; var cur = RichTexts.parse(doc("""{"blocks":[$deep]}""")).firstOrNull()
        while (cur is RtBlock.Quote) { d++; cur = cur.blocks.firstOrNull() }
        assertTrue("depth $d", d <= RichTexts.MAX_DEPTH)
        val many = (1..3000).joinToString(",") { """{"type":"paragraph","inline":["a"]}""" }
        val n = RichTexts.parse(doc("""{"blocks":[$many]}""")).size
        assertTrue("nodes $n", n <= RichTexts.MAX_NODES)
        val imgs = (1..60).joinToString(",") { """{"type":"image","src":"/i$it.png","decorative":true}""" }
        assertEquals(50, RichTexts.parse(doc("""{"blocks":[$imgs]}""")).size)
    }

    @Test fun theExampleParses() {
        val ex = JsonValues.parse(File(System.getProperty("ownwing.contracts"), "ui/examples/richtext.json").readText()) as Map<*, *>
        fun find(x: Any?): Map<*, *>? = when (x) {
            is Map<*, *> -> if (x["type"] == "richtext" && x["content"] is Map<*, *>) x else x.values.firstNotNullOfOrNull { find(it) }
            is List<*> -> x.firstNotNullOfOrNull { find(it) }
            else -> null
        }
        val blocks = RichTexts.parse(find(ex["body"])!!["content"])
        assertTrue(blocks.size >= 5)
        assertTrue(blocks.any { it is RtBlock.Table })
    }
}
