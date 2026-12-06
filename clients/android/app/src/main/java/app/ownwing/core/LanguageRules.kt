package app.ownwing.core

/**
 * The account's language and the catalogs that exist (Nextcloud's codes name the files in
 * `assets/locales`, `tools/i18n/locales.json` maps each to the BCP 47 tag OwnWing ID keeps): pure, so the JVM tests cover it.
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
object SettingsSearchRules {
    fun fold(s: String): String = java.text.Normalizer.normalize(s, java.text.Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "").lowercase().trim()

    fun matches(foldedQuery: String, title: String, detail: String?): Boolean {
        if (foldedQuery.isEmpty()) return false
        val hay = fold(title + " " + (detail ?: ""))
        return foldedQuery.split(Regex("\\s+")).all { it in hay }
    }
}
