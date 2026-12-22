package app.ownwing.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// OwnWing's shapes as the phone reads them (packages/contracts/auth/, decoded by ContractTests).
// Lenient like the iPhone's: an unknown field is ignored, a missing optional one is null.

/** `GET /.well-known/openid-configuration`. */
@Serializable
data class OidcConfiguration(
    val issuer: String,
    @SerialName("token_endpoint") val tokenEndpoint: String,
    @SerialName("grant_types_supported") val grantTypesSupported: List<String> = emptyList(),
    @SerialName("code_challenge_methods_supported") val codeChallengeMethodsSupported: List<String> = emptyList(),
) {
    /** An OwnWing server offers the token exchange the app connects its apps with. */
    val isOwnWingID: Boolean get() = grantTypesSupported.contains(OwnWingID.EXCHANGE)
}

/** `POST /oauth/token`: tokens, or (token exchange) one module's five-minute OwnWing token. */
@Serializable
data class TokenResponse(
    @SerialName("access_token") val accessToken: String,
    @SerialName("token_type") val tokenType: String,
    @SerialName("expires_in") val expiresIn: Int,
    @SerialName("id_token") val idToken: String? = null,
    @SerialName("refresh_token") val refreshToken: String? = null,
    val scope: String? = null,
    @SerialName("issued_token_type") val issuedTokenType: String? = null,
)

/** RFC 6749 § 5.2. `invalid_grant` on a refresh: this device is signed out. */
@Serializable
data class OAuthError(
    val error: String,
    @SerialName("error_description") val errorDescription: String? = null,
) {
    val isSignedOut: Boolean get() = error == "invalid_grant"
}

/** OwnWing's `{ok, data, error, mfa}` envelope. */
@Serializable
data class Envelope<T>(val ok: Boolean = false, val data: T? = null, val error: String? = null, val mfa: String? = null)

/** One challenge of a sign-in flow (`POST /api/flows/<slug>`). */
@Serializable
data class FlowChallenge(
    val id: String,
    val flow: String = "",
    val stage: String,
    val passkey: Boolean? = null,
    val username: String? = null,
    val code: String? = null,
    val redirectUri: String? = null,
    val user: Person? = null,
    // step-up flow (packages/contracts/auth/stepup.json)
    val challenge: String? = null,
    val message: String? = null,
    val token: String? = null,
    val acr: String? = null,
    val audience: String? = null,
)

/** An OwnWing person: `sub` "owner" or `u_…`; `kind` admin, member, child or guest. */
@Serializable
data class Person(val sub: String, val username: String, val name: String, val kind: String = "member") {
    val isOwner: Boolean get() = sub == "owner"
}

/** An app this person may open, and what they may do in it (the account view). */
@Serializable
data class AppAccess(val id: String, val name: String, val detail: String = "", val url: String = "", val scopes: List<String> = emptyList(), val core: Boolean? = null)

/** One app in OwnWing's launcher (`GET /api/apps`): core and extensions, at their public address; `mark` the absolute address of a PNG of an extension's own icon (public), absent when it has none. */
@Serializable
data class AppEntry(val id: String, val name: String, val url: String, val icon: String? = null, val color: String? = null, val core: Boolean? = null, val ui: AdaptiveUi? = null, val mark: String? = null,
    /** What it speaks besides English, as BCP 47 tags; null: OwnWing doesn't know (packages/contracts/auth/README.md § Languages). */
    val languages: List<String>? = null) {
    /** OwnWing's own app (not an extension); an older server omits `core`, so the id decides. */
    val isCore: Boolean get() = core ?: isCoreApp(id)
}

/** An adaptive extension's screens (packages/contracts/ui/README.md): `entry`, the path of its first screen document on the app's `url`; `accessory`, the path of the small document drawn on every screen; `live` (revision 4), the path of its live document (§ 2.2: the ongoing notification, alerts, the focus sound). */
@Serializable
data class AdaptiveUi(val entry: String, val accessory: String? = null, val live: String? = null)

/** OwnWing's own apps: the launcher's "OwnWing apps" group (the rest are "More apps"). */
val CORE_APP_IDS = setOf("photos", "files", "notes", "calendar", "reminders", "contacts")
fun isCoreApp(id: String) = id in CORE_APP_IDS

@Serializable
data class AppList(val apps: List<AppEntry> = emptyList())

/** The OwnWing app signed in on a device (an iPhone, an iPad, an Android phone). */
@Serializable
data class Device(
    val id: String,
    val name: String,
    val kind: String? = null,
    val createdAt: Double = 0.0,
    val expiresAt: Double = 0.0,
    val lastUsedAt: Double? = null,
    val unlock: String? = null,
    val faceSignIn: Boolean? = null,
    val stepUp: Boolean? = null,
)

/** A browser signed in to OwnWing. */
@Serializable
data class Browser(
    val id: String,
    val device: String,
    val browser: String,
    val amr: String = "",
    val createdAt: Double = 0.0,
    val expiresAt: Double = 0.0,
    val lastUsedAt: Double? = null,
)

/** One passkey and the devices it has signed in on (an iCloud or Google passkey is one passkey on several devices). */
@Serializable
data class Passkey(
    val id: String,
    val name: String = "",
    val synced: Boolean = false,
    val createdAt: Double = 0.0,
    val lastUsedAt: Double? = null,
    val device: String? = null,
    val usedOn: List<PasskeyUse> = emptyList(),
)

@Serializable
data class PasskeyUse(val device: String = "", val lastUsedAt: Double? = null)

/** The device's view of OwnWing (`packages/contracts/auth/account.json`). */
@Serializable
data class Account(
    val deviceId: String,
    val devices: List<Device> = emptyList(),
    val passkeys: Int = 0,
    val browsers: List<Browser>? = null,
    val user: Person? = null,
    val apps: List<AppAccess>? = null,
    val admin: Boolean? = null,
    val mfa: Boolean? = null,
    val locale: String? = null,
    val passkeyList: List<Passkey> = emptyList(),
) {
    val thisDevice: Device? get() = devices.firstOrNull { it.id == deviceId }
    val others: List<Device> get() = devices.filter { it.id != deviceId }
}

/** `GET /api/prefs`: light or dark, and the language, for every app. */
@Serializable
data class Prefs(val theme: String? = null, val locale: String? = null)

/** What a device or browser is, in words. */
object DeviceKind {
    fun name(kind: String?): String = when (kind) {
        "iphone" -> "iPhone"
        "ipad" -> "iPad"
        "mac" -> "Mac"
        "android" -> "Android"
        "windows" -> t("android.core.windows_pc", "Windows PC")
        "linux" -> "Linux"
        "chromeos" -> t("android.core.chromebook", "Chromebook")
        else -> t("android.core.a_device", "a device")
    }
}
