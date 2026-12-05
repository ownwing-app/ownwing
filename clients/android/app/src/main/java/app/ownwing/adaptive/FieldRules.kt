package app.ownwing.adaptive

import java.text.Normalizer

/** The pure rules of revision 3's input fields (README § 4.12): tokens and the search of suggestions. */
object FieldRules {
    /** The HTML `type=email` rule (WHATWG), which is what a token of `tokenKind: email` must match. */
    private val EMAIL = Regex("^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$")

    fun tokenOk(kind: String, token: String): Boolean = when (kind) {
        "email" -> EMAIL.matches(token)
        "url" -> (token.startsWith("https://") && token.length > 8 && !token.substring(8).startsWith("/")) || (token.startsWith("http://") && token.length > 7 && !token.substring(7).startsWith("/"))
        else -> true
    }

    /** Whether a token list has one the kind refuses: drawn in `danger`, the field invalid until it's removed. */
    fun invalid(kind: String, tokens: List<*>): Boolean = tokens.any { it !is String || !tokenOk(kind, it) }

    /** The list after typing [text] and pressing Enter, comma (or space for email): trimmed, empty and duplicate ones dropped, at most [max]. */
    fun add(tokens: List<String>, text: String, max: Int): List<String> {
        val t = text.trim()
        if (t.isEmpty() || t in tokens || tokens.size >= max) return tokens
        return tokens + t
    }

    /** Whether typing [c] ends a token: Enter and comma always, space for email. */
    fun ends(c: Char, kind: String) = c == ',' || c == '\n' || (c == ' ' && kind == "email")

    /** Case- and accent-insensitive: `é` matches `E`. */
    fun fold(s: String): String = Normalizer.normalize(s, Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "").lowercase()

    fun matches(label: String, query: String): Boolean = query.isEmpty() || fold(label).contains(fold(query))
}
