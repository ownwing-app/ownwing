package app.ownwing.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

// The people manager's deeper half, the iPhone's OwnWingIDAccount / OwnWingIDActivity extensions: the
// apps and roles catalog, a sign-in link, removing someone for good, the audit log, the person's own
// activity and passcode, and Single sign-on (applications and protected sites).

// --- the catalog: what a person can be given ---

@Serializable
data class CatalogScope(val id: String, val label: String = "", val adminOnly: Boolean = false)

@Serializable
data class CatalogApp(
    val id: String,
    val name: String,
    val detail: String = "",
    val ready: Boolean = true,
    val scopes: List<CatalogScope> = emptyList(),
    /** The role a new account of each kind (admin, member, child, guest) gets. */
    val defaults: Map<String, String> = emptyMap(),
)

@Serializable
data class Role(val id: String, val app: String, val name: String = "", val scopes: List<String> = emptyList(), val builtin: Boolean = false)

@Serializable
data class Catalog(val apps: List<CatalogApp> = emptyList(), val roles: List<Role> = emptyList()) {
    fun roles(app: String) = roles.filter { it.app == app }
    fun appName(id: String) = apps.firstOrNull { it.id == id }?.name ?: id
    fun roleName(id: String) = OwnWingText.core(roles.firstOrNull { it.id == id }?.name ?: "?")
}

suspend fun OwnWingID.catalog(): Catalog = data(call("GET", "/api/admin/roles"))

/** A new one-time link for them to choose a passcode; [signOutEverywhere] also ends their sessions, [forgetTotp] turns their two-step codes off. */
suspend fun OwnWingID.newSignInLink(sub: String, signOutEverywhere: Boolean, forgetTotp: Boolean, stepUp: String?): PersonCreated =
    data(call("POST", "/api/admin/people/${sub.q()}/reset", buildJsonObject {
        put("signOutEverywhere", signOutEverywhere)
        put("forgetTotp", forgetTotp)
    }, stepUpHeader(stepUp)))

suspend fun OwnWingID.invite(username: String, name: String, kind: String, apps: Map<String, String>, stepUp: String?): PersonCreated =
    data(call("POST", "/api/admin/people", buildJsonObject {
        put("username", username); put("name", name); put("kind", kind)
        put("apps", JsonObject(apps.mapValues { JsonPrimitive(it.value) }))
    }, stepUpHeader(stepUp)))

// --- removing someone for good (packages/contracts/auth/erase.json) ---

@Serializable
data class EraseApp(val app: String, val name: String = "", val exported: Boolean = false, val erased: Boolean = false, val error: String? = null)

@Serializable
data class EraseJob(
    val sub: String = "",
    val username: String = "",
    /** exporting, erasing, done or failed */
    val state: String = "exporting",
    val archive: String = "",
    val apps: List<EraseApp> = emptyList(),
    val error: String? = null,
    val startedAt: Long = 0,
    val finishedAt: Long? = null,
) {
    val finished: Boolean get() = state == "done" || state == "failed"
}

/** Starts it; [confirm] is their username, typed. */
suspend fun OwnWingID.eraseStart(sub: String, confirm: String, stepUp: String?): EraseJob =
    data(call("POST", "/api/admin/people/${sub.q()}/erase", buildJsonObject { put("confirm", confirm) }, stepUpHeader(stepUp)))

suspend fun OwnWingID.eraseStatus(sub: String): EraseJob? = try {
    data<EraseJob>(call("GET", "/api/admin/people/${sub.q()}/erase"))
} catch (e: ApiError.Server) {
    if (e.status == 404) null else throw e
}

// --- audit and the person's own activity ---

@Serializable
data class AuditEvent(
    val at: Long = 0,
    val event: String = "",
    val actor: String? = null,
    val subject: String? = null,
    val ip: String? = null,
    val detail: Map<String, JsonElement> = emptyMap(),
) {
    val key: String get() = "$at-$event-${subject.orEmpty()}-${actor.orEmpty()}"
    fun text(name: String): String? = (detail[name] as? JsonPrimitive)?.contentOrNull
    fun flag(name: String): Boolean = (detail[name] as? JsonPrimitive)?.let { it.booleanOrNull ?: it.contentOrNull?.isNotEmpty() } == true
}

