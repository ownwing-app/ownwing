package app.ownwing.sync

import android.accounts.Account
import android.content.ContentProviderClient
import android.content.ContentProviderOperation
import android.content.ContentUris
import android.content.ContentValues
import android.net.Uri
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds.Email
import android.provider.ContactsContract.CommonDataKinds.Event
import android.provider.ContactsContract.CommonDataKinds.GroupMembership
import android.provider.ContactsContract.CommonDataKinds.Relation
import android.provider.ContactsContract.Groups
import android.provider.ContactsContract.CommonDataKinds.Nickname
import android.provider.ContactsContract.CommonDataKinds.Note
import android.provider.ContactsContract.CommonDataKinds.Organization
import android.provider.ContactsContract.CommonDataKinds.Phone
import android.provider.ContactsContract.CommonDataKinds.StructuredName
import android.provider.ContactsContract.CommonDataKinds.StructuredPostal
import android.provider.ContactsContract.CommonDataKinds.Website
import android.provider.ContactsContract.Data
import android.provider.ContactsContract.RawContacts
import app.ownwing.contacts.ConContact
import app.ownwing.contacts.ConLayout
import app.ownwing.contacts.ConName
import app.ownwing.contacts.ContactsAPI
import app.ownwing.core.ApiError

/**
 * Android's Contacts ↔ OwnWing's Contacts: one raw contact per card in the account (`source_id` = the
 * card's id, `sync1` = its etag), with the name, nickname, company, phones, emails, addresses,
 * websites, birthday, notes, groups (the account's own groups) and relations as data rows. Changes made in
 * Android's Contacts go up first (what Android doesn't carry, like social profiles or dates, stays as the server had it), then the cards that
 * changed on the server come down. Every address book you can see lands in the one account; a new
 * contact from Android goes to your first address book.
 */
class ContactsSync(private val account: Account, private val provider: ContentProviderClient, private val api: ContactsAPI) {
    private fun Uri.sync(): Uri = buildUpon()
        .appendQueryParameter(ContactsContract.CALLER_IS_SYNCADAPTER, "true")
        .appendQueryParameter(RawContacts.ACCOUNT_NAME, account.name)
        .appendQueryParameter(RawContacts.ACCOUNT_TYPE, account.type).build()

    /** The account's groups: title → row id, loaded at the start of a run (a title missing from Android is added when a card needs it). */
    private val groupIds = HashMap<String, Long>()

    private fun loadGroups() {
        groupIds.clear()
        provider.query(Groups.CONTENT_URI.sync(), arrayOf(Groups._ID, Groups.TITLE), "${Groups.ACCOUNT_NAME}=? AND ${Groups.ACCOUNT_TYPE}=? AND ${Groups.DELETED}=0", arrayOf(account.name, account.type), null)?.use { c ->
            while (c.moveToNext()) c.getString(1)?.let { groupIds[it] = c.getLong(0) }
        }
    }

    private fun groupId(title: String): Long? = groupIds[title] ?: provider.insert(Groups.CONTENT_URI.sync(), ContentValues().apply {
        put(Groups.ACCOUNT_NAME, account.name); put(Groups.ACCOUNT_TYPE, account.type); put(Groups.TITLE, title); put(Groups.GROUP_VISIBLE, 1); put(Groups.SOURCE_ID, title)
    })?.let { ContentUris.parseId(it) }?.also { groupIds[title] = it }

    suspend fun run() {
        loadGroups()
        val books = api.books()
        val book = ConLayout.defaultBook(books)
        push(book?.id)
        pull()
    }

    // --- Android → OwnWing ---

    private suspend fun push(defaultBook: String?) {
        data class Dirty(val id: Long, val sourceId: String?, val deleted: Boolean)
        val dirty = ArrayList<Dirty>()
        provider.query(RawContacts.CONTENT_URI.sync(), arrayOf(RawContacts._ID, RawContacts.SOURCE_ID, RawContacts.DELETED), "${RawContacts.ACCOUNT_NAME}=? AND ${RawContacts.ACCOUNT_TYPE}=? AND (${RawContacts.DIRTY}=1 OR ${RawContacts.DELETED}=1)", arrayOf(account.name, account.type), null)?.use { c ->
            while (c.moveToNext()) dirty += Dirty(c.getLong(0), c.getString(1), c.getInt(2) == 1)
        }
        for (d in dirty) {
            val uri = ContentUris.withAppendedId(RawContacts.CONTENT_URI, d.id).sync()
            try {
                if (d.deleted) {
                    if (d.sourceId != null) runCatching { api.delete(d.sourceId) }.onFailure { if (it !is ApiError.Server || it.status != 404) throw it }
                    provider.delete(uri, null, null)
                    continue
                }
                val base = d.sourceId?.let { runCatching { api.contact(it) }.getOrNull() }
                val book = base?.bookId ?: defaultBook ?: continue
                val draft = ContactMap.toDraft(readContact(d.id), book, base)
                val saved = if (base == null) api.create(draft) else api.update(base, draft)
                provider.update(uri, ContentValues().apply { put(RawContacts.SOURCE_ID, saved.id); put(RawContacts.SYNC1, saved.etag); put(RawContacts.DIRTY, 0) }, null, null)
            } catch (e: ApiError.Server) {
                // refused or changed meanwhile: the server's card comes down in the pull
                provider.update(uri, ContentValues().apply { put(RawContacts.SYNC1, ""); put(RawContacts.DIRTY, 0) }, null, null)
            }
        }
    }

