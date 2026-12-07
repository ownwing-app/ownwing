package app.ownwing.photos.ui

import android.content.Context

/** This phone's Photos choices (the iPhone keeps them in UserDefaults): where Photos opens. */
object PhotosPrefs {
    private const val FILE = "photos-ui"

    /** "home" (the default) or "library". */
    fun start(ctx: Context): String = runCatching { ctx.getSharedPreferences(FILE, 0).getString("start", "home") }.getOrNull() ?: "home"
    fun setStart(ctx: Context, v: String) { runCatching { ctx.getSharedPreferences(FILE, 0).edit().putString("start", v).apply() } }
}
