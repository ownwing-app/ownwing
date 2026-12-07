package app.ownwing.adaptive

/** Revision 3's parsing helpers (packages/contracts/ui/README.md § 8.4): `parseNumber`, `parseDuration`, `urlEncode`. Pure, held to `parsing` in vectors.json. */
object Parsing {
    private val SPACES = Regex("[\\p{Zs}\\t'\\u2019]")
    private val NUMBER = Regex("^[+-]?([0-9]+(\\.[0-9]+)?|\\.[0-9]+)$")

    fun parseNumber(text: String, decimal: Char): Double? {
        var t = SPACES.replace(text, "")
        t = t.replace(if (decimal == '.') "," else ".", "")
        t = t.replace(decimal.toString(), ".")
        if (t.startsWith("−")) t = "-" + t.substring(1)
        if (!NUMBER.matches(t)) return null
        val n = t.toDouble()
        return if (!n.isFinite()) null else if (n == 0.0) 0.0 else n
    }

    private const val MAX_MS = 8.64e15
    private val HM = Regex("^([0-9]+):([0-9]{2})$")
    private val HMS = Regex("^([0-9]+):([0-9]{2}):([0-9]{2})$")
    private val BARE = Regex("^([0-9]+)(?:[.,]([0-9]+))?$")
    private val UNITS = Regex("^(?:([0-9]+)[ \\t]*h[ \\t]*)?(?:([0-9]+)[ \\t]*(?:min|m)[ \\t]*)?(?:([0-9]+)[ \\t]*s)?$")
    private val H_BARE = Regex("^(?:([0-9]+)[ \\t]*h[ \\t]*)?([0-9]+)$")
    private val M_BARE = Regex("^(?:([0-9]+)[ \\t]*h[ \\t]*)?([0-9]+)[ \\t]*(?:min|m)[ \\t]*([0-9]+)$")

    private fun n(s: String) = if (s.isEmpty()) 0.0 else s.toDouble()

    fun parseDuration(text: String): Double? {
        val t = text.trim { it == ' ' || it == '\t' }.lowercase()
        var ms: Double? = null
        var m: MatchResult?
        m = HM.matchEntire(t)
        if (m != null) {
            ms = if (n(m.groupValues[2]) < 60) (n(m.groupValues[1]) * 60 + n(m.groupValues[2])) * 60000 else null
        } else {
            m = HMS.matchEntire(t)
            if (m != null) {
                val g = m.groupValues
                ms = if (n(g[2]) < 60 && n(g[3]) < 60) ((n(g[1]) * 60 + n(g[2])) * 60 + n(g[3])) * 1000 else null
            } else {
                m = BARE.matchEntire(t)
                if (m != null) {
                    val s = m.groupValues[1] + (if (m.groupValues[2].isNotEmpty()) "." + m.groupValues[2] else "")
                    ms = Math.floor(s.toDouble() * 3600000 + 0.5)
                } else {
                    m = UNITS.matchEntire(t)
                    if (m != null && m.groupValues.drop(1).any { it.isNotEmpty() }) {
                        val g = m.groupValues
                        ms = (n(g[1]) * 3600 + n(g[2]) * 60 + n(g[3])) * 1000
                    } else {
                        m = H_BARE.matchEntire(t)
                        if (m != null && m.groupValues[1].isNotEmpty()) {
                            ms = (n(m.groupValues[1]) * 3600 + n(m.groupValues[2]) * 60) * 1000
                        } else {
                            m = M_BARE.matchEntire(t)
                            if (m != null) {
                                val g = m.groupValues
                                ms = (n(g[1]) * 3600 + n(g[2]) * 60 + n(g[3])) * 1000
                            }
                        }
                    }
                }
            }
        }
        return if (ms != null && ms.isFinite() && ms <= MAX_MS) (if (ms == 0.0) 0.0 else ms) else null
    }

    fun urlEncode(text: String): String {
        val sb = StringBuilder()
        for (b in text.toByteArray(Charsets.UTF_8)) {
            val c = b.toInt() and 255
            if ((c in 0x30..0x39) || (c in 0x41..0x5a) || (c in 0x61..0x7a) || c == 0x2d || c == 0x2e || c == 0x5f || c == 0x7e) sb.append(c.toChar())
            else sb.append('%').append("0123456789ABCDEF"[c shr 4]).append("0123456789ABCDEF"[c and 15])
        }
        return sb.toString()
    }
}
