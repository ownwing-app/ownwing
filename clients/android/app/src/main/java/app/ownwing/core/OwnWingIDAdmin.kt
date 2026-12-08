package app.ownwing.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

// OwnWing's account and admin API as this device (packages/contracts/auth/README.md): app passwords,
// connected agents, two-step codes, storage, people and groups, the step-up flow. The iPhone's
// OwnWingIDAppPasswords, OwnWingIDAgents, OwnWingIDStepUp and AdminData.

@Serializable
data class AppPassword(
    val id: String,
    val name: String,
    val apps: Map<String, String> = emptyMap(),
    val createdAt: Long = 0,
    val lastUsedAt: Long? = null,
    val lastAddress: String? = null,
)

@Serializable
data class AppPasswordList(val passwords: List<AppPassword> = emptyList(), val apps: List<String> = emptyList(), val username: String = "")

/** The password itself is shown once, at creation. */
@Serializable
data class AppPasswordCreated(val password: String, val username: String = "", val appPassword: AppPassword)

@Serializable
data class Count(val count: Int = 0)

@Serializable
data class AgentAction(val at: Long = 0, val app: String? = null, val tool: String? = null, val targets: List<String> = emptyList(), val result: String? = null)

/** A coding agent connected to the person's apps (MCP): what each app lets it do is off (absent), "read" or "write". */
@Serializable
data class Agent(
    val id: String,
    val name: String,
    val host: String = "",
    val loopback: Boolean = false,
    /** it signs in through OwnWing's code page: it runs on another computer than the browser */
    val remote: Boolean = false,
    val clientUri: String? = null,
    val apps: Map<String, String> = emptyMap(),
    val admin: Boolean = false,
    val scopes: List<String> = emptyList(),
    val createdAt: Long = 0,
    val connectedAt: Long? = null,
    val lastUsedAt: Long? = null,
    val lastAction: AgentAction? = null,
)

@Serializable
data class AgentApp(val id: String, val name: String, val detail: String = "", val icon: String? = null, val color: String? = null)

@Serializable
data class AgentList(val agents: List<Agent> = emptyList(), val apps: List<AgentApp> = emptyList(), val canAdmin: Boolean = false)

@Serializable
data class AgentOne(val agent: Agent)

@Serializable
data class TotpBegin(val secret: String, val uri: String)

@Serializable
data class TotpState(val enabled: Boolean = false)

@Serializable
data class StorageApp(val app: String, val name: String, val bytes: Long = 0, val items: Int? = null)

/** What one person's data takes in each app (`packages/contracts/auth/storage.json`); `quotaBytes` is a soft limit. */
@Serializable
data class PersonStorage(
    val sub: String = "",
    val total: Long = 0,
    val quotaBytes: Long? = null,
    val over: Boolean = false,
    val apps: List<StorageApp> = emptyList(),
    val unavailable: List<String> = emptyList(),
)

@Serializable
data class SetupInfo(val purpose: String = "", val expiresAt: Long = 0)

/** A person as OwnWing's admin sees them (`packages/contracts/auth/people.json`). */
@Serializable
data class AdminPerson(
    val sub: String,
    val username: String,
    val name: String,
    val kind: String = "member",
    val status: String = "active",
    val apps: Map<String, String> = emptyMap(),
    val access: List<AppAccess> = emptyList(),
    val createdAt: Long = 0,
    val quotaBytes: Long? = null,
    val hasPasscode: Boolean = false,
    val passkeys: Int = 0,
    val devices: Int = 0,
    val owner: Boolean = false,
    val mfa: Boolean = false,
    val groups: List<String> = emptyList(),
    val setup: SetupInfo? = null,
)

@Serializable
data class PeopleList(val people: List<AdminPerson> = emptyList())

@Serializable
data class PersonCreated(val person: AdminPerson, val setupLink: String = "", val expiresAt: Long = 0)

@Serializable
data class AdminGroup(val id: String, val name: String, val apps: Map<String, String> = emptyMap(), val createdAt: Long = 0, val members: List<String> = emptyList())

@Serializable
data class GroupList(val groups: List<AdminGroup> = emptyList())

/** A step-up that needs the passcode (this phone has no key, or the person chose it). */
class StepUpNeedsPasscode : Exception(t("android.core.confirm_passcode", "Confirm with your OwnWing passcode."))

