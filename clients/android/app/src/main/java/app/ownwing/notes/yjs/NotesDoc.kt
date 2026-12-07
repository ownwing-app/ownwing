package app.ownwing.notes.yjs

import app.ownwing.notes.NotesBlock
import app.ownwing.notes.NotesEditing
import app.ownwing.notes.NotesRun
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import java.util.Base64

/** A block read from the document, with the text it came from when typing into it is a simple edit. */
class DocBlock(val block: NotesBlock, val text: YType?)

/**
 * A note's Yjs document on the phone (`apps/notes/server/src/doc.rs` is the other side): the XML
 * fragment `default` holds the editor's tree; this reads it as [NotesBlock]s and turns the phone's
 * typing into Yjs updates. Anything but typing inside one paragraph (a Return, a mark, a table) goes
 * through the server's merge (`PUT /api/notes/{id}/blocks`) as before, and comes back as an update.
 */
class NotesDoc(val doc: YDoc = YDoc()) {
    private val fragment get() = doc.fragment(FRAGMENT)

    /** `hello`'s document, or a later `update`: base64 of a v1 update. */
    fun applyBase64(b64: String) = doc.apply(Base64.getDecoder().decode(b64))
    fun apply(update: ByteArray) = doc.apply(update)

    fun blocks(): List<NotesBlock> = read().map { it.block }

    /** A selection resolved in the blocks: the block's index and the offsets into its text. */
    class CursorPlace(val block: Int, val anchor: Int, val head: Int)

    /** Where [r] is now, as a block's index and an offset into its text; null when it isn't in a text block this phone shows. */
    fun place(r: RelPos, blocks: List<DocBlock> = read()): Pair<Int, Int>? {
        val item = r.item
        val text: YType
        val offset: Int
        if (item != null) {
            text = doc.holder(item) ?: return null
            offset = doc.indexIn(text, item) ?: return null
        } else {
            val t = r.type?.let { doc.typeAt(it) } ?: return null
            // the end of a paragraph: its one text, or the text itself
            text = (if (t.typeRef == YType.XML_TEXT) t else t.children().singleOrNull()?.takeIf { it.typeRef == YType.XML_TEXT }) ?: return null
            offset = doc.text(text).length
        }
        val block = blocks.indexOfFirst { it.text === text }
        return if (block < 0) null else block to offset
    }

    /** A cursor of someone else, where it is now (both ends in one block, else the head alone). */
    fun place(c: RemoteCursor, blocks: List<DocBlock> = read()): CursorPlace? {
        val head = c.head?.let { place(it, blocks) } ?: return null
        val anchor = c.anchor?.let { place(it, blocks) }?.takeIf { it.first == head.first } ?: head
        return CursorPlace(head.first, anchor.second, head.second)
    }

    /** A place in block [block]'s text (UTF-16 [offset]) that stays right while others type; null for a block that is not a text. */
    fun relPos(block: Int, offset: Int, blocks: List<DocBlock> = read()): RelPos? {
        val text = blocks.getOrNull(block)?.text ?: return null
        val o = offset.coerceIn(0, doc.text(text).length)
        return RelPos(text.item?.id, null, doc.idAt(text, o))
    }

    fun read(): List<DocBlock> {
        val out = ArrayList<DocBlock>()
        for (c in fragment.children()) readNode(c, 0, out)
        return out
    }

