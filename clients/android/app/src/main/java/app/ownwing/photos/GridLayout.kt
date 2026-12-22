package app.ownwing.photos

import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import app.ownwing.core.appLocale

/**
 * The library layouts, a port of the iPhone's `GridLayout.swift` (itself a line-for-line port of
 * apps/photos/web/src/grid/layout.ts: keep the three in step): stories (a dateline per day, a lead
 * photo when the day has 5+), justified grids, square grids, a list. Pure, phone widths only.
 */
enum class GridView(val wire: String) {
    STORIES("stories"), GRID_S("grid-s"), GRID_M("grid-m"), GRID_L("grid-l"),
    SQUARES_S("squares-s"), SQUARES_M("squares-m"), SQUARES_L("squares-l"), LIST("list"), FLAT("flat");

    enum class Family { STORIES, GRID, SQUARES, LIST }

    val family: Family
        get() = when (this) {
            STORIES, FLAT -> Family.STORIES
            GRID_S, GRID_M, GRID_L -> Family.GRID
            SQUARES_S, SQUARES_M, SQUARES_L -> Family.SQUARES
            LIST -> Family.LIST
        }

    /** Pinch out: bigger tiles. */
    val bigger: GridView
        get() = when (this) { STORIES -> GRID_L; GRID_S -> GRID_M; GRID_M -> GRID_L; SQUARES_S -> SQUARES_M; SQUARES_M -> SQUARES_L; else -> this }

    /** Pinch in: smaller tiles. */
    val smaller: GridView
        get() = when (this) { STORIES -> GRID_M; GRID_L -> GRID_M; GRID_M -> GRID_S; SQUARES_L -> SQUARES_M; SQUARES_M -> SQUARES_S; else -> this }

    companion object {
        fun of(wire: String?): GridView = entries.firstOrNull { it.wire == wire } ?: STORIES

        /** The size a family starts at when chosen. */
        fun defaultOf(f: Family): GridView = when (f) { Family.STORIES -> STORIES; Family.GRID -> GRID_M; Family.SQUARES -> SQUARES_M; Family.LIST -> LIST }
    }
}

data class GridBox(val x: Float, val y: Float, val w: Float, val h: Float)

data class GridSection(val start: Int, val end: Int, val y: Float, val x: Float, val w: Float, val packed: Boolean, val key: Long, val lead: Int)

