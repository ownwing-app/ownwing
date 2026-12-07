package app.ownwing.adaptive

/** Keyboard shortcuts (README § 4.4, revision 3): an author's string to its canonical form or a refusal. Pure, held to `shortcuts` in vectors.json. */
object Shortcuts {
    enum class Refusal(val code: String) { SYNTAX("syntax"), MODIFIER("modifier"), KEY("key"), REFUSED("refused") }
    data class Step(val mod: Boolean, val ctrl: Boolean, val alt: Boolean, val shift: Boolean, val key: String)
    sealed class Parse {
        data class Ok(val canonical: String, val steps: List<Step>, val bare: Boolean) : Parse()
        data class Refused(val reason: Refusal) : Parse()
    }

    private val MODIFIERS = listOf("mod", "ctrl", "alt", "shift")
    val KEYS: Set<String> = (('a'..'z').map { it.toString() } + ('0'..'9').map { it.toString() } + (1..12).map { "f$it" } +
        listOf("enter", "escape", "space", "backspace", "delete", "up", "down", "left", "right", "slash", "period", "comma")).toSet()
    private val REFUSED = setOf(
        "mod+c", "mod+v", "mod+x", "mod+z", "mod+shift+z", "mod+y", "mod+a",
        "mod+q", "mod+w", "mod+t", "mod+shift+t", "mod+n", "mod+shift+n", "mod+r", "mod+shift+r", "mod+l", "mod+h", "mod+m", "mod+p", "mod+f", "mod+0",
        "f5", "f11", "f12", "mod+tab", "escape",
    )

    fun parse(input: String): Parse {
        if (input.isEmpty()) return Parse.Refused(Refusal.SYNTAX)
        val raw = input.lowercase().split(" ")
        if (raw.size > 2) return Parse.Refused(Refusal.SYNTAX)
        val steps = ArrayList<Step>(); val canon = ArrayList<String>()
        for (part in raw) {
            if (part.isEmpty()) return Parse.Refused(Refusal.SYNTAX)
            val bits = part.split("+").toMutableList()
            if (bits.any { it.isEmpty() }) return Parse.Refused(Refusal.SYNTAX)
            val key = bits.removeAt(bits.size - 1)
            val have = HashSet<String>()
            for (m in bits) {
                if (m !in MODIFIERS) return Parse.Refused(Refusal.MODIFIER)
                if (!have.add(m)) return Parse.Refused(Refusal.MODIFIER)
            }
            val text = (MODIFIERS.filter { it in have } + key).joinToString("+")
            if (text in REFUSED) return Parse.Refused(Refusal.REFUSED)
            if (key !in KEYS) return Parse.Refused(Refusal.KEY)
            steps += Step("mod" in have, "ctrl" in have, "alt" in have, "shift" in have, key)
            canon += text
        }
        return Parse.Ok(canon.joinToString(" "), steps, steps.any { !it.mod && !it.ctrl && !it.alt })
    }

    /** A key press as the matcher sees it: its name (`a`, `enter`, `f3`…) and which modifiers are down. `mod` and `ctrl` are both Control on Android. */
    data class Press(val key: String, val ctrl: Boolean, val alt: Boolean, val shift: Boolean)

    private fun Step.matches(p: Press) = key == p.key && (mod || ctrl) == p.ctrl && alt == p.alt && shift == p.shift

    /** What a press did: whether the screen swallowed it, and the shortcut that fired. */
    class Outcome<T>(val consumed: Boolean, val fired: T?)

    /**
     * The shortcuts of one screen (README § 4.4): single steps and chords (the second step within [CHORD_MS]); a step without
     * `mod`, `ctrl` or `alt` only fires when no text field has focus. Pure; the renderer feeds it each key press.
     */
    class Matcher<T>(private val entries: () -> List<Pair<Parse.Ok, T>>) {
        private var pending: List<Pair<Parse.Ok, T>> = emptyList()
        private var deadline = 0L

        fun feed(press: Press, now: Long, textFocus: Boolean): Outcome<T> {
            val all = entries()
            if (pending.isNotEmpty() && now <= deadline) {
                val hit = pending.firstOrNull { it.first.steps[1].matches(press) }
                pending = emptyList()
                if (hit != null) return Outcome(true, hit.second)
            }
            pending = emptyList()
            fun allowed(s: Step) = !(textFocus && !s.mod && !s.ctrl && !s.alt)
            all.firstOrNull { it.first.steps.size == 1 && it.first.steps[0].matches(press) && allowed(it.first.steps[0]) }?.let { return Outcome(true, it.second) }
            val starts = all.filter { it.first.steps.size == 2 && it.first.steps[0].matches(press) && allowed(it.first.steps[0]) }
            if (starts.isNotEmpty()) { pending = starts; deadline = now + CHORD_MS; return Outcome(true, null) }
            return Outcome(false, null)
        }
    }

    const val CHORD_MS = 1500L
}
