package app.ownwing.security

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import app.ownwing.core.KeyValueStore
import kotlinx.coroutines.suspendCancellableCoroutine
import java.security.KeyStore
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/**
 * "Sign in with fingerprint", the iPhone's FaceSignIn: the OwnWing passcode kept encrypted under an
 * AES key in the Android keystore that unlocks only with a fingerprint or face (and dies when the
 * biometrics change, so the passcode is asked again). OwnWing ID checks the passcode (`verify`)
 * before it is kept. Each person on a shared phone keeps their own, under their username, so it
 * outlives signing out: signing in again needs it.
 */
class FaceSignIn(private val store: KeyValueStore) {
    private fun alias(user: String) = "ownwing.face.${user.lowercase()}"
    private fun blobKey(user: String) = "face.${user.lowercase()}"

    fun isOn(user: String): Boolean = user.isNotEmpty() && store.string(blobKey(user)) != null

    fun available(activity: FragmentActivity): Boolean =
        BiometricManager.from(activity).canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS

    fun clear(user: String) {
        store.set(blobKey(user), null)
        runCatching { KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.deleteEntry(alias(user)) }
    }

    private fun makeKey(user: String): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        ks.deleteEntry(alias(user))
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(
                KeyGenParameterSpec.Builder(alias(user), KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .setUserAuthenticationRequired(true)
                    .setInvalidatedByBiometricEnrollment(true)
                    .build(),
            )
            generateKey()
        }
    }

    /** Keeps [passcode] behind a fingerprint check now. Throws [BiometricCancelled] when the person backs out. */
    suspend fun save(activity: FragmentActivity, user: String, passcode: String, title: String, subtitle: String, cancel: String) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, makeKey(user)) }
        val done = unlock(activity, cipher, title, subtitle, cancel)
        val sealed = done.doFinal(passcode.toByteArray(Charsets.UTF_8))
        val enc = Base64.getEncoder()
        store.set(blobKey(user), enc.encodeToString(done.iv) + ":" + enc.encodeToString(sealed))
    }

    /** The kept passcode, after a fingerprint check. A changed set of fingerprints drops it and says so with [BiometricFailed]. */
    suspend fun read(activity: FragmentActivity, user: String, title: String, subtitle: String, cancel: String, changed: String): String {
        val (iv, sealed) = store.string(blobKey(user))?.split(":")?.takeIf { it.size == 2 }?.let { Base64.getDecoder().decode(it[0]) to Base64.getDecoder().decode(it[1]) }
            ?: throw BiometricFailed(changed)
        val key = runCatching { (KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.getKey(alias(user), null) as SecretKey) }.getOrNull()
        if (key == null) { clear(user); throw BiometricFailed(changed) }
        val cipher = try {
            Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv)) }
        } catch (e: KeyPermanentlyInvalidatedException) {
            clear(user)
            throw BiometricFailed(changed)
        }
        val done = unlock(activity, cipher, title, subtitle, cancel)
        return String(done.doFinal(sealed), Charsets.UTF_8)
    }

    private suspend fun unlock(activity: FragmentActivity, cipher: Cipher, title: String, subtitle: String, cancel: String): Cipher =
        suspendCancellableCoroutine { cont ->
            val prompt = BiometricPrompt(activity, ContextCompat.getMainExecutor(activity), object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    val c = result.cryptoObject?.cipher
                    if (c == null) cont.resumeWithException(BiometricFailed("no cipher")) else cont.resume(c)
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    val cancelled = errorCode == BiometricPrompt.ERROR_USER_CANCELED || errorCode == BiometricPrompt.ERROR_NEGATIVE_BUTTON || errorCode == BiometricPrompt.ERROR_CANCELED
                    if (cont.isActive) cont.resumeWithException(if (cancelled) BiometricCancelled() else BiometricFailed(errString.toString()))
                }
            })
            val info = BiometricPrompt.PromptInfo.Builder()
                .setTitle(title).setSubtitle(subtitle).setNegativeButtonText(cancel)
                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                .build()
            prompt.authenticate(info, BiometricPrompt.CryptoObject(cipher))
            cont.invokeOnCancellation { runCatching { prompt.cancelAuthentication() } }
        }
}
