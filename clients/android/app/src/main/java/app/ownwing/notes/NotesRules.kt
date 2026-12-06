package app.ownwing.notes

import app.ownwing.core.ApiError
import app.ownwing.core.OwnWingJson
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** What the phone decides the same way the server and the web do (JVM-tested; the iPhone's `NotesRules`). */
object NotesRules {
    /** A locked note's answer: 403 `{stepUp: true}`. */
    fun needsStepUp(status: Int, body: String?): Boolean {
        if (status != 403 || body.isNullOrBlank()) return false
        return runCatching { OwnWingJson.parseToJsonElement(body).jsonObject["stepUp"]?.jsonPrimitive?.booleanOrNull == true }.getOrDefault(false)
    }

    /** The `#words` in a text, lowercase, each once, in order (the server's tags): after a start, a space or an opening bracket. */
    fun tags(text: String): List<String> {
        val out = mutableListOf<String>()
        var i = 0
        while (i < text.length) {
            if (text[i] == '#' && (i == 0 || text[i - 1].isWhitespace() || text[i - 1] in "([{")) {
                var j = i + 1
                while (j < text.length && (text[j].isLetterOrDigit() || text[j] == '_' || text[j] == '-')) j++
                val word = text.substring(i + 1, j).lowercase().trim('-', '_')
                if (word.isNotEmpty() && word.any { it.isLetter() } && word !in out) out += word
                i = j
            } else i++
        }
        return out
    }

    /** The note's words, one block a line. */
    fun plainText(blocks: List<NotesBlock>): String = blocks.map { it.plainText }.filter { it.isNotEmpty() }.joinToString("\n")

    /** Its title: the first line with words, cut at 80 characters. */
    fun title(blocks: List<NotesBlock>): String {
        for (b in blocks) {
            val line = b.plainText.lineSequence().firstOrNull()?.trim() ?: ""
            if (line.isNotEmpty()) return line.take(80)
        }
        return ""
    }

    fun wordCount(blocks: List<NotesBlock>): Int = plainText(blocks).split(Regex("\\s+")).count { it.isNotEmpty() }

    /** The blocks a quick note's text makes: a paragraph a line (empty lines kept as space between). */
    fun blocks(fromText: String): List<NotesBlock> {
        val out = fromText.replace("\r\n", "\n").split("\n").map { NotesBlock.paragraph(it) }.toMutableList()
        while (out.isNotEmpty() && out.last().plainText.isEmpty()) out.removeAt(out.lastIndex)
        return out
    }

    /** What another app shared as text, as blocks: the title (if any) as a heading, then the words, a lone web address as a link. */
    fun sharedText(subject: String, words: String): List<NotesBlock> {
        val out = mutableListOf<NotesBlock>()
        if (subject.isNotBlank()) out.add(NotesBlock("heading", level = 1, runs = listOf(NotesRun(subject.trim()))))
        for (b in NotesRules.blocks(words)) {
            val text = b.plainText.trim()
            out.add(if (b.type == "paragraph" && Regex("^https?://\\S+$").matches(text)) b.copy(runs = listOf(NotesRun(text, link = text))) else b)
        }
        return out
    }

    /** Whether an outbox send failed for good (the note is gone, locked, or not yours to change: keeping it would retry forever) or only for now. */
    fun isPermanent(e: Throwable): Boolean = when (e) {
        is NotesLockedError -> true
        is ApiError.Server -> e.status in 400..499 && e.status != 408 && e.status != 429
        else -> false
    }
}

/** Editing a block's text without losing its marks (the phone's editor; plain Kotlin, tested on the JVM). */
object NotesEditing {
    enum class Mark { BOLD, ITALIC, UNDERLINE, STRIKE, CODE }

    /** The runs after the text became [newText]: what didn't change keeps its marks, the typed part takes the marks of the text just before it. */
    fun replaceText(runs: List<NotesRun>, newText: String): List<NotesRun> {
        val old = runs.joinToString("") { it.text }
        if (old == newText) return runs
        if (runs.isEmpty()) return if (newText.isEmpty()) emptyList() else listOf(NotesRun(newText))
        var p = 0
        while (p < old.length && p < newText.length && old[p] == newText[p]) p++
        var s = 0
        while (s < old.length - p && s < newText.length - p && old[old.length - 1 - s] == newText[newText.length - 1 - s]) s++
        val marks = ArrayList<NotesRun>(old.length)
        for (r in runs) repeat(r.text.length) { marks.add(r) }
        val typed = marks[maxOf(0, minOf(p - 1, marks.size - 1))]
        val out = mutableListOf<NotesRun>()
        fun add(c: Char, like: NotesRun) {
            val last = out.lastOrNull()
            if (last != null && last.marks == like.marks) out[out.lastIndex] = last.copy(text = last.text + c) else out.add(like.copy(text = c.toString()))
        }
        for (i in 0 until p) add(old[i], marks[i])
        for (c in newText.substring(p, newText.length - s)) add(c, typed)
        for (i in old.length - s until old.length) add(old[i], marks[i])
        return out
    }

    private fun value(m: Mark, r: NotesRun) = when (m) { Mark.BOLD -> r.bold; Mark.ITALIC -> r.italic; Mark.UNDERLINE -> r.underline; Mark.STRIKE -> r.strike; Mark.CODE -> r.code }

    /** Whether every run carries [mark]. */
    fun all(mark: Mark, runs: List<NotesRun>) = runs.isNotEmpty() && runs.all { value(mark, it) }

    /** Turns [mark] on for the whole block, or off when it is already on everywhere. */
    fun toggle(mark: Mark, runs: List<NotesRun>): List<NotesRun> {
        val on = !all(mark, runs)
        return merge(runs.map { r ->
            when (mark) { Mark.BOLD -> r.copy(bold = on); Mark.ITALIC -> r.copy(italic = on); Mark.UNDERLINE -> r.copy(underline = on); Mark.STRIKE -> r.copy(strike = on); Mark.CODE -> r.copy(code = on) }
        })
    }

    /** A colour (`#RRGGBB`) on the whole block; null takes it off. */
    fun color(color: String?, runs: List<NotesRun>): List<NotesRun> = merge(runs.map { it.copy(color = color) })

    /** Neighbouring runs with the same marks become one. */
    fun merge(runs: List<NotesRun>): List<NotesRun> {
        val out = mutableListOf<NotesRun>()
        for (r in runs) {
            if (r.text.isEmpty()) continue
            val last = out.lastOrNull()
            if (last != null && last.marks == r.marks) out[out.lastIndex] = last.copy(text = last.text + r.text) else out.add(r)
        }
        return out
    }

    /**
     * A block whose text got a line break (Return in the editor) splits in two at it: the second part
     * keeps a list item's kind (an unticked item for a checklist), anything else becomes a paragraph.
     * A Return on an empty list item ends the list instead (it becomes a paragraph).
     */
    fun splitAtReturn(block: NotesBlock, text: String): List<NotesBlock> {
        val nl = text.indexOf('\n')
        if (nl < 0) return listOf(block.copy(runs = replaceText(block.runs ?: emptyList(), text)))
        val head = text.substring(0, nl)
        val tail = text.substring(nl + 1)
        if (block.isListItem && head.isEmpty() && (block.runs ?: emptyList()).all { it.text.isEmpty() }) return listOf(NotesBlock.paragraph(tail))
        val headRuns = replaceText(block.runs ?: emptyList(), head + tail)
        val first = block.copy(runs = slice(headRuns, 0, head.length))
        val second = when (block.type) {
            "bullet", "ordered" -> NotesBlock(block.type, indent = block.indent ?: 0)
            "check" -> NotesBlock("check", indent = block.indent ?: 0, checked = false)
            else -> NotesBlock("paragraph")
        }.copy(runs = slice(headRuns, head.length, head.length + tail.length))
        return listOf(first) + splitAtReturn(second, tail)
    }

    /**
     * A link (`https://…`, or null to take one off) on characters [from] until [to] (the selection); an
     * empty selection means the whole block, or the link's own run when the cursor is inside one.
     */
    fun link(url: String?, runs: List<NotesRun>, from: Int, to: Int): List<NotesRun> {
        val total = runs.sumOf { it.text.length }
        var a = from.coerceIn(0, total)
        var b = to.coerceIn(0, total)
        if (a > b) { val x = a; a = b; b = x }
        if (a == b) {
            val at = linkSpan(runs, a)
            if (at != null) { a = at.first; b = at.second } else { a = 0; b = total }
        }
        val out = mutableListOf<NotesRun>()
        var pos = 0
        for (r in runs) {
            val n = r.text.length
            val s = maxOf(a, pos)
            val e = minOf(b, pos + n)
            if (s >= e) { out.add(r) } else {
                if (s > pos) out.add(r.copy(text = r.text.substring(0, s - pos)))
                out.add(r.copy(text = r.text.substring(s - pos, e - pos), link = url))
                if (e < pos + n) out.add(r.copy(text = r.text.substring(e - pos)))
            }
            pos += n
        }
        return merge(out)
    }

    /** The link under the selection [from] until [to] (a cursor: the character before it), or null. */
    fun linkAt(runs: List<NotesRun>, from: Int, to: Int): String? {
        if (from != to) return slice(runs, from, to).firstNotNullOfOrNull { it.link }
        var pos = 0
        for (r in runs) { val end = pos + r.text.length; if (r.link != null && from > pos && from <= end) return r.link; pos = end }
        return null
    }

    /** The span (from, to) of the link around character [at] (a cursor), or null. */
    fun linkSpan(runs: List<NotesRun>, at: Int): Pair<Int, Int>? {
        var pos = 0
        for (r in runs) {
            val end = pos + r.text.length
            if (r.link != null && at > pos && at <= end) {
                // the neighbouring runs of the same link belong to it
                var s = pos
                var e = end
                var q = 0
                val spans = runs.map { x -> (q to q + x.text.length).also { q += x.text.length } }
                var changed = true
                while (changed) {
                    changed = false
                    runs.forEachIndexed { i, x -> if (x.link == r.link) { val (xs, xe) = spans[i]; if (xe == s && xs < s) { s = xs; changed = true }; if (xs == e && xe > e) { e = xe; changed = true } } }
                }
                return s to e
            }
            pos = end
        }
        return null
    }

    /** A web address from what was typed: `example.com` gets `https://`; anything with another scheme or none sensible is refused. */
    fun normalizedURL(input: String): String? {
        val t = input.trim()
        if (t.isEmpty() || t.any { it.isWhitespace() }) return null
        val withScheme = if (Regex("^[A-Za-z][A-Za-z0-9+.-]*:").containsMatchIn(t)) t else "https://$t"
        val scheme = withScheme.substringBefore(':').lowercase()
        if (scheme !in setOf("http", "https", "mailto", "tel")) return null
        return if (scheme == "mailto" || scheme == "tel") withScheme else if (withScheme.substringAfter("://").isNotEmpty() && withScheme.substringAfter("://").contains('.')) withScheme else null
    }

    /** The runs covering characters [from] until [to]. */
    fun slice(runs: List<NotesRun>, from: Int, to: Int): List<NotesRun> {
        val out = mutableListOf<NotesRun>()
        var pos = 0
        for (r in runs) {
            val n = r.text.length
            val a = maxOf(from, pos)
            val b = minOf(to, pos + n)
            if (a < b) out.add(r.copy(text = r.text.substring(a - pos, b - pos)))
            pos += n
        }
        return merge(out)
    }
}

/** Editing a table block's cells (the first row is the header). Pure, tested on the JVM. */
object NotesTables {
    fun blank(rows: Int = 3, cols: Int = 3): List<List<String>> = List(rows) { List(cols) { "" } }
    fun width(rows: List<List<String>>) = rows.maxOfOrNull { it.size } ?: 0
    private fun square(rows: List<List<String>>): List<List<String>> { val w = width(rows); return rows.map { it + List(w - it.size) { "" } } }
    fun setCell(rows: List<List<String>>, r: Int, c: Int, text: String): List<List<String>> =
        square(rows).mapIndexed { i, row -> if (i != r) row else row.mapIndexed { j, v -> if (j == c) text else v } }
    fun addRow(rows: List<List<String>>, after: Int): List<List<String>> {
        val s = square(rows); val at = (after + 1).coerceIn(0, s.size)
        return s.take(at) + listOf(List(maxOf(width(s), 1)) { "" }) + s.drop(at)
    }
    fun addColumn(rows: List<List<String>>, after: Int): List<List<String>> {
        val s = square(rows).ifEmpty { listOf(emptyList()) }; val at = (after + 1).coerceIn(0, width(s))
        return s.map { it.take(at) + "" + it.drop(at) }
    }
    /** Removing the last row or column removes the table (an empty list). */
    fun removeRow(rows: List<List<String>>, at: Int): List<List<String>> = rows.filterIndexed { i, _ -> i != at }
    fun removeColumn(rows: List<List<String>>, at: Int): List<List<String>> {
        val s = square(rows).map { it.filterIndexed { j, _ -> j != at } }
        return if (s.all { it.isEmpty() }) emptyList() else s
    }
}