    private fun readContact(rawId: Long): PlatformContact {
        var name = ConName(); var display = ""
        var company = ""; var department = ""; var title = ""; var notes = ""; var birthday: String? = null
        val groups = ArrayList<String>(); val relations = ArrayList<PlatformRelation>()
        val phones = ArrayList<PlatformField>(); val emails = ArrayList<PlatformField>(); val urls = ArrayList<PlatformField>(); val addresses = ArrayList<PlatformAddress>()
        provider.query(Data.CONTENT_URI.sync(), arrayOf(Data.MIMETYPE, Data.DATA1, Data.DATA2, Data.DATA3, Data.DATA4, Data.DATA5, Data.DATA6, Data.DATA7, Data.DATA8, Data.DATA9, Data.DATA10), "${Data.RAW_CONTACT_ID}=?", arrayOf(rawId.toString()), null)?.use { c ->
            fun s(i: Int) = c.getString(i) ?: ""
            while (c.moveToNext()) when (c.getString(0)) {
                StructuredName.CONTENT_ITEM_TYPE -> { display = s(1); name = name.copy(given = s(2), family = s(3), prefix = s(4), middle = s(5), suffix = s(6)) }
                Nickname.CONTENT_ITEM_TYPE -> name = name.copy(nickname = s(1))
                Phone.CONTENT_ITEM_TYPE -> phones += PlatformField(c.getInt(2), s(3), s(1))
                Email.CONTENT_ITEM_TYPE -> emails += PlatformField(c.getInt(2), s(3), s(1))
                Website.CONTENT_ITEM_TYPE -> urls += PlatformField(c.getInt(2), s(3), s(1))
                StructuredPostal.CONTENT_ITEM_TYPE -> addresses += PlatformAddress(c.getInt(2), s(3), s(4), s(7), s(8), s(9), s(10))
                Organization.CONTENT_ITEM_TYPE -> { company = s(1); title = s(4); department = s(5) }
                Note.CONTENT_ITEM_TYPE -> notes = s(1)
                Event.CONTENT_ITEM_TYPE -> if (c.getInt(2) == Event.TYPE_BIRTHDAY) birthday = s(1).takeIf { it.isNotBlank() }
                GroupMembership.CONTENT_ITEM_TYPE -> groupIds.entries.firstOrNull { it.value == c.getLong(1) }?.key?.let { groups += it }
                Relation.CONTENT_ITEM_TYPE -> relations += PlatformRelation(c.getInt(2), s(3), s(1))
            }
        }
        return PlatformContact(name, display, company, department, title, phones, emails, addresses, urls, notes, birthday, groups, relations)
    }

    // --- OwnWing → Android ---

    private suspend fun pull() {
        val server = api.contacts()
        val local = HashMap<String, Pair<Long, String?>>()
        provider.query(RawContacts.CONTENT_URI.sync(), arrayOf(RawContacts._ID, RawContacts.SOURCE_ID, RawContacts.SYNC1), "${RawContacts.ACCOUNT_NAME}=? AND ${RawContacts.ACCOUNT_TYPE}=? AND ${RawContacts.DELETED}=0 AND ${RawContacts.DIRTY}=0", arrayOf(account.name, account.type), null)?.use { c ->
            while (c.moveToNext()) c.getString(1)?.let { local[it] = c.getLong(0) to c.getString(2) }
        }
        for (card in server) {
            val have = local.remove(card.id)
            if (have != null && have.second == card.etag) continue
            write(card, have?.first)
        }
        for ((_, v) in local) provider.delete(ContentUris.withAppendedId(RawContacts.CONTENT_URI, v.first).sync(), null, null)
    }