@Serializable
data class AuditList(val events: List<AuditEvent> = emptyList())

suspend fun OwnWingID.activity(limit: Int = 20): List<AuditEvent> = data<AuditList>(call("GET", "/api/account/activity?limit=$limit")).events

suspend fun OwnWingID.audit(sub: String? = null, before: Long? = null, limit: Int = 60): List<AuditEvent> {
    val q = buildList { add("limit=$limit"); sub?.let { add("sub=${it.q()}") }; before?.let { add("before=$it") } }
    return data<AuditList>(call("GET", "/api/admin/audit?${q.joinToString("&")}")).events
}

/** Change your passcode (not for a child account): the current one and the new one. */
suspend fun OwnWingID.changePasscode(current: String, new: String) {
    call("POST", "/api/account/passcode", buildJsonObject { put("current", current); put("passcode", new) })
}

/** Checks a passcode without changing anything (403 when wrong): what "Sign in with fingerprint" checks before it keeps one. */
suspend fun OwnWingID.verifyPasscode(passcode: String) {
    call("POST", "/api/account/verify", buildJsonObject { put("passcode", passcode) })
}

@Serializable
data class LocaleAnswer(val locale: String? = null)

/** The account's language for every app ("" = automatic). */
suspend fun OwnWingID.setLocale(tag: String) {
    call("PUT", "/api/prefs", buildJsonObject { put("locale", tag) })
}

enum class Tone { OK, OFF, ADMIN, PLAIN }

/** Words for what a core app's server says (shared with the web's `coreText` and the iPhone's `OwnWingID.coreText`). */
object OwnWingText {
    fun core(english: String): String = when (english) {
        "Photos and videos" -> t("android.core.text.photos_detail", "Photos and videos")
        "Your drive" -> t("android.core.text.files_detail", "Your drive")
        "Their own photo library and phone backup" -> t("android.core.text.photos_library", "Their own photo library and phone backup")
        "Delete photos for good" -> t("android.core.text.photos_purge", "Delete photos for good")
        "Make public links" -> t("android.core.text.links", "Make public links")
        "See albums shared with them" -> t("android.core.text.photos_shared", "See albums shared with them")
        "Their own drive" -> t("android.core.text.files_files", "Their own drive")
        "Share with family members" -> t("android.core.text.files_share", "Share with family members")
        "Make public links and file requests" -> t("android.core.text.files_links", "Make public links and file requests")
        "See what others share with them" -> t("android.core.text.files_shared", "See what others share with them")
        "Own library" -> t("android.core.text.role_photos_library", "Own library")
        "Child library" -> t("android.core.text.role_photos_child", "Child library")
        "Shared albums only" -> t("android.core.text.role_photos_shared", "Shared albums only")
        "Own drive" -> t("android.core.text.role_files_drive", "Own drive")
        "Child drive" -> t("android.core.text.role_files_child", "Child drive")
        "Shared files only" -> t("android.core.text.role_files_shared", "Shared files only")
        else -> english
    }

    fun you() = t("android.core.you", "You")

    private fun appName(id: String): String? =
        if (id == "ownwing-android" || id == "ownwing-ios") t("android.core.the_ownwing_app", "the OwnWing app") else ModuleID.of(id)?.title