class GridLayout(
    val width: Float, val view: GridView, val height: Float, val header: Float,
    val boxes: List<GridBox>, val sections: List<GridSection>,
) {
    /** Indices whose box meets the band [top, bottom]. */
    fun visible(top: Float, bottom: Float): List<Int> = boxes.indices.filter { boxes[it].y <= bottom && boxes[it].y + boxes[it].h >= top }

    private enum class Group { DAY, MONTH, NONE }
    private enum class Kind { JUSTIFIED, SQUARES, LIST }
    private class Spec(val kind: Kind, val group: Group, val rowH: Float, val target: Float, val header: Float, val lead: Boolean, val pack: Boolean, val small: Boolean)

    companion object {
        private fun spec(v: GridView): Spec = when (v) {
            GridView.STORIES -> Spec(Kind.JUSTIFIED, Group.DAY, 148f, 0f, 52f, lead = true, pack = true, small = false)
            GridView.GRID_L -> Spec(Kind.JUSTIFIED, Group.DAY, 190f, 0f, 52f, lead = false, pack = true, small = false)
            GridView.GRID_M -> Spec(Kind.JUSTIFIED, Group.DAY, 104f, 0f, 44f, lead = false, pack = true, small = false)
            GridView.GRID_S -> Spec(Kind.JUSTIFIED, Group.MONTH, 62f, 0f, 38f, lead = false, pack = false, small = true)
            GridView.SQUARES_L -> Spec(Kind.SQUARES, Group.DAY, 0f, 180f, 52f, lead = false, pack = false, small = false)
            GridView.SQUARES_M -> Spec(Kind.SQUARES, Group.DAY, 0f, 120f, 44f, lead = false, pack = false, small = false)
            GridView.SQUARES_S -> Spec(Kind.SQUARES, Group.MONTH, 0f, 74f, 38f, lead = false, pack = false, small = true)
            GridView.LIST -> Spec(Kind.LIST, Group.MONTH, 68f, 0f, 48f, lead = false, pack = false, small = false)
            GridView.FLAT -> Spec(Kind.JUSTIFIED, Group.NONE, 104f, 0f, 0f, lead = false, pack = false, small = false)
        }

        fun dayOf(t: Long): Long = Math.floorDiv(t, 86400L)

        /** year * 12 + month (0-based) of a wall-clock second. */
        fun monthOf(t: Long): Long {
            val d = java.time.LocalDate.ofEpochDay(dayOf(t))
            return d.year * 12L + (d.monthValue - 1)
        }

        /** The dateline text of a section key: a day, a month, or null for "No date" (-1). */
        fun isUndatedKey(key: Long) = key == -1L

        fun make(items: List<TimelineItem>, width: Float, view: GridView): GridLayout {
            val n = items.size
            val sp = spec(view)
            val gap = if (sp.kind == Kind.LIST) 0f else 3f
            val rowH = sp.rowH
            val header = sp.header
            val boxes = MutableList(n) { GridBox(0f, 0f, 0f, 0f) }
            val sections = mutableListOf<GridSection>()
            fun ratio(i: Int): Float {
                val it = items[i]
                val r = if (it.height > 0) it.width.toFloat() / it.height else 1f
                return min(3f, max(0.5f, r))
            }
            fun undated(i: Int) = items[i].flags and 64 != 0
            fun groupKey(i: Int): Long = when (sp.group) {
                Group.NONE -> 0
                Group.MONTH -> if (undated(i)) -1 else monthOf(items[i].taken)
                Group.DAY -> if (undated(i)) -1 else dayOf(items[i].taken)
            }
            val groupGap = if (sp.small) 6f else 14f

            if (sp.kind != Kind.JUSTIFIED) {
                var y = 0f
                var i = 0
                val cols = if (sp.kind == Kind.LIST) 1 else max(2, ((width + gap) / (sp.target + gap)).roundToInt())
                val size = if (sp.kind == Kind.LIST) 0f else (width - (cols - 1) * gap) / cols
                while (i < n) {
                    val key = groupKey(i)
                    var end = i + 1
                    while (end < n && groupKey(end) == key) end++
                    sections += GridSection(i, end, y, 0f, width, false, key, -1)
                    y += header
                    for (k in i until end) {
                        val c = (k - i) % cols
                        val r = (k - i) / cols
                        boxes[k] = if (sp.kind == Kind.LIST) GridBox(0f, y + r * rowH, width, rowH)
                        else GridBox(c * (size + gap), y + r * (size + gap), size, size)
                    }
                    val rowsCount = (end - i + cols - 1) / cols
                    y += if (sp.kind == Kind.LIST) rowsCount * rowH else rowsCount * (size + gap) - gap
                    y += if (sp.kind == Kind.LIST) 18f else groupGap + 8
                    i = end
                }
                return GridLayout(width, view, ceil(y), header, boxes, sections)
            }

            // justified rows inside [x0, x0 + avail] from y; returns (new y, items placed)
            fun rows(list: List<Int>, x0: Float, avail: Float, y0: Float, maxRows: Int, stretchLast: Boolean, maxScale: Float = 1.9f): Pair<Float, Int> {
                var y = y0
                var i = 0
                var made = 0
                while (i < list.size && made < maxRows) {
                    var sum = 0f
                    var j = i
                    while (j < list.size) {
                        sum += ratio(list[j])
                        j++
                        if (sum * rowH + (j - i - 1) * gap >= avail) break
                    }
                    val count = j - i
                    val full = sum * rowH + (count - 1) * gap >= avail
                    var h = if (full || stretchLast) (avail - (count - 1) * gap) / sum else rowH
                    h = min(h, rowH * maxScale)
                    var x = x0
                    for (k in i until j) {
                        val it = list[k]
                        val w = if (k == j - 1 && (full || (stretchLast && h < rowH * maxScale))) x0 + avail - x else ratio(it) * h
                        boxes[it] = GridBox(x, y, w, h)
                        x += w + gap
                    }
                    y += h + gap
                    i = j
                    made++
                }
                return y to i
            }

            val dayGap = 14f
            val minHead = 104f
            var band: Pair<Float, Float>? = null // y, x
            var y = 0f
            fun closeBand() {
                band?.let { b -> y = b.first + header + rowH + gap + groupGap; band = null }
            }
            fun natural(from: Int, to: Int): Float {
                var s = 0f
                for (k in from until to) s += ratio(k)
                return s * rowH + (to - from - 1) * gap
            }

            var i = 0
            while (i < n) {
                val key = groupKey(i)
                var end = i + 1
                while (end < n && groupKey(end) == key) end++
                val count = end - i
                val nat = if (sp.pack) natural(i, end) else Float.POSITIVE_INFINITY
                if (key != -1L && nat <= width * 0.6f && !(sp.lead && count >= 5)) {
                    val gw = max(nat, minHead)
                    band?.let { b -> if (b.second + gw > width) closeBand() }
                    if (band == null) band = y to 0f
                    val b = band!!
                    sections += GridSection(i, end, b.first, b.second, gw, true, key, -1)
                    var x = b.second
                    for (k in i until end) {
                        val w = ratio(k) * rowH
                        boxes[k] = GridBox(x, b.first + header, w, rowH)
                        x += w + gap
                    }
                    band = b.first to (b.second + gw + dayGap)
                    i = end
                    continue
                }
                closeBand()
                var lead = -1
                y += header
                val sectionY = y - header
                if (sp.lead && count >= 5 && width >= 300 && key != -1L) {
                    // the lead: the day's first favourite real photo, else its first real photo
                    for (k in i until end) if (lead < 0 && items[k].flags and 4 != 0 && items[k].flags2 == 0) lead = k
                    for (k in i until end) if (lead < 0 && items[k].flags2 == 0 && items[k].flags and 1 == 0) lead = k
                    if (lead < 0) lead = i
                    val rest = (i until end).filter { it != lead }
                    // phones: the lead runs full width above the day's justified run
                    val lh = min(width / max(ratio(lead), 0.8f), rowH * 2.4f)
                    boxes[lead] = GridBox(0f, y, width, lh)
                    y = rows(rest, 0f, width, y + lh + gap, Int.MAX_VALUE, false).first
                } else {
                    y = rows((i until end).toList(), 0f, width, y, Int.MAX_VALUE, false).first
                }
                y += groupGap
                sections += GridSection(i, end, sectionY, 0f, width, false, key, lead)
                i = end
            }
            closeBand()
            return GridLayout(width, view, ceil(y), header, boxes, sections.sortedWith(compareBy({ it.y }, { it.x })))
        }
    }
}

/** The line a library section gets: a day, a month, or "No date" (null). */
object GridHeads {
    fun title(view: GridView, key: Long, locale: java.util.Locale = appLocale): String? {
        if (key == -1L) return null
        val month = when (view) { GridView.GRID_S, GridView.SQUARES_S, GridView.LIST -> true; else -> false }
        return if (month) {
            java.time.YearMonth.of(Math.floorDiv(key, 12L).toInt(), (Math.floorMod(key, 12L) + 1).toInt())
                .format(java.time.format.DateTimeFormatter.ofPattern("LLLL yyyy", locale))
        } else {
            java.time.LocalDate.ofEpochDay(key).format(java.time.format.DateTimeFormatter.ofLocalizedDate(java.time.format.FormatStyle.FULL).withLocale(locale))
        }
    }
}
