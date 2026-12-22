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
    /** The same for dates and numbers, with the phone's region; null until the app has loaded it (JVM tests). */
    @Volatile var formats: java.util.Locale? = null
    /** The account's language (a tag), whether this app speaks it or not; "" is Automatic. */
    @Volatile var chosen: String = ""
    /** The phone's own languages, most wanted first. */
    @Volatile var phone: List<String> = emptyList()
    /** The languages this app speaks besides English, by code: the catalogs in its assets. */
    @Volatile var spoken: Set<String> = emptySet()

    /** The language an extension's screens are in: the person's when it speaks it ([tags], from `/api/apps`), else English. */
    fun among(tags: List<String>): AppLanguage = LanguageRules.negotiate(chosen, phone, LanguageRules.speaksTags(tags))

    /** [l] for dates and numbers: the phone's region when the language names none. */
    fun formats(l: AppLanguage): java.util.Locale {
        val own = java.util.Locale.forLanguageTag(l.tag)
        val region = phone.firstOrNull()?.let { java.util.Locale.forLanguageTag(it).country }.orEmpty()
        return if (own.country.isEmpty() && region.length == 2) java.util.Locale.Builder().setLocale(own).setRegion(region).build() else own
    }
    @Volatile var formatter: (pattern: String, vars: Map<String, Any?>) -> String = ::simple

    /** `{name}` replaced; ICU plurals and selects need the app's formatter. */
    fun simple(pattern: String, vars: Map<String, Any?>): String {
        var s = pattern
        for ((k, v) in vars) s = s.replace("{$k}", v.toString())
        return s
    }
}

/** The locale every date, number and name of the app is written in: the language in force, never `Locale.getDefault()` (the phone's). */
val appLocale: java.util.Locale get() = I18n.formats ?: java.util.Locale.getDefault()

fun t(id: String, english: String, vars: Map<String, Any?> = emptyMap()): String {
    val pattern = I18n.catalog[id] ?: english
    if (vars.isEmpty() && !pattern.contains("'")) return pattern
    return try {
        I18n.formatter(pattern, vars)
    } catch (_: Exception) {
        I18n.simple(english, vars)
    }
}