    /** One audit line in words (the iPhone's `OwnWingID.describe`): [names] sub → name (the reader's own is [you]). */
    fun describe(e: AuditEvent, names: Map<String, String>, unknown: String? = null): Pair<String, Tone> {
        val someone = t("android.core.someone", "Someone")
        val unknownName = unknown ?: someone
        fun who(sub: String?) = sub?.let { names[it] ?: unknownName } ?: someone
        val me = you()
        val actor = who(e.actor)
        val subjectName = who(e.subject)
        val subjectIsYou = e.subject != null && subjectName == me
        val subject = if (subjectIsYou) t("android.core.you_object", "you") else subjectName
        val appId = e.text("app").orEmpty()
        val anApp = t("android.core.an_app", "an app")
        val app = appName(appId) ?: appId.ifEmpty { anApp }
        val kind = if (e.subject == null) "none" else if (subjectIsYou) "you" else "named"
        val vars = mapOf("actor" to actor, "actorYou" to if (actor == me) "yes" else "no", "subject" to subject, "subjectYou" to if (subjectIsYou) "yes" else "no", "app" to app, "kind" to kind)
        fun with(vararg extra: Pair<String, Any>) = vars + extra
        val host = e.text("host") ?: e.subject.orEmpty()
        val other = appName(e.subject.orEmpty()) ?: e.subject ?: anApp
        val anAccount = t("android.core.an_account", "an account")
        return when (e.event) {
            "signin.passcode" -> t("android.core.audit.signin_passcode", "{actor} signed in with a passcode", vars) to Tone.OK
            "signin.passkey" -> t("android.core.audit.signin_passkey", "{actor} signed in with a passkey", vars) to Tone.OK
            "signin.device" -> t("android.core.audit.signin_device", "{actor} signed in the OwnWing app on {device}", with("device" to (e.text("name") ?: t("android.core.a_phone", "a phone")))) to Tone.OK
            "signin.failed" -> when {
                e.subject != null -> t("android.core.audit.signin_failed_for", "A wrong {method, select, totp {code} other {passcode}} for {subjectYou, select, yes {your account} other {{subject}}}", with("method" to (e.text("method") ?: ""))) to Tone.OFF
                e.text("username") != null -> t("android.core.audit.signin_refused_user", "A sign-in was refused (@{username})", mapOf("username" to e.text("username")!!)) to Tone.OFF
                else -> t("android.core.audit.signin_refused", "A sign-in was refused") to Tone.OFF
            }
            "signin.paused" -> t("android.core.audit.signin_paused", "{kind, select, you {You tried to sign in while paused} named {{subject} tried to sign in while paused} other {A paused account tried to sign in while paused}}", vars) to Tone.OFF
            "app.signin" -> t("android.core.audit.app_signin", "{actor} opened {app}", vars) to Tone.PLAIN
            "app.denied" -> t("android.core.audit.app_denied", "{actor} was turned away from {app}", vars) to Tone.OFF
            "setup.owner" -> t("android.core.audit.setup_owner", "{actor} set up OwnWing", vars) to Tone.OK
            "setup.done" -> t("android.core.audit.setup_done", "{actor} chose a passcode from a setup link", vars) to Tone.OK
            "passkey.add" -> t("android.core.audit.passkey_add", "{actor} turned on a passkey", vars) to Tone.OK
            "passkey.remove" -> t("android.core.audit.passkey_remove", "{actor} removed a passkey", vars) to Tone.PLAIN
            "device.signout" -> t("android.core.audit.device_signout", "{actor} signed a device out", vars) to Tone.PLAIN
            "account.passcode" -> t("android.core.audit.account_passcode", "{actorYou, select, yes {{actor} changed your passcode} other {{actor} changed their passcode}}", vars) to Tone.PLAIN
            "admin.create" -> t("android.core.audit.admin_create", "{actor} invited {subject}", vars) to Tone.ADMIN
            "admin.edit" -> t("android.core.audit.admin_edit", "{subjectYou, select, yes {{actor} changed your account} other {{actor} changed {subject}''s account}}", vars) to Tone.ADMIN
            "admin.suspend" -> t("android.core.audit.admin_suspend", "{actor} paused {subject}", vars) to Tone.ADMIN
            "admin.resume" -> t("android.core.audit.admin_resume", "{actor} resumed {subject}", vars) to Tone.ADMIN
            "admin.reset" -> t("android.core.audit.admin_reset", "{actor} made a new sign-in link for {subject}{signOut, select, yes { and signed them out everywhere} other {}}{totp, select, yes { (two-step codes off)} other {}}",
                with("signOut" to if (e.flag("signOutEverywhere")) "yes" else "no", "totp" to if (e.flag("forgetTotp")) "yes" else "no")) to Tone.ADMIN
            "admin.remove" -> t("android.core.audit.admin_remove", "{actor} removed {username}", with("username" to (e.text("username") ?: anAccount))) to Tone.ADMIN
            "admin.erase" -> t("android.core.audit.admin_erase", "{actor} removed {username} and everything they had", with("username" to (e.text("username") ?: anAccount))) to Tone.ADMIN
            "admin.role" -> t("android.core.audit.admin_role", "{actor} saved the role {name}", with("name" to (e.text("name") ?: ""))) to Tone.ADMIN
            "admin.role.delete" -> t("android.core.audit.admin_role_delete", "{actor} deleted a role", vars) to Tone.ADMIN
            "cli.reset" -> t("android.core.audit.cli_reset", "A sign-in link for {subject} was made on your server", vars) to Tone.ADMIN
            "signin.locked" -> {
                val minutes = Math.ceil(((e.text("seconds")?.toDoubleOrNull() ?: 60.0) / 60)).toInt()
                val user = "@" + (e.text("username") ?: anAccount)
                t("android.core.audit.signin_locked", "{kind, select, you {Your account was locked for {minutes} min after wrong tries} named {{subject}''s account was locked for {minutes} min after wrong tries} other {{user} was locked for {minutes} min after wrong tries}}", with("minutes" to minutes, "user" to user)) to Tone.OFF
            }
            "signin.throttled" -> when {
                e.flag("locked") && e.text("username") != null -> t("android.core.audit.throttled_locked_user", "A sign-in to a locked account was refused (@{username})", mapOf("username" to e.text("username")!!)) to Tone.OFF
                e.flag("locked") -> t("android.core.audit.throttled_locked", "A sign-in to a locked account was refused") to Tone.OFF
                else -> t("android.core.audit.throttled", "Too many sign-in tries; slowed down") to Tone.OFF
            }
            "account.totp.on" -> t("android.core.audit.totp_on", "{actor} turned on two-step codes", vars) to Tone.OK
            "account.totp.off" -> t("android.core.audit.totp_off", "{actor} turned off two-step codes", vars) to Tone.PLAIN
            "token.reuse" -> t("android.core.audit.token_reuse", "{kind, select, you {A copied sign-in was caught for your account; that device was signed out} named {A copied sign-in was caught for {subject}; that device was signed out} other {A copied sign-in was caught; that device was signed out}}", vars) to Tone.OFF
            "token.upgrade" -> t("android.core.audit.token_upgrade", "{actor} traded a phone''s device token for refresh tokens", vars) to Tone.PLAIN
            "token.revoke" -> t("android.core.audit.token_revoke", "{actor} signed {client} out", with("client" to (appName(e.text("client").orEmpty()) ?: anApp))) to Tone.PLAIN
            "stepup" -> t("android.core.audit.stepup", "{method, select, bio {{actor} confirmed with a fingerprint on a phone} other {{actor} confirmed with a passcode on a phone}}", with("method" to (e.text("method") ?: ""))) to Tone.OK
            "stepup.failed" -> t("android.core.audit.stepup_failed", "{actorYou, select, yes {A fingerprint confirmation from your phone was refused} other {A fingerprint confirmation from {actor}''s phone was refused}}", vars) to Tone.OFF
            "device.stepup.key" -> t("android.core.audit.stepup_key", "{actor} set up fingerprint confirmation on a phone", vars) to Tone.PLAIN
            "site.signin" -> t("android.core.audit.site_signin", "{actor} opened the protected site {host}", with("host" to host)) to Tone.PLAIN
            "admin.app.create" -> t("android.core.audit.site_create", "{actor} protected the site {host}", with("host" to host)) to Tone.ADMIN
            "admin.app.delete" -> t("android.core.audit.site_delete", "{actor} removed the protected site {host}", with("host" to e.subject.orEmpty())) to Tone.ADMIN
            "consent.give" -> t("android.core.audit.consent", "{actor} allowed {app}", vars) to Tone.PLAIN
            "signout" -> t("android.core.audit.signout", "{actor} signed out", vars) to Tone.PLAIN
            "oauth.client.failed" -> t("android.core.audit.client_failed", "{client} sent a wrong client secret", mapOf("client" to (appName(e.subject.orEmpty()) ?: t("android.core.an_app_cap", "An app")))) to Tone.OFF
            "admin.group" -> t("android.core.audit.group_save", "{actor} saved the group {name}", with("name" to (e.text("name") ?: ""))) to Tone.ADMIN
            "admin.group.delete" -> t("android.core.audit.group_delete", "{actor} deleted a group", vars) to Tone.ADMIN
            "admin.app" -> t("android.core.audit.app_change", "{actor} changed {client}", with("client" to other)) to Tone.ADMIN
            "admin.app.secret" -> t("android.core.audit.app_secret", "{remove, select, yes {{actor} removed the client secret for {client}} other {{actor} made a new client secret for {client}}}", with("remove" to if (e.flag("remove")) "yes" else "no", "client" to other)) to Tone.ADMIN
            else -> e.event to Tone.PLAIN
        }
    }
}