    /**
     * The update that makes the document say [mine] when that is only typing (characters added or
     * removed in one paragraph, heading, quote or list item) and the document says [now]; null when it
     * is anything else (the document is then left as it was).
     */
    fun typed(mine: List<NotesBlock>): ByteArray? {
        val have = read()
        if (have.size != mine.size) return null
        var at = -1
        for (i in have.indices) if (have[i].block != mine[i]) { if (at >= 0) return null; at = i }
        if (at < 0) return null
        val old = have[at].block
        val new = mine[at]
        val text = have[at].text ?: return null
        if (!old.hasRuns || old.copy(runs = null) != new.copy(runs = null)) return null
        val oldRuns = old.runs ?: emptyList()
        val oldText = oldRuns.joinToString("") { it.text }
        val newText = (new.runs ?: emptyList()).joinToString("") { it.text }
        if (doc.text(text) != oldText || (new.runs ?: emptyList()) != NotesEditing.replaceText(oldRuns, newText)) return null
        var p = 0
        while (p < oldText.length && p < newText.length && oldText[p] == newText[p]) p++
        var s = 0
        while (s < oldText.length - p && s < newText.length - p && oldText[oldText.length - 1 - s] == newText[newText.length - 1 - s]) s++
        val removed = oldText.length - p - s
        val added = newText.substring(p, newText.length - s)
        // typed text takes the marks of the character before it: at the very start of marked text, that is not what the document does
        if (added.isNotEmpty() && p == 0 && oldRuns.any { it.marks != NotesRun("") }) return null
        if (isSplitSurrogate(oldText, p) || isSplitSurrogate(oldText, p + removed)) return null
        val changes = ArrayList<Change>()
        if (removed > 0) changes.add(doc.deleteText(text, p, removed))
        if (added.isNotEmpty()) changes.add(doc.insertText(text, p, added))
        return doc.encode(Change(changes.flatMap { it.items }, changes.flatMap { it.deletes }))
    }

    private fun isSplitSurrogate(s: String, i: Int) = i in 1 until s.length && s[i - 1].isHighSurrogate() && s[i].isLowSurrogate()

    // ---------- reading (doc.rs `read_node`) ----------

    private fun attrString(el: YType, k: String): String? = when (val v = el.attribute(k)) {
        is String -> v
        is Long -> v.toString()
        is Double -> if (v == Math.rint(v)) v.toLong().toString() else v.toString()
        else -> null
    }

    private fun attrNum(el: YType, k: String): Double? = when (val v = el.attribute(k)) {
        is Long -> v.toDouble()
        is Double -> v
        is String -> v.toDoubleOrNull()
        else -> null
    }

    private fun attrBool(el: YType, k: String): Boolean = el.attribute(k) == true || attrString(el, k) == "true"

    private fun isElement(t: YType, vararg names: String) = t.typeRef == YType.XML_ELEMENT && t.nodeName in names

    private fun soleText(kids: List<YType>): YType? = kids.singleOrNull()?.takeIf { it.typeRef == YType.XML_TEXT }

    private fun readNode(node: YType, indent: Int, out: MutableList<DocBlock>) {
        when (node.typeRef) {
            YType.XML_TEXT -> out.add(DocBlock(NotesBlock("paragraph", runs = runsOf(listOf(node))), node))
            YType.XML_FRAGMENT -> node.children().forEach { readNode(it, indent, out) }
            YType.XML_ELEMENT -> {
                val kids = node.children()
                when (node.nodeName) {
                    "paragraph" -> out.add(DocBlock(NotesBlock("paragraph", runs = runsOf(kids)), soleText(kids)))
                    "heading" -> out.add(DocBlock(NotesBlock("heading", level = (attrNum(node, "level") ?: 1.0).coerceIn(1.0, 3.0).toInt(), runs = runsOf(kids)), soleText(kids)))
                    "blockquote" -> for (k in kids) {
                        if (isElement(k, "paragraph", "heading")) { val ks = k.children(); out.add(DocBlock(NotesBlock("quote", runs = runsOf(ks)), soleText(ks))) } else readNode(k, indent, out)
                    }
                    "codeBlock" -> out.add(DocBlock(NotesBlock("code", language = attrString(node, "language") ?: "", text = kids.joinToString("") { plain(it) }), null))
                    "horizontalRule" -> out.add(DocBlock(NotesBlock("divider"), null))
                    "bulletList", "orderedList", "taskList" -> {
                        val kind = when (node.nodeName) { "bulletList" -> "bullet"; "orderedList" -> "ordered"; else -> "check" }
                        for (li in kids) {
                            if (li.typeRef != YType.XML_ELEMENT) continue
                            val checked = attrBool(li, "checked")
                            var first = true
                            for (c in li.children()) {
                                if (first && isElement(c, "paragraph", "heading")) {
                                    val ks = c.children()
                                    out.add(DocBlock(NotesBlock(kind, runs = runsOf(ks), indent = indent, checked = if (kind == "check") checked else null), soleText(ks)))
                                    first = false
                                } else if (isElement(c, "bulletList", "orderedList", "taskList")) readNode(c, indent + 1, out)
                                else readNode(c, indent, out)
                            }
                            if (first) out.add(DocBlock(NotesBlock(kind, runs = emptyList(), indent = indent, checked = if (kind == "check") checked else null), null))
                        }
                    }
                    "table" -> out.add(DocBlock(NotesBlock("table", rows = kids.filter { it.typeRef == YType.XML_ELEMENT }.map { row -> row.children().map { plain(it).trimEnd('\n') } }), null))
                    "image" -> {
                        val src = attrString(node, "src") ?: ""
                        out.add(DocBlock(NotesBlock("image", attachment = src.removePrefix(ATTACHMENTS), name = attrString(node, "alt") ?: ""), null))
                    }
                    "fileAttachment" -> out.add(DocBlock(NotesBlock("file", attachment = attrString(node, "id") ?: "", name = attrString(node, "name") ?: "", size = (attrNum(node, "size") ?: 0.0).toLong(), mime = attrString(node, "mime") ?: ""), null))
                    "hardBreak" -> out.add(DocBlock(NotesBlock("paragraph", runs = emptyList()), null))
                    else -> kids.forEach { readNode(it, indent, out) }
                }
            }
            else -> {}
        }
    }

