package app.ownwing.sync

import android.accounts.AbstractAccountAuthenticator
import android.accounts.Account
import android.accounts.AccountAuthenticatorResponse
import android.accounts.AccountManager
import android.app.Service
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.IBinder
import android.provider.CalendarContract
import android.provider.ContactsContract
import app.ownwing.R
import app.ownwing.app.MainActivity
import app.ownwing.core.OwnWingID

/**
 * Android's own Calendar, Contacts and Tasks synced with OwnWing: the app registers an account
 * type, adds one account for this person, and three sync adapters (one per Android app's provider)
 * keep it two ways with Calendar's, Contacts' and Reminders' JSON APIs, signed in with the
 * person's own OwnWing token (no app password on the phone). Settings › Sync with Android apps turns
 * it on and off.
 */
object SyncAccount {
    /** OpenTasks' provider (https://github.com/dmfs/opentasks); Reminders reach Android's tasks only through it. */
    const val TASKS_AUTHORITY = "org.dmfs.tasks"
    val authorities = listOf(CalendarContract.AUTHORITY, ContactsContract.AUTHORITY, TASKS_AUTHORITY)

    fun type(context: Context): String = context.getString(R.string.sync_account_type)

    /** Every person's account on this phone (one each: `<username>@<host>`). */
    fun accounts(context: Context): List<Account> = AccountManager.get(context).getAccountsByType(type(context)).toList()

    /** [username]'s account, if they turned the sync on. */
    fun account(context: Context, username: String): Account? = accounts(context).firstOrNull { SyncRules.username(it.name) == username }

    /** Is a provider for [authority] on this phone (Calendar and Contacts always; Tasks when OpenTasks is installed). */
    fun available(context: Context, authority: String): Boolean = context.packageManager.resolveContentProvider(authority, 0) != null

    /** Adds the account (named for the person and their server) and turns on each sync that has a provider. */
    fun enable(context: Context, username: String, host: String): Account {
        val am = AccountManager.get(context)
        val acc = account(context, username) ?: Account(SyncRules.accountName(username, host), type(context)).also { am.addAccountExplicitly(it, null, null) }
        for (a in authorities) {
            if (!available(context, a)) continue
            ContentResolver.setIsSyncable(acc, a, 1)
            ContentResolver.setSyncAutomatically(acc, a, true)
            ContentResolver.addPeriodicSync(acc, a, Bundle.EMPTY, 60L * 60)
            ContentResolver.requestSync(acc, a, Bundle().apply { putBoolean(ContentResolver.SYNC_EXTRAS_MANUAL, true); putBoolean(ContentResolver.SYNC_EXTRAS_EXPEDITED, true) })
        }
        return acc
    }

    /** Takes [username]'s account off the phone: Android removes the calendars, contacts and tasks it brought. */
    fun disable(context: Context, username: String) {
        val acc = account(context, username) ?: return
        AccountManager.get(context).removeAccountExplicitly(acc)
    }

    /** Every account that is turned on syncs, each with its own stored session. */
    fun syncNow(context: Context) {
        for (acc in accounts(context)) for (a in authorities) if (available(context, a)) ContentResolver.requestSync(acc, a, Bundle().apply { putBoolean(ContentResolver.SYNC_EXTRAS_MANUAL, true); putBoolean(ContentResolver.SYNC_EXTRAS_EXPEDITED, true) })
    }
}

/** The account type's authenticator: accounts are added from OwnWing's Settings (the sign-in is OwnWing ID's), never typed into Android's. */
class OwnWingAuthenticator(private val context: Context) : AbstractAccountAuthenticator(context) {
    override fun addAccount(response: AccountAuthenticatorResponse?, accountType: String?, authTokenType: String?, requiredFeatures: Array<out String>?, options: Bundle?): Bundle =
        Bundle().apply { putParcelable(AccountManager.KEY_INTENT, Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }

    override fun editProperties(response: AccountAuthenticatorResponse?, accountType: String?): Bundle = Bundle()
    override fun confirmCredentials(response: AccountAuthenticatorResponse?, account: Account?, options: Bundle?): Bundle? = null
    override fun getAuthToken(response: AccountAuthenticatorResponse?, account: Account?, authTokenType: String?, options: Bundle?): Bundle =
        Bundle().apply { putInt(AccountManager.KEY_ERROR_CODE, AccountManager.ERROR_CODE_UNSUPPORTED_OPERATION); putString(AccountManager.KEY_ERROR_MESSAGE, "OwnWing signs in through OwnWing ID.") }
    override fun getAuthTokenLabel(authTokenType: String?): String? = null
    override fun updateCredentials(response: AccountAuthenticatorResponse?, account: Account?, authTokenType: String?, options: Bundle?): Bundle? = null
    override fun hasFeatures(response: AccountAuthenticatorResponse?, account: Account?, features: Array<out String>?): Bundle = Bundle().apply { putBoolean(AccountManager.KEY_BOOLEAN_RESULT, false) }
}

class AuthenticatorService : Service() {
    private val authenticator by lazy { OwnWingAuthenticator(this) }
    override fun onBind(intent: Intent?): IBinder? = authenticator.iBinder
}