// --- Single sign-on: applications and protected sites ---

@Serializable
data class AppScope(val id: String, val label: String = "")

@Serializable
data class AppAllow(val admins: Boolean = true, val groups: List<String> = emptyList(), val people: List<String> = emptyList())

/** An application that signs people in through OwnWing ID, or a protected site (`kind` "proxy"); `packages/contracts/auth/applications.json`. */
@Serializable
data class Application(
    val id: String,
    val name: String = "",
    /** web, native or proxy */
    val kind: String = "web",
    val redirectUris: List<String> = emptyList(),
    val postLogoutUris: List<String> = emptyList(),
    /** none (PKCE only) or secret */
    val clientAuth: String = "none",
    val hasSecret: Boolean = false,
    val idTokenSeconds: Int = 60,
    val accessTokenSeconds: Int = 600,
    val refreshIdleDays: Int = 0,
    val refreshMaxDays: Int = 0,
    /** implicit or explicit */
    val consent: String = "implicit",
    val multiUser: Boolean = false,
    val eventsUrl: String? = null,
    val sessionLogout: Boolean = false,
    val enabled: Boolean = true,
    val people: Int = 0,
    val host: String? = null,
    val allow: AppAllow? = null,
    val npmSnippet: String? = null,
    val updatedAt: Double? = null,
    val builtin: Boolean? = null,
    val scopes: List<AppScope>? = null,
)

