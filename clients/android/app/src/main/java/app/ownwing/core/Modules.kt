package app.ownwing.core

import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

/**
 * A native module of the app. Its id is the app's client id at OwnWing ID and keys what the phone
 * stores (`server.<id>`, `discovered.<id>`, the credential), as on the iPhone (`ModuleID`).
 */
enum class ModuleID(val id: String) {
    FILES("files"),
    PHOTOS("photos"),
    NOTES("notes"),
    CALENDAR("calendar"),
    REMINDERS("reminders"),
    CONTACTS("contacts");

    val title: String get() = when (this) {
        FILES -> t("android.module.files", "Files")
        PHOTOS -> t("android.module.photos", "Photos")
        NOTES -> t("android.module.notes", "Notes")
        CALENDAR -> t("android.module.calendar", "Calendar")
        REMINDERS -> t("android.module.reminders", "Reminders")
        CONTACTS -> t("android.module.contacts", "Contacts")
    }

    companion object {
        fun of(appId: String): ModuleID? = entries.firstOrNull { it.id == appId }
    }
}

/**
 * Where everything lives: OwnWing ID's address (typed on first launch) and each module's address,
 * from OwnWing ID's launcher list (`GET /api/apps`) unless one was typed in Settings.
 */
class ServerSettings(private val store: KeyValueStore) {
    var ownwingID: HttpUrl?
        get() = store.string(KEY_ID)?.toHttpUrlOrNull()
        set(v) = store.set(KEY_ID, v?.toString())

    fun url(m: ModuleID): HttpUrl? = typed(m) ?: store.string("discovered.${m.id}")?.toHttpUrlOrNull()
    fun typed(m: ModuleID): HttpUrl? = store.string("server.${m.id}")?.toHttpUrlOrNull()
    fun setTyped(m: ModuleID, url: HttpUrl?) = store.set("server.${m.id}", url?.toString())

    /** OwnWing ID's list: each module's address. The modules whose address changed. */
    fun setDiscovered(apps: List<AppEntry>): List<ModuleID> {
        val changed = mutableListOf<ModuleID>()
        for (m in ModuleID.entries) {
            val before = url(m)
            val found = apps.firstOrNull { it.id == m.id }?.url?.let { Http.parseAddress(it) }
            store.set("discovered.${m.id}", found?.toString())
            if (url(m) != before) changed += m
        }
        return changed
    }

    companion object {
        const val KEY_ID = "server.ownwingid"
    }
}
