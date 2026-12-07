package app.ownwing.core

/**
 * The account's language and the catalogs that exist (Nextcloud's codes name the files in
 * `assets/locales`, `tools/i18n/locales.json` maps each to the BCP 47 tag OwnWing keeps): pure, so the JVM tests cover it.
 */
object LanguageRules {
    /** The catalog's code for an account tag: `pt-BR` is `pt_BR`, `zh-Hans-CN` is `zh_CN`; "" (automatic) is null. */
    fun codeFor(tag: String?): String? {
        val t = tag?.trim().orEmpty()
        if (t.isEmpty()) return null
        return when (t) {
            "zh-Hans-CN" -> "zh_CN"
            "zh-Hant-HK" -> "zh_HK"
            "zh-Hant-TW" -> "zh_TW"
            else -> t.replace('-', '_')
        }
    }

    /** The account tag for a catalog code. */
    fun tagFor(code: String): String = when (code) {
        "zh_CN" -> "zh-Hans-CN"
        "zh_HK" -> "zh-Hant-HK"
        "zh_TW" -> "zh-Hant-TW"
        else -> code.replace('_', '-')
    }

    /** The catalog to use for [tag], among the files the app has ([available], codes): the exact code, else its language, else null (English). */
    fun match(tag: String?, available: Set<String>): String? {
        val code = codeFor(tag) ?: return null
        if (code == "en") return null
        return listOf(code, code.substringBefore('_')).firstOrNull { it in available && it != "en" }
    }

    /** The phone's own language to a catalog: `pt_BR`, then `pt`. */
    fun matchPhone(language: String, country: String, available: Set<String>): String? =
        listOf("${language}_$country", language).filter { it.isNotBlank() && !it.endsWith("_") }.firstOrNull { it in available && it != "en" }
}

/** Settings' search: case and accents ignored, every typed word found in the row's title or its group's name. */
/**
 * Settings' small semantic search, the same on the web (apps/auth/web/src/settingsWords.ts) and the iPhone
 * (OwnWingCore `SettingsSearchRules`), cases in packages/contracts/auth/settings-search.json: every word of the
 * query starts a word of the text (a row's title, the line under it and the words people use for it), or, from 4
 * letters, is one typo from such a word or from its start. Case and accents never count.
 */
object SettingsSearchRules {
    fun fold(s: String): String = java.text.Normalizer.normalize(s, java.text.Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "").lowercase().trim()

    private fun words(s: String): List<String> = fold(s).split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }

    /** At most one letter added, dropped, changed, or two swapped. */
    internal fun near(a: String, b: String): Boolean {
        if (kotlin.math.abs(a.length - b.length) > 1) return false
        var i = 0
        while (i < a.length && i < b.length && a[i] == b[i]) i++
        if (i == a.length || i == b.length) return kotlin.math.abs(a.length - b.length) <= 1
        val swap = i + 1 < a.length && i + 1 < b.length && a[i] == b[i + 1] && a[i + 1] == b[i] && a.substring(i + 2) == b.substring(i + 2)
        return swap || a.substring(i + 1) == b.substring(i + 1) || a.substring(i) == b.substring(i + 1) || a.substring(i + 1) == b.substring(i)
    }

    fun matches(query: String, text: String): Boolean {
        val want = words(query)
        if (want.isEmpty()) return false
        val have = words(text)
        return want.all { w -> have.any { h -> h.startsWith(w) || (w.length >= 3 && w in h) || (w.length >= 4 && (near(w, h) || near(w, h.take(w.length)))) } }
    }
}