@Serializable
data class ApplicationList(val apps: List<Application> = emptyList())

@Serializable
data class ApplicationOne(val app: Application)

/** A new client secret is shown once; [secret] is null after it was removed. */
@Serializable
data class ClientSecret(val app: Application, val secret: String? = null)

suspend fun OwnWingID.applications(): List<Application> = data<ApplicationList>(call("GET", "/api/admin/apps")).apps

/** Only the fields that changed, as the web's page sends them ([eventsUrl] empty clears it). */
suspend fun OwnWingID.editApplication(id: String, changes: JsonObject, stepUp: String?): Application =
    data<ApplicationOne>(call("PATCH", "/api/admin/apps/${id.q()}", changes, stepUpHeader(stepUp))).app

suspend fun OwnWingID.clientSecret(id: String, remove: Boolean, stepUp: String?): ClientSecret =
    data(call("POST", "/api/admin/apps/${id.q()}/secret", buildJsonObject { put("remove", remove) }, stepUpHeader(stepUp)))

suspend fun OwnWingID.protectSite(id: String, name: String, host: String, stepUp: String?): Application =
    data<ApplicationOne>(call("POST", "/api/admin/apps", buildJsonObject { put("id", id); put("name", name); put("host", host) }, stepUpHeader(stepUp))).app

