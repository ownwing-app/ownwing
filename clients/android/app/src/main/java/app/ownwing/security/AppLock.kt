package app.ownwing.security

import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import app.ownwing.core.KeyValueStore
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

/**
 * The app lock (the iPhone's `Lock`): when on, OwnWing opens behind the phone's fingerprint or face,
 * the screen lock's PIN or pattern only when biometrics aren't usable. It locks again every time the
 * app leaves the screen. Nothing is sent anywhere: it only covers what's on this phone.
 */
class AppLock(private val prefs: KeyValueStore) {
    var enabled by mutableStateOf(prefs.string(KEY) == "1")
        private set
    var locked by mutableStateOf(enabled)
        private set

    fun turn(on: Boolean) {
        enabled = on
        prefs.set(KEY, if (on) "1" else null)
        locked = false
    }

    /** The app left the screen. */
    fun background() { if (enabled) locked = true }

    fun unlocked() { locked = false }

    companion object {
        const val KEY = "applock.enabled"
        private const val AUTH = BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL

        /** The phone has a fingerprint, a face or a screen lock to use. */
        fun available(activity: FragmentActivity): Boolean = BiometricManager.from(activity).canAuthenticate(AUTH) == BiometricManager.BIOMETRIC_SUCCESS

        /** The prompt; true when the person got through. */
        suspend fun authenticate(activity: FragmentActivity, title: String, subtitle: String): Boolean = suspendCancellableCoroutine { cont ->
            val prompt = BiometricPrompt(activity, ContextCompat.getMainExecutor(activity), object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) { if (cont.isActive) cont.resume(true) }
                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) { if (cont.isActive) cont.resume(false) }
            })
            val info = BiometricPrompt.PromptInfo.Builder().setTitle(title).setSubtitle(subtitle).setAllowedAuthenticators(AUTH).build()
            prompt.authenticate(info)
            cont.invokeOnCancellation { runCatching { prompt.cancelAuthentication() } }
        }
    }
}
