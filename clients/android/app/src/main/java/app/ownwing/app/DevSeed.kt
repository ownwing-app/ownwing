package app.ownwing.app

import android.content.Context
import app.ownwing.BuildConfig
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingID
import app.ownwing.core.ServerSettings
import org.json.JSONObject
import java.io.File

/**
 * Debug builds only (the iPhone's `OWNWING_DEV_*`): `tools/scripts/agent/android-emu.sh` pushes a `dev.json` into the
 * app's external files folder, and the app starts signed in to it with no real OwnWing: OwnWing's address
 * (a fake serving the fixtures in `packages/contracts/auth/`, `clients/android/dev/fake-servers.py`), and each module's dev-server address with
 * its dev credential. Nothing here runs in a release build, and a phone has no such file.
 *
 *     {"id": "http://10.0.2.2:8110", "modules": {"files": {"url": "…", "credential": "…"}, …}, "appearance": "dark"}
 *
 * The route (`--es route …` on the launch intent) says where to open: `hub`, `settings[/<page>]`, `module/<id>`,
 * `adaptive/<id>`.
 */
object DevSeed {
    fun apply(context: Context) {
        if (!BuildConfig.DEBUG) return
        val file = File(context.getExternalFilesDir(null), "dev.json").takeIf { it.exists() } ?: return
        val dev = runCatching { JSONObject(file.readText()) }.getOrNull() ?: return
        val prefs = Prefs(context)
        val secrets = SecureStore(context)
        val servers = ServerSettings(prefs)
        servers.ownwingID = app.ownwing.core.Http.parseAddress(dev.getString("id"))
        secrets.save(OwnWingID.CREDENTIAL, "hrt_dev")
        prefs.set(AppModel.APPEARANCE, dev.optString("appearance", "system"))
        val modules = dev.optJSONObject("modules") ?: JSONObject()
        for (m in ModuleID.entries) {
            val entry = modules.optJSONObject(m.id)
            if (entry == null) { servers.setTyped(m, null); secrets.save(AppModel.credKey(m), null); continue }
            servers.setTyped(m, app.ownwing.core.Http.parseAddress(entry.getString("url")))
            secrets.save(AppModel.credKey(m), entry.optString("credential").ifEmpty { null })
        }
    }

    /** The place a debug launch asks for (`route`), as a screen stack on top of the hub. */
    fun route(route: String?): List<Screen> {
        if (!BuildConfig.DEBUG || route.isNullOrBlank()) return emptyList()
        val (head, tail) = route.substringBefore('/') to route.substringAfter('/', "")
        return when (head) {
            "settings" -> listOf(Screen.Settings(), *(settingsPage(tail)?.let { arrayOf<Screen>(Screen.Settings(it)) } ?: emptyArray()))
            "module" -> ModuleID.of(tail)?.let { listOf(Screen.Module(it)) } ?: emptyList()
            "adaptive" -> listOf(Screen.Adaptive(tail))
            "notifications" -> listOf(Screen.Notifications(tail.ifEmpty { null }))
            else -> emptyList()
        }
    }

    private fun settingsPage(name: String): SettingsPage? = when (name) {
        "profile" -> SettingsPage.Profile
        "devices" -> SettingsPage.Devices
        "notifications" -> SettingsPage.Notifications
        "appearance" -> SettingsPage.Appearance
        "language" -> SettingsPage.Language
        "ownwing-id" -> SettingsPage.OwnWingID
        "about" -> SettingsPage.About
        "sync" -> SettingsPage.Sync
        "two-step" -> SettingsPage.TwoStep
        "app-passwords" -> SettingsPage.AppPasswords
        "agents" -> SettingsPage.Agents
        "storage" -> SettingsPage.Storage
        "people" -> SettingsPage.People
        "groups" -> SettingsPage.Groups
        "accounts" -> SettingsPage.Accounts
        "applications" -> SettingsPage.Applications
        "passcode" -> SettingsPage.Passcode
        "activity" -> SettingsPage.Activity
        "passkeys" -> SettingsPage.Passkeys
        "audit" -> SettingsPage.Audit(null)
        else -> name.removePrefix("app-").takeIf { name.startsWith("app-") }?.let { ModuleID.of(it) }?.let { SettingsPage.App(it) }
    }
}