/** OwnWing wants the key attested (App Attest, an Apple-only proof): this phone can't, so the passcode does. */
class AttestationRequired : Exception(t("android.core.attest_required", "OwnWing only accepts a fingerprint or face key from an Apple device that can prove it. Use your passcode here."))

internal fun String.q() = java.net.URLEncoder.encode(this, "UTF-8")

// --- the person's own ---

suspend fun OwnWingID.appPasswords(): AppPasswordList = data(call("GET", "/api/account/app-passwords"))

suspend fun OwnWingID.createAppPassword(name: String, apps: Map<String, String>, stepUp: String?): AppPasswordCreated =
    data(call("POST", "/api/account/app-passwords", buildJsonObject {
        put("name", name)
        put("apps", JsonObject(apps.mapValues { JsonPrimitive(it.value) }))
    }, stepUpHeader(stepUp)))

suspend fun OwnWingID.revokeAppPassword(id: String, stepUp: String?): Int =
    data<Count>(call("DELETE", "/api/account/app-passwords", buildJsonObject { put("id", id) }, stepUpHeader(stepUp))).count

suspend fun OwnWingID.agents(): AgentList = data(call("GET", "/api/account/agents"))

suspend fun OwnWingID.editAgent(id: String, apps: Map<String, String>, admin: Boolean, stepUp: String?): Agent =
    data<AgentOne>(call("PATCH", "/api/account/agents/$id", buildJsonObject {
        put("apps", JsonObject(apps.mapValues { JsonPrimitive(it.value) }))
        put("admin", admin)
    }, stepUpHeader(stepUp))).agent

suspend fun OwnWingID.disconnectAgent(id: String, stepUp: String?) { call("DELETE", "/api/account/agents/$id", null, stepUpHeader(stepUp)) }

suspend fun OwnWingID.totpEnabled(): Boolean = data<TotpState>(call("GET", "/api/account/totp")).enabled
suspend fun OwnWingID.totpBegin(stepUp: String?): TotpBegin = data(call("POST", "/api/account/totp", null, stepUpHeader(stepUp)))
suspend fun OwnWingID.totpConfirm(code: String): Boolean = data<TotpState>(call("POST", "/api/account/totp/confirm", buildJsonObject { put("code", code) })).enabled
suspend fun OwnWingID.totpOff(stepUp: String?) { call("DELETE", "/api/account/totp", null, stepUpHeader(stepUp)) }

suspend fun OwnWingID.myStorage(): PersonStorage = data(call("GET", "/api/account/storage"))

// --- admin ---

suspend fun OwnWingID.adminPeople(): List<AdminPerson> = data<PeopleList>(call("GET", "/api/admin/people")).people
suspend fun OwnWingID.adminStorage(): List<PersonStorage> = data<StoragePeople>(call("GET", "/api/admin/storage")).people

@Serializable
data class StoragePeople(val people: List<PersonStorage> = emptyList())

suspend fun OwnWingID.addPerson(username: String, name: String, kind: String, stepUp: String?): PersonCreated =
    data(call("POST", "/api/admin/people", buildJsonObject { put("username", username); put("name", name); put("kind", kind) }, stepUpHeader(stepUp)))

suspend fun OwnWingID.editPerson(
    sub: String, name: String?, kind: String?, quotaBytes: Long?, clearQuota: Boolean, stepUp: String?,
    apps: Map<String, String>? = null, groups: List<String>? = null,
) {
    call("PATCH", "/api/admin/people/${sub.q()}", buildJsonObject {
        name?.let { put("name", it) }
        kind?.let { put("kind", it) }
        if (clearQuota) put("quotaBytes", JsonNull) else quotaBytes?.let { put("quotaBytes", it) }
        apps?.let { a -> put("apps", JsonObject(a.mapValues { JsonPrimitive(it.value) })) }
        groups?.let { g -> put("groups", JsonArray(g.map { JsonPrimitive(it) })) }
    }, stepUpHeader(stepUp))
}

suspend fun OwnWingID.setPersonPaused(sub: String, paused: Boolean, stepUp: String?) {
    call("POST", "/api/admin/people/${sub.q()}/${if (paused) "suspend" else "resume"}", null, stepUpHeader(stepUp))
}

