package app.ownwing.adaptive

import app.ownwing.adaptive.net.Paths

/** A rich text document (packages/contracts/ui/README.md § 4.10) read into nodes the renderer draws: never HTML, and anything unknown or unsafe is dropped. */
sealed interface RtInline {
    data class Text(val text: String, val bold: Boolean = false, val italic: Boolean = false, val underline: Boolean = false, val strike: Boolean = false, val code: Boolean = false, val color: String? = null) : RtInline
    data class Link(val href: String, val inline: List<RtInline>) : RtInline
    data object Br : RtInline
}

class RtCell(val inline: List<RtInline>, val align: String?)

sealed interface RtBlock {
    data class Paragraph(val inline: List<RtInline>, val align: String?) : RtBlock
    data class Heading(val level: Int, val inline: List<RtInline>, val align: String?) : RtBlock
    class BulletList(val items: List<List<RtBlock>>) : RtBlock
    class NumberedList(val start: Int, val items: List<List<RtBlock>>) : RtBlock
    class Quote(val blocks: List<RtBlock>) : RtBlock
    data object Divider : RtBlock
    data class Image(val src: String, val alt: String?, val decorative: Boolean, val width: Double?, val align: String) : RtBlock
    class Table(val header: List<RtCell>?, val rows: List<List<RtCell>>) : RtBlock
    data class Spacer(val size: Double) : RtBlock
}

object RichTexts {
    const val MAX_NODES = 2000
    const val MAX_DEPTH = 8
    const val MAX_IMAGES = 50
    const val MAX_DATA_IMAGES = 1024 * 1024
    const val MAX_TEXT = 100_000
    const val MAX_HREF = 2000
    const val MAX_DATA_SRC = 262_144

    private val SCHEME = Regex("^(?:https?|mailto):", RegexOption.IGNORE_CASE)
    private val DATA_IMAGE = Regex("^data:image/(?:png|jpeg|gif|webp);base64,[A-Za-z0-9+/]*={0,2}$")

    /** `http:`, `https:` or `mailto:` only, no spaces or control characters, at most 2,000 characters. Every renderer re-checks. */
    fun safeHref(h: Any?): Boolean = h is String && h.length <= MAX_HREF && SCHEME.containsMatchIn(h) && h.none { it.isWhitespace() || it.code < 0x20 || it.code == 0x7f }

    /** A path on the extension, or a small `data:` png/jpeg/gif/webp: never `http(s)`, never SVG. */
    fun safeSrc(s: Any?): Boolean = s is String && ((Paths.valid(s) && !s.any { it.isWhitespace() }) || (s.length <= MAX_DATA_SRC && DATA_IMAGE.matches(s)))

    fun safeColor(c: Any?): Boolean = Fills.isColorValue(c)

    private val ALIGN = setOf("start", "center", "end", "justify")
    private val IMAGE_ALIGN = setOf("start", "center", "end")

    private class State { var nodes = 0; var images = 0; var dataBytes = 0
        fun room(): Boolean = nodes < MAX_NODES
        fun count(): Boolean { if (nodes >= MAX_NODES) return false; nodes++; return true } }

    /** The blocks that fit the limits (what doesn't is dropped); an invalid or empty document draws nothing. */
    fun parse(content: Any?): List<RtBlock> {
        val doc = content as? Map<*, *> ?: return emptyList()
        return blocks(doc["blocks"], 1, State())
    }

    private fun blocks(v: Any?, depth: Int, st: State): List<RtBlock> {
        val list = v as? List<*> ?: return emptyList()
        if (depth > MAX_DEPTH) return emptyList()
        val out = ArrayList<RtBlock>()
        for (x in list) { if (!st.room()) break; block(x, depth, st)?.let { out += it } }
        return out
    }

    private fun align(v: Any?): String? = (v as? String)?.takeIf { it in ALIGN }

