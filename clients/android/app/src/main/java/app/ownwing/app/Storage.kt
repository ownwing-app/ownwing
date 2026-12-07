package app.ownwing.app

import android.annotation.SuppressLint
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.ownwing.core.CredentialStore
import app.ownwing.core.KeyValueStore
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Plain settings in SharedPreferences (addresses, the last username, the apps list). */
class Prefs(context: Context) : KeyValueStore {
    private val p = context.getSharedPreferences("ownwing", Context.MODE_PRIVATE)
    override fun string(key: String): String? = p.getString(key, null)
    override fun set(key: String, value: String?) {
        p.edit().apply { if (value == null) remove(key) else putString(key, value) }.apply()
    }
}

/**
 * Secrets (the refresh token, each module's credential): AES-GCM under a key that lives in the
 * Android keystore and never leaves it; the ciphertext in app-private preferences, kept out of backups.
 */
class SecureStore(context: Context) : CredentialStore {
    private val p = context.getSharedPreferences("ownwing.secure", Context.MODE_PRIVATE)

    private val key: SecretKey by lazy {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.secretKey ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(
                KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build(),
            )
            generateKey()
        }
    }

    @Synchronized
    override fun load(key: String): String? {
        val stored = p.getString(key, null) ?: return null
        return try {
            val raw = Base64.decode(stored, Base64.NO_WRAP)
            val c = Cipher.getInstance(TRANSFORM)
            c.init(Cipher.DECRYPT_MODE, this.key, GCMParameterSpec(128, raw, 0, 12))
            String(c.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8)
        } catch (_: Exception) {
            // a key the keystore lost (a restore to another phone): the secret is gone, sign in again
            p.edit().remove(key).apply()
            null
        }
    }

    // commit, not apply: a rotated refresh token must be on disk before the old one is given up
    @SuppressLint("ApplySharedPref")
    @Synchronized
    override fun save(key: String, value: String?) {
        if (value == null) {
            p.edit().remove(key).commit()
            return
        }
        val c = Cipher.getInstance(TRANSFORM)
        c.init(Cipher.ENCRYPT_MODE, this.key)
        val out = c.iv + c.doFinal(value.toByteArray(Charsets.UTF_8))
        p.edit().putString(key, Base64.encodeToString(out, Base64.NO_WRAP)).commit()
    }

    private companion object {
        const val ALIAS = "ownwing.credentials"
        const val TRANSFORM = "AES/GCM/NoPadding"
    }
}
