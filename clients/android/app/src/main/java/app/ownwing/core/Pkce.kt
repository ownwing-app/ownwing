package app.ownwing.core

import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64

/** RFC 7636 with S256: a 43-character verifier and its challenge. */
class Pkce(val verifier: String = random()) {
    val challenge: String = challenge(verifier)

    companion object {
        private val rng = SecureRandom()
        fun base64url(b: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(b)
        fun random(): String = ByteArray(32).also { rng.nextBytes(it) }.let(::base64url)
        fun challenge(verifier: String): String = base64url(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.US_ASCII)))
    }
}