    /** The text of a node and everything inside it, blocks on their own lines. */
    private fun plain(node: YType): String = when (node.typeRef) {
        YType.XML_TEXT -> doc.text(node)
        YType.XML_FRAGMENT -> node.children().joinToString("") { plain(it) }
        YType.XML_ELEMENT -> if (node.nodeName == "hardBreak") "\n" else {
            val inner = node.children().joinToString("") { plain(it) }
            if (node.nodeName == "paragraph" || node.nodeName == "heading") inner + "\n" else inner
        }
        else -> ""
    }

    private fun markName(k: String) = k.substringBefore("--")

    private fun mapGet(v: Any?, k: String): String? = ((v as? JsonObject)?.get(k) as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull?.takeIf { it.isNotEmpty() }

    private fun runsOf(nodes: List<YType>): List<NotesRun> {
        val runs = ArrayList<NotesRun>()
        fun push(r: NotesRun) {
            if (r.text.isEmpty()) return
            val last = runs.lastOrNull()
            if (last != null && last.marks == r.marks) runs[runs.lastIndex] = last.copy(text = last.text + r.text) else runs.add(r)
        }
        for (n in nodes) when {
            n.typeRef == YType.XML_TEXT -> {
                val marks = LinkedHashMap<String, kotlinx.serialization.json.JsonElement>()
                for (item in n.items()) when (val c = item.content) {
                    is Content.Format -> if (c.value is kotlinx.serialization.json.JsonNull) marks.remove(c.key) else marks[c.key] = c.value
                    is Content.Str -> {
                        var r = NotesRun(c.s)
                        for ((k, v) in marks) r = when (markName(k)) {
                            "bold" -> r.copy(bold = true)
                            "italic" -> r.copy(italic = true)
                            "underline" -> r.copy(underline = true)
                            "strike" -> r.copy(strike = true)
                            "code" -> r.copy(code = true)
                            "textStyle" -> r.copy(color = mapGet(v, "color"))
                            "link" -> r.copy(link = mapGet(v, "href"))
                            else -> r
                        }
                        push(r)
                    }
                    else -> {}
                }
            }
            n.typeRef == YType.XML_ELEMENT && n.nodeName == "hardBreak" -> push(NotesRun("\n"))
            n.typeRef == YType.XML_ELEMENT -> runsOf(n.children()).forEach { push(it) }
        }
        return runs
    }

    companion object {
        const val FRAGMENT = "default"
        const val ATTACHMENTS = "/api/attachments/"
    }
}