    private fun write(card: ConContact, rawId: Long?) {
        val p = ContactMap.toPlatform(card)
        val ops = ArrayList<ContentProviderOperation>()
        val ref = if (rawId == null) 0 else -1
        if (rawId == null) {
            ops += ContentProviderOperation.newInsert(RawContacts.CONTENT_URI.sync())
                .withValue(RawContacts.ACCOUNT_NAME, account.name).withValue(RawContacts.ACCOUNT_TYPE, account.type)
                .withValue(RawContacts.SOURCE_ID, card.id).withValue(RawContacts.SYNC1, card.etag).build()
        } else {
            ops += ContentProviderOperation.newDelete(Data.CONTENT_URI.sync()).withSelection("${Data.RAW_CONTACT_ID}=?", arrayOf(rawId.toString())).build()
            ops += ContentProviderOperation.newUpdate(ContentUris.withAppendedId(RawContacts.CONTENT_URI, rawId).sync()).withValue(RawContacts.SYNC1, card.etag).build()
        }
        fun data(mime: String, fill: ContentProviderOperation.Builder.() -> Unit) {
            val b = ContentProviderOperation.newInsert(Data.CONTENT_URI.sync()).withValue(Data.MIMETYPE, mime)
            if (rawId == null) b.withValueBackReference(Data.RAW_CONTACT_ID, ref) else b.withValue(Data.RAW_CONTACT_ID, rawId)
            b.fill()
            ops += b.build()
        }
        data(StructuredName.CONTENT_ITEM_TYPE) {
            withValue(StructuredName.DISPLAY_NAME, p.displayName); withValue(StructuredName.GIVEN_NAME, p.name.given); withValue(StructuredName.FAMILY_NAME, p.name.family)
            withValue(StructuredName.PREFIX, p.name.prefix); withValue(StructuredName.MIDDLE_NAME, p.name.middle); withValue(StructuredName.SUFFIX, p.name.suffix)
        }
        if (p.name.nickname.isNotEmpty()) data(Nickname.CONTENT_ITEM_TYPE) { withValue(Nickname.NAME, p.name.nickname); withValue(Nickname.TYPE, Nickname.TYPE_DEFAULT) }
        if (p.company.isNotEmpty() || p.title.isNotEmpty() || p.department.isNotEmpty()) data(Organization.CONTENT_ITEM_TYPE) {
            withValue(Organization.COMPANY, p.company); withValue(Organization.TITLE, p.title); withValue(Organization.DEPARTMENT, p.department)
        }
        for (f in p.phones) data(Phone.CONTENT_ITEM_TYPE) { withValue(Phone.NUMBER, f.value); withValue(Phone.TYPE, f.type); if (f.type == 0) withValue(Phone.LABEL, f.label) }
        for (f in p.emails) data(Email.CONTENT_ITEM_TYPE) { withValue(Email.ADDRESS, f.value); withValue(Email.TYPE, f.type); if (f.type == 0) withValue(Email.LABEL, f.label) }
        for (f in p.urls) data(Website.CONTENT_ITEM_TYPE) { withValue(Website.URL, f.value); withValue(Website.TYPE, f.type); if (f.type == 0) withValue(Website.LABEL, f.label) }
        for (a in p.addresses) data(StructuredPostal.CONTENT_ITEM_TYPE) {
            withValue(StructuredPostal.STREET, a.street); withValue(StructuredPostal.CITY, a.city); withValue(StructuredPostal.REGION, a.region)
            withValue(StructuredPostal.POSTCODE, a.postalCode); withValue(StructuredPostal.COUNTRY, a.country); withValue(StructuredPostal.TYPE, a.type)
            if (a.type == 0) withValue(StructuredPostal.LABEL, a.label)
        }
        if (p.notes.isNotEmpty()) data(Note.CONTENT_ITEM_TYPE) { withValue(Note.NOTE, p.notes) }
        for (g in p.groups.orEmpty()) groupId(g)?.let { id -> data(GroupMembership.CONTENT_ITEM_TYPE) { withValue(GroupMembership.GROUP_ROW_ID, id) } }
        for (r in p.relations.orEmpty()) data(Relation.CONTENT_ITEM_TYPE) { withValue(Relation.NAME, r.name); withValue(Relation.TYPE, r.type); if (r.type == 0) withValue(Relation.LABEL, r.label) }
        p.birthday?.let { b -> data(Event.CONTENT_ITEM_TYPE) { withValue(Event.START_DATE, b); withValue(Event.TYPE, Event.TYPE_BIRTHDAY) } }
        provider.applyBatch(ops)
    }
}
