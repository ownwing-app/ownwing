package app.ownwing.security

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import kotlinx.coroutines.suspendCancellableCoroutine
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/** The person turned the prompt away. */
class BiometricCancelled : Exception()

/** The phone's own refusal (too many tries, no sensor), in the phone's words. */
class BiometricFailed(message: String) : Exception(message)

/**
 * This phone's step-up key (packages/contracts/auth/README.md § Step-up), the Android twin of the iPhone's
 * Secure Enclave key: a P-256 key in the Android keystore that signs only after a fingerprint or face
 * check (`setUserAuthenticationRequired`, one prompt per signature) and dies when the biometrics
 * change (`setInvalidatedByBiometricEnrollment`). One key per account on this phone; its public half
 * is registered with OwnWing ID, which then accepts `signature(challenge)` as a "bio" step-up.
 */
class StepUpKey(private val context: Context) {
    private val store: KeyStore get() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun alias(account: String) = "ownwing.stepup.${account.lowercase()}"

    /** A fingerprint or face is enrolled and strong enough to unlock a keystore key. */
    fun canUseBiometrics(): Boolean =
        BiometricManager.from(context).canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS

    fun has(account: String): Boolean = runCatching { store.containsAlias(alias(account)) }.getOrDefault(false)

    /** Makes (or replaces) the account's key; its public half in X9.63 (04 ‖ x ‖ y), what OwnWing ID registers. */
    fun create(account: String): ByteArray {
        delete(account)
        val spec = KeyGenParameterSpec.Builder(alias(account), KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore").run { initialize(spec); generateKeyPair() }
        return publicKey(account)
    }

    fun publicKey(account: String): ByteArray {
        val pub = store.getCertificate(alias(account)).publicKey as ECPublicKey
        return x963(pub)
    }

    fun delete(account: String) {
        runCatching { store.deleteEntry(alias(account)) }
    }

    /** A signature ready to be unlocked by a [BiometricPrompt]; null when the key is gone or the biometrics changed (then the key is dropped). */
    fun signature(account: String): Signature? = try {
        val key = store.getKey(alias(account), null) as? PrivateKey ?: return null
        Signature.getInstance("SHA256withECDSA").apply { initSign(key) }
    } catch (_: KeyPermanentlyInvalidatedException) {
        delete(account)
        null
    } catch (_: Exception) {
        null
    }

    /**
     * Asks for the fingerprint or face, then signs [message] with the account's key: the DER ECDSA
     * signature OwnWing ID verifies. Throws [BiometricCancelled] when the person backs out.
     */
    suspend fun sign(activity: FragmentActivity, account: String, message: ByteArray, title: String, subtitle: String, cancel: String): ByteArray {
        val signature = signature(account) ?: throw BiometricFailed("no key")
        return suspendCancellableCoroutine { cont ->
            val prompt = BiometricPrompt(activity, ContextCompat.getMainExecutor(activity), object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    val s = result.cryptoObject?.signature
                    if (s == null) { cont.resumeWithException(BiometricFailed("no signature")); return }
                    try {
                        s.update(message)
                        cont.resume(s.sign())
                    } catch (e: Exception) {
                        cont.resumeWithException(BiometricFailed(e.message ?: "signing failed"))
                    }
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    val cancelled = errorCode == BiometricPrompt.ERROR_USER_CANCELED || errorCode == BiometricPrompt.ERROR_NEGATIVE_BUTTON || errorCode == BiometricPrompt.ERROR_CANCELED
                    if (cont.isActive) cont.resumeWithException(if (cancelled) BiometricCancelled() else BiometricFailed(errString.toString()))
                }
            })
            val info = BiometricPrompt.PromptInfo.Builder()
                .setTitle(title)
                .setSubtitle(subtitle)
                .setNegativeButtonText(cancel)
                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                .build()
            prompt.authenticate(info, BiometricPrompt.CryptoObject(signature))
            cont.invokeOnCancellation { runCatching { prompt.cancelAuthentication() } }
        }
    }

    companion object {
        /** Uncompressed EC point: 0x04 ‖ X ‖ Y, each coordinate 32 bytes (what the Secure Enclave's `x963Representation` is). */
        fun x963(pub: ECPublicKey): ByteArray {
            fun fixed(b: java.math.BigInteger): ByteArray {
                val raw = b.toByteArray().let { if (it.size > 32 && it[0] == 0.toByte()) it.copyOfRange(1, it.size) else it }
                return ByteArray(32 - raw.size) + raw
            }
            return byteArrayOf(4) + fixed(pub.w.affineX) + fixed(pub.w.affineY)
        }
    }
}
