package app.ownwing.adaptive

import app.ownwing.adaptive.expr.Values

/** The `table` block's pure parts (packages/contracts/ui/README.md § 4.9): sorting, widths, the remembered widths. */
object TableMath {
    /** `sort()`'s order (§ 8.4): numbers, then strings (by code point), then booleans (false first), then other values (kept in order). */
    private fun rank(x: Any?): Int = when (x) { is Number -> 0; is String -> 1; is Boolean -> 2; else -> 3 }

    fun compareKeys(x: Any?, y: Any?): Int {
        val a = rank(x); val b = rank(y)
        if (a != b) return a - b
        return when (a) {
            0 -> { val p = (x as Number).toDouble(); val q = (y as Number).toDouble(); if (p < q) -1 else if (p > q) 1 else 0 }
            1 -> Values.compareStrings(x as String, y as String)
            2 -> (if (x as Boolean) 1 else 0) - (if (y as Boolean) 1 else 0)
            else -> 0
        }
    }

    /** The order of [keys] (one per row, source order) as indexes: stable, null always last in both directions. [desc] reverses the comparison, not the ties. */
    fun order(keys: List<Any?>, desc: Boolean): List<Int> {
        val idx = keys.indices.toList()
        val (nulls, rest) = idx.partition { keys[it] == null }
        val sorted = rest.sortedWith { i, j -> val c = compareKeys(keys[i], keys[j]); if (desc) -c else c }  // sortedWith is stable
        return sorted + nulls
    }

    /** A header tap: not sorted by this column → asc; asc → desc; desc → back to the source order (null). */
    fun nextSort(by: String?, dir: String?, column: String): Pair<String?, String> = when {
        by != column -> column to "asc"
        dir == "asc" -> column to "desc"
        else -> null to "asc"
    }

    /**
     * Column widths in points: fixed ones as given (from [fixed], null = `fill`), the `fill` ones sharing what is left of [available] equally,
     * none under its [minWidth]. [override] is a width the person chose (a resized `fill` column becomes a fixed one).
     */
    fun widths(fixed: List<Double?>, minWidth: List<Double>, override: List<Double?>, available: Double): List<Double> {
        val given = fixed.indices.map { override[it] ?: fixed[it] }
        val used = given.filterNotNull().sum()
        val fills = given.count { it == null }
        val each = if (fills > 0) Math.max(0.0, available - used) / fills else 0.0
        return given.indices.map { i -> Math.max(minWidth[i], given[i] ?: each) }
    }

    fun clampWidth(w: Double, minWidth: Double) = w.coerceIn(minWidth, 2000.0)
}

/** Widths people chose, per device: the oldest of more than 200 entries goes. The key is the extension, the screen's path without its query, the table's `id` and the column's `id`. */
class TableWidths(entries: Map<String, Double> = emptyMap()) {
    private val map = LinkedHashMap<String, Double>(entries)

    fun get(key: String): Double? = map[key]

    fun set(key: String, width: Double) {
        map.remove(key)
        map[key] = width
        while (map.size > MAX) map.remove(map.keys.first())
    }

    fun remove(key: String) { map.remove(key) }
    fun clear() = map.clear()
    fun snapshot(): Map<String, Double> = LinkedHashMap(map)

    companion object {
        const val MAX = 200
        fun key(ext: String, screenPath: String, table: String, column: String) = "$ext|${screenPath.substringBefore('?')}|$table|$column"
    }
}
