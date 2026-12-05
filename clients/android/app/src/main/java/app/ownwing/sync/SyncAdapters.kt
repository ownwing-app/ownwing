package app.ownwing.sync

import android.accounts.Account
import android.app.Service
import android.content.AbstractThreadedSyncAdapter
import android.content.ContentProviderClient
import android.content.Context
import android.content.Intent
import android.content.SyncResult
import android.os.Bundle
import android.os.IBinder
import android.provider.CalendarContract
import android.provider.ContactsContract
import android.util.Log
import app.ownwing.app.Accounts
import app.ownwing.app.AppModel
import app.ownwing.app.Prefs
import app.ownwing.app.SecureStore
import app.ownwing.calendar.CalendarAPI
import app.ownwing.contacts.ContactsAPI
import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import app.ownwing.core.Person
import app.ownwing.core.ServerSettings
import app.ownwing.reminders.RemindersAPI
import kotlinx.coroutines.runBlocking

/**
 * Where the sync gets its OwnWing ID session, per account: the app's own while it runs for the person
 * who is active (one refresh at a time), else one built on that person's own stored session (parked
 * under `acct.<username>.…` while someone else uses the phone, or in the usual place).
 */
object SessionHolder {
    @Volatile var current: OwnWingID? = null

    /** The session for [account], or null when that person is signed out of this phone. */
    fun open(context: Context, account: Account): Pair<OwnWingID, ServerSettings>? {
        val servers = ServerSettings(Prefs(context))
        val base = servers.ownwingID ?: return null
        val prefs = Prefs(context)
        val secrets = SecureStore(context)
        val active = prefs.string(AppModel.PERSON)?.let { runCatching { OwnWingJson.decodeFromString<Person>(it) }.getOrNull() }?.username
        val who = SyncRules.username(account.name)
        val id = when {
            active == who -> current ?: OwnWingID(base, secrets)
            secrets.load(Accounts.parkKey(who, OwnWingID.CREDENTIAL)) != null -> parked(base, secrets, who)
            else -> return null
        }
        return id to servers
    }

    private val parkedSessions = HashMap<String, OwnWingID>()

    @Synchronized private fun parked(base: okhttp3.HttpUrl, secrets: SecureStore, who: String): OwnWingID =
        parkedSessions.getOrPut(who) { OwnWingID(base, ParkedStore(secrets, who)) }.also { it.baseUrl = base }
}

/** One sync adapter: [run] is the module's part; a sign-out or a server that isn't there ends the run quietly. */
abstract class PimSyncAdapter(context: Context, private val tag: String) : AbstractThreadedSyncAdapter(context, true) {
    abstract fun run(context: Context, account: Account, provider: ContentProviderClient, session: OwnWingID, servers: ServerSettings)

    override fun onPerformSync(account: Account, extras: Bundle?, authority: String?, provider: ContentProviderClient, syncResult: SyncResult) {
        // several people on one phone: each account syncs with its own person's stored session
        val (id, servers) = SessionHolder.open(context, account) ?: run { syncResult.stats.numAuthExceptions++; return }
        if (!id.isSignedIn) { syncResult.stats.numAuthExceptions++; return }
        try {
            run(context, account, provider, id, servers)
        } catch (e: ApiError.Unauthorized) {
            syncResult.stats.numAuthExceptions++
        } catch (e: ApiError.Transport) {
            syncResult.stats.numIoExceptions++
        } catch (e: Exception) {
            Log.w(tag, "sync failed", e)
            syncResult.stats.numParseExceptions++
        }
    }

    /** A module's session: its OwnWing token traded at its own `/api/auth/phone`. */
    protected fun <T> signIn(id: OwnWingID, servers: ServerSettings, m: ModuleID, build: (ApiClient) -> T, enter: suspend (T, String) -> Unit): T {
        val url = servers.url(m) ?: throw ApiError.Server(0, "not set up")
        val api = build(ApiClient(url))
        runBlocking { enter(api, id.token(m.id)) }
        return api
    }
}

class CalendarSyncAdapter(context: Context) : PimSyncAdapter(context, "OwnWingCalendarSync") {
    override fun run(context: Context, account: Account, provider: ContentProviderClient, session: OwnWingID, servers: ServerSettings) {
        val api = signIn(session, servers, ModuleID.CALENDAR, { CalendarAPI(it) }) { a, token -> a.signIn(token) }
        runBlocking { CalendarSync(account, provider, api).run() }
    }
}

class ContactsSyncAdapter(context: Context) : PimSyncAdapter(context, "OwnWingContactsSync") {
    override fun run(context: Context, account: Account, provider: ContentProviderClient, session: OwnWingID, servers: ServerSettings) {
        val api = signIn(session, servers, ModuleID.CONTACTS, { ContactsAPI(it) }) { a, token -> a.signIn(token) }
        runBlocking { ContactsSync(account, provider, api).run() }
    }
}

class TasksSyncAdapter(context: Context) : PimSyncAdapter(context, "OwnWingTasksSync") {
    override fun run(context: Context, account: Account, provider: ContentProviderClient, session: OwnWingID, servers: ServerSettings) {
        val api = signIn(session, servers, ModuleID.REMINDERS, { RemindersAPI(CalendarAPI(it)) }) { a, token -> a.calendar.signIn(token) }
        runBlocking { TasksSync(account, provider, api).run() }
    }
}

abstract class SyncServiceBase : Service() {
    protected abstract fun adapter(): AbstractThreadedSyncAdapter
    override fun onBind(intent: Intent?): IBinder? = adapter().syncAdapterBinder
}

class CalendarSyncService : SyncServiceBase() {
    private val a by lazy { CalendarSyncAdapter(applicationContext) }
    override fun adapter() = a
}

class ContactsSyncService : SyncServiceBase() {
    private val a by lazy { ContactsSyncAdapter(applicationContext) }
    override fun adapter() = a
}

class TasksSyncService : SyncServiceBase() {
    private val a by lazy { TasksSyncAdapter(applicationContext) }
    override fun adapter() = a
}