    private fun block(x: Any?, depth: Int, st: State): RtBlock? {
        val m = x as? Map<*, *> ?: return null
        if (!st.count()) return null
        return when (m["type"]) {
            "paragraph" -> RtBlock.Paragraph(inlines(m["inline"], st, 1000), align(m["align"]))
            "heading" -> {
                val l = (m["level"] as? Double)?.toInt()
                if (l == null || l !in 1..3) null else RtBlock.Heading(l, inlines(m["inline"], st, 1000), align(m["align"]))
            }
            "bulletList" -> RtBlock.BulletList(items(m["items"], depth, st))
            "numberedList" -> RtBlock.NumberedList(((m["start"] as? Double)?.toInt()) ?: 1, items(m["items"], depth, st))
            "quote" -> if (depth + 1 > MAX_DEPTH) null else RtBlock.Quote(blocks(m["blocks"], depth + 1, st))
            "divider" -> RtBlock.Divider
            "image" -> image(m, st)
            "table" -> table(m, st)
            "spacer" -> (m["size"] as? Double)?.takeIf { it in 1.0..200.0 }?.let { RtBlock.Spacer(it) }
            else -> null  // unknown: dropped with its content
        }
    }

    private fun items(v: Any?, depth: Int, st: State): List<List<RtBlock>> {
        val list = v as? List<*> ?: return emptyList()
        if (depth + 1 > MAX_DEPTH) return emptyList()
        val out = ArrayList<List<RtBlock>>()
        for (it in list.take(500)) {
            if (!st.count()) break
            val m = it as? Map<*, *> ?: continue
            out += blocks(m["blocks"], depth + 1, st)
        }
        return out
    }

    private fun image(m: Map<*, *>, st: State): RtBlock? {
        val src = m["src"]
        if (!safeSrc(src) || st.images >= MAX_IMAGES) return null
        src as String
        if (src.startsWith("data:")) { if (st.dataBytes + src.length > MAX_DATA_IMAGES) return null; st.dataBytes += src.length }
        val decorative = m["decorative"] == true
        val alt = (m["alt"] as? String)?.take(500)
        if (!decorative && alt == null) return null
        st.images++
        return RtBlock.Image(src, alt, decorative, (m["width"] as? Double)?.takeIf { it > 0 }, (m["align"] as? String)?.takeIf { it in IMAGE_ALIGN } ?: "start")
    }

    private fun cells(v: Any?, st: State, max: Int): List<RtCell> {
        val list = v as? List<*> ?: return emptyList()
        val out = ArrayList<RtCell>()
        for (c in list.take(max)) {
            if (!st.count()) break
            val m = c as? Map<*, *> ?: continue
            out += RtCell(inlines(m["inline"], st, 1000), align(m["align"]))
        }
        return out
    }

    private fun table(m: Map<*, *>, st: State): RtBlock? {
        val rows = (m["rows"] as? List<*>) ?: return null
        val header = (m["header"] as? List<*>)?.let { cells(it, st, 20) }
        val body = ArrayList<List<RtCell>>()
        for (r in rows.take(200)) { if (!st.room()) break; body += cells(r, st, 20) }
        return RtBlock.Table(header, body)
    }

    private fun inlines(v: Any?, st: State, max: Int): List<RtInline> {
        val list = v as? List<*> ?: return emptyList()
        val out = ArrayList<RtInline>()
        for (x in list.take(max)) { if (!st.room()) break; out += inline(x, st) }
        return out
    }

    private fun inline(x: Any?, st: State): List<RtInline> {
        if (!st.count()) return emptyList()
        if (x is String) return listOf(RtInline.Text(x.take(MAX_TEXT)))
        val m = x as? Map<*, *> ?: return emptyList()
        return when (m["type"]) {
            "text" -> {
                val t = m["text"] as? String ?: return emptyList()
                listOf(RtInline.Text(t.take(MAX_TEXT), m["bold"] == true, m["italic"] == true, m["underline"] == true, m["strike"] == true, m["code"] == true, m["color"]?.takeIf { safeColor(it) } as? String))
            }
            "link" -> {
                val inner = inlines(m["inline"], st, 200)
                // an unsafe address: the text is drawn, without a link
                if (safeHref(m["href"])) listOf(RtInline.Link(m["href"] as String, inner)) else inner
            }
            "br" -> listOf(RtInline.Br)
            else -> emptyList()
        }
    }

    fun plain(inline: List<RtInline>): String = buildString {
        for (i in inline) when (i) { is RtInline.Text -> append(i.text); is RtInline.Link -> append(plain(i.inline)); RtInline.Br -> append('\n') }
    }
}
