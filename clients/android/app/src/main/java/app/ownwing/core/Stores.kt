package app.ownwing.core

/** Secrets (the refresh token, each module's credential): the Android keystore on the phone, a map in tests. */
interface CredentialStore {
    fun load(key: String): String?
    fun save(key: String, value: String?)
}

/** Plain settings (addresses, the last username, the apps list): SharedPreferences on the phone. */
interface KeyValueStore {
    fun string(key: String): String?
    fun set(key: String, value: String?)
}

class MemoryStore : CredentialStore, KeyValueStore {
    private val m = java.util.concurrent.ConcurrentHashMap<String, String>()
    override fun load(key: String) = m[key]
    override fun save(key: String, value: String?) { if (value == null) m.remove(key) else m[key] = value }
    override fun string(key: String) = m[key]
    override fun set(key: String, value: String?) = save(key, value)
}