suspend fun OwnWingID.adminGroups(): List<AdminGroup> = data<GroupList>(call("GET", "/api/admin/groups")).groups

suspend fun OwnWingID.saveGroup(id: String?, name: String, apps: Map<String, String>, members: List<String>, stepUp: String?) {
    val body = buildJsonObject {
        put("name", name)
        put("apps", JsonObject(apps.mapValues { JsonPrimitive(it.value) }))
        put("members", JsonArray(members.map { JsonPrimitive(it) }))
    }
    if (id == null) call("POST", "/api/admin/groups", body, stepUpHeader(stepUp)) else call("PUT", "/api/admin/groups/${id.q()}", body, stepUpHeader(stepUp))
}

suspend fun OwnWingID.deleteGroup(id: String, stepUp: String?) { call("DELETE", "/api/admin/groups/${id.q()}", null, stepUpHeader(stepUp)) }

// --- step-up (packages/contracts/auth/README.md § Step-up) ---

internal fun stepUpHeader(token: String?): Map<String, String> = if (token == null) emptyMap() else mapOf(STEP_UP_HEADER to token)

const val STEP_UP_HEADER = "X-OwnWing-Step-Up"
const val OWNWING_AUDIENCE = "ownwing-id"

private suspend fun OwnWingID.flowCall(path: String, body: JsonObject): FlowChallenge {
    val env = ApiClient.decode<Envelope<FlowChallenge>>(call("POST", path, body))
    return env.data ?: throw ApiError.Decoding(env.error ?: "no data")
}

/** RFC 4648 section 5 base64url, no padding. */
fun OwnWingID.base64url(bytes: ByteArray): String = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)

/** A 60-second step-up token for [audience]: [sign] signs OwnWing's challenge with this phone's key (after biometrics). [StepUpNeedsPasscode] when it has no key. */
suspend fun OwnWingID.stepUp(audience: String, sign: (suspend (ByteArray) -> ByteArray)?): String {
    val c = flowCall("/api/flows/stepup", buildJsonObject { put("audience", audience) })
    val message = c.message
    if (c.stage != "bio" || message == null || sign == null) throw StepUpNeedsPasscode()
    val signature = sign(message.toByteArray(Charsets.UTF_8))
    val done = flowCall("/api/flows/stepup", buildJsonObject { put("id", c.id); put("stage", "bio"); put("signature", base64url(signature)) })
    return done.token ?: throw ApiError.Decoding("no step-up token")
}

/** A step-up token with the passcode (and the two-step code when they have it: [OwnWingID.CodeRequired]). */
suspend fun OwnWingID.stepUp(audience: String, passcode: String, totp: String?): String {
    val c = flowCall("/api/flows/stepup", buildJsonObject { put("audience", audience); put("method", "passcode") })
    var next = flowCall("/api/flows/stepup", buildJsonObject { put("id", c.id); put("stage", "passcode"); put("passcode", passcode) })
    if (next.stage == "totp") {
        val code = totp?.filterNot { it.isWhitespace() }
        if (code.isNullOrEmpty()) throw OwnWingID.CodeRequired(t("android.core.enter_totp", "Enter the 6-digit code from your authenticator app."))
        next = flowCall("/api/flows/stepup", buildJsonObject { put("id", c.id); put("stage", "totp"); put("code", code) })
    }
    return next.token ?: throw ApiError.Decoding("no step-up token")
}

@Serializable
private data class AttestChallenge(val mode: String = "off", val challenge: String? = null)

/** Registers this phone's step-up public key (X9.63, base64url) with the passcode. Android has no App Attest: where OwnWing requires it, the passcode stays the way. */
suspend fun OwnWingID.enrollStepUpKey(publicKey: ByteArray, passcode: String, totp: String? = null) {
    val ch = ApiClient.decode<Envelope<AttestChallenge>>(call("POST", "/api/account/device-key/challenge", JsonObject(emptyMap()))).data
    if (ch?.mode == "required") throw AttestationRequired()
    val body = buildJsonObject {
        put("publicKey", base64url(publicKey))
        put("passcode", passcode)
        if (!totp.isNullOrEmpty()) put("totp", totp)
    }
    call("POST", "/api/account/device-key", body)
}

suspend fun OwnWingID.forgetStepUpKey() { call("DELETE", "/api/account/device-key") }
