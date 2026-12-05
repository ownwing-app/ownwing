package app.ownwing.core

/**
 * The app's strings: `t("android.<area>.<what>", "English", vars)`. `tools/scripts/i18n/i18n extract`
 * copies the English into `assets/locales/en.json`; `build` writes each language's catalog next to
 * it (the iPhone's words are reused through the translation memory). The app loads the phone's
 * language at start ([I18n.catalog]) and formats ICU messages with Android's ICU ([I18n.formatter]);
 * plain JVM tests keep the English and a simple `{name}` formatter.
 */
object I18n {
    @Volatile var catalog: Map<String, String> = emptyMap()
    /** BCP 47 tag of the language in use. */
    @Volatile var locale: String = "en"
    @Volatile var formatter: (pattern: String, vars: Map<String, Any?>) -> String = ::simple

    /** `{name}` replaced; ICU plurals and selects need the app's formatter. */
    fun simple(pattern: String, vars: Map<String, Any?>): String {
        var s = pattern
        for ((k, v) in vars) s = s.replace("{$k}", v.toString())
        return s
    }
}

fun t(id: String, english: String, vars: Map<String, Any?> = emptyMap()): String {
    val pattern = I18n.catalog[id] ?: english
    if (vars.isEmpty() && !pattern.contains("'")) return pattern
    return try {
        I18n.formatter(pattern, vars)
    } catch (_: Exception) {
        I18n.simple(english, vars)
    }
}