suspend fun OwnWingID.removeSite(id: String, stepUp: String?) { call("DELETE", "/api/admin/apps/${id.q()}", null, stepUpHeader(stepUp)) }

/** The kind of the application in words. */
fun Application.kindWords(): String = when (kind) {
    "proxy" -> t("android.sso.kind.proxy", "Protected site")
    "native" -> t("android.sso.kind.native", "Phone app")
    else -> t("android.sso.kind.web", "Web app")
}

/** Seconds as the web's page says it: minutes, hours, days. */
fun lifetimeWords(seconds: Int): String = when {
    seconds <= 0 -> t("android.sso.lifetime.never", "Never expires")
    seconds % 86400 == 0 -> t("android.sso.lifetime.days", "{n, plural, one {# day} other {# days}}", mapOf("n" to seconds / 86400))
    seconds % 3600 == 0 -> t("android.sso.lifetime.hours", "{n, plural, one {# hour} other {# hours}}", mapOf("n" to seconds / 3600))
    seconds % 60 == 0 -> t("android.sso.lifetime.minutes", "{n, plural, one {# minute} other {# minutes}}", mapOf("n" to seconds / 60))
    else -> t("android.sso.lifetime.seconds", "{n, plural, one {# second} other {# seconds}}", mapOf("n" to seconds))
}


/** What an application's page lets someone edit; [changes] is only what differs from the saved application (the web's and the iPhone's `changes`). */
data class ApplicationDraft(
    val redirects: String, val logouts: String, val events: String,
    val idSeconds: Int, val accessMinutes: Int, val idle: Int, val max: Int,
    val consent: String, val enabled: Boolean, val multiUser: Boolean, val sessionLogout: Boolean,
) {
    fun changes(a: Application): JsonObject = buildJsonObject {
        if (lines(redirects) != a.redirectUris) put("redirectUris", JsonArray(lines(redirects).map { JsonPrimitive(it) }))
        if (lines(logouts) != a.postLogoutUris) put("postLogoutUris", JsonArray(lines(logouts).map { JsonPrimitive(it) }))
        val ev = events.trim()
        if (ev != (a.eventsUrl ?: "")) put("eventsUrl", if (ev.isEmpty()) JsonNull else JsonPrimitive(ev))
        if (idSeconds != a.idTokenSeconds) put("idTokenSeconds", idSeconds)
        if (accessMinutes * 60 != a.accessTokenSeconds) put("accessTokenSeconds", accessMinutes * 60)
        if (idle != a.refreshIdleDays) put("refreshIdleDays", idle)
        if (max != a.refreshMaxDays) put("refreshMaxDays", max)
        if (consent != a.consent) put("consent", consent)
        if (enabled != a.enabled) put("enabled", enabled)
        if (multiUser != a.multiUser) put("multiUser", multiUser)
        if (sessionLogout != a.sessionLogout) put("sessionLogout", sessionLogout)
    }

    companion object {
        fun lines(s: String): List<String> = s.lines().map { it.trim() }.filter { it.isNotEmpty() }

        fun from(a: Application) = ApplicationDraft(
            a.redirectUris.joinToString("\n"), a.postLogoutUris.joinToString("\n"), a.eventsUrl ?: "",
            a.idTokenSeconds, a.accessTokenSeconds / 60, a.refreshIdleDays, a.refreshMaxDays,
            a.consent, a.enabled, a.multiUser, a.sessionLogout,
        )
    }
}

/** A protected site's change: who may open it, and on or off. */
fun siteChanges(allow: AppAllow, enabled: Boolean): JsonObject = buildJsonObject {
    put("allow", buildJsonObject {
        put("admins", allow.admins)
        put("groups", JsonArray(allow.groups.map { JsonPrimitive(it) }))
        put("people", JsonArray(allow.people.map { JsonPrimitive(it) }))
    })
    put("enabled", enabled)
}

/** A site id from its name, as the web's form makes it: lowercase letters, digits and dashes. */
fun siteId(name: String): String = name.lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-').take(32)
