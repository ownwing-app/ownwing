package app.ownwing.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.ownwing.core.CredentialStore
import app.ownwing.core.KeyValueStore
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

/** Someone signed in on this phone (kept so a shared phone can switch between people). */
@Serializable
data class SavedAccount(val username: String, val name: String, val sub: String = "")

/**
 * Several people on one phone (the iPhone's `AccountSwitcher`): the active account's tokens and
 * cached answers live under their usual keys; every other account's are parked under
 * `acct.<username>.<key>` in the same keystore-encrypted store, and swapped in when someone
 * switches. Each account also has its own step-up key (`StepUpKey`, by username).
 */
class Accounts(private val prefs: KeyValueStore, private val secrets: CredentialStore) {
    var list by mutableStateOf(load())
        private set

    private fun load(): List<SavedAccount> =
        prefs.string(LIST)?.let { runCatching { OwnWingJson.decodeFromString(ListSerializer(SavedAccount.serializer()), it) }.getOrNull() } ?: emptyList()

    private fun save(l: List<SavedAccount>) {
        list = l
        prefs.set(LIST, OwnWingJson.encodeToString(ListSerializer(SavedAccount.serializer()), l))
    }

    fun remember(a: SavedAccount) = save(list.filterNot { it.username == a.username } + a)
    fun forget(username: String) {
        save(list.filterNot { it.username == username })
        for (k in secretKeys()) secrets.save(park(username, k), null)
        for (k in plainKeys()) prefs.set(park(username, k), null)
    }

    private fun secretKeys() = listOf(OwnWingID.CREDENTIAL) + ModuleID.entries.map { AppModel.credKey(it) }
    private fun plainKeys() = listOf(AppModel.PERSON, AppModel.DIRECTORY, Language.KEY)
    private fun park(username: String, key: String) = parkKey(username, key)

    /** The active account's keys move to its parking place and the active ones are cleared. */
    fun park(username: String) {
        for (k in secretKeys()) { secrets.save(park(username, k), secrets.load(k)); secrets.save(k, null) }
        for (k in plainKeys()) { prefs.set(park(username, k), prefs.string(k)); prefs.set(k, null) }
    }

    /** [username]'s parked keys become the active ones (the active ones must have been parked). */
    fun restore(username: String) {
        for (k in secretKeys()) { secrets.save(k, secrets.load(park(username, k))); secrets.save(park(username, k), null) }
        for (k in plainKeys()) { prefs.set(k, prefs.string(park(username, k))); prefs.set(park(username, k), null) }
    }

    companion object {
        const val LIST = "accounts.list"

        /** Where a person put away [key] while someone else is active. */
        fun parkKey(username: String, key: String) = "acct.$username.$key"
    }
}
