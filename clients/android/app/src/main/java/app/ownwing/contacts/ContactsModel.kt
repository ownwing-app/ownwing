package app.ownwing.contacts

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

/** The list's filter: everyone, favourites, one book or one group. */
sealed interface ConFilter {
    data object All : ConFilter
    data object Favorites : ConFilter
    data class Book(val id: String) : ConFilter
    data class Group(val name: String) : ConFilter
}

/**
 * What Contacts' screens hold (the iPhone's `ContactsModel`): every contact you can see, the books,
 * the groups, the person's settings. The phone filters and searches what it holds. Kept in `AppModel`.
 */
class ContactsModel(val api: ContactsAPI) {
    var contacts by mutableStateOf<List<ConContact>>(emptyList())
    var books by mutableStateOf<List<ConBook>>(emptyList())
    var groups by mutableStateOf<List<ConGroup>>(emptyList())
    var people by mutableStateOf<List<ConPerson>>(emptyList())
    var settings by mutableStateOf(ConSettings())
    var filter by mutableStateOf<ConFilter>(ConFilter.All)
    var query by mutableStateOf("")
    var loaded by mutableStateOf(false)
    private val photos = HashMap<String, ByteArray?>()

    fun book(id: String): ConBook? = books.firstOrNull { it.id == id }
    fun defaultBook(): ConBook? = ConLayout.defaultBook(books)

    /** What the list shows: the filter, then the search. */
    val shown: List<ConContact>
        get() = contacts.filter { c ->
            when (val f = filter) {
                ConFilter.All -> true
                ConFilter.Favorites -> c.favorite
                is ConFilter.Book -> c.bookId == f.id
                is ConFilter.Group -> f.name in c.groups
            }
        }.filter { ConLayout.matches(it, query) }

    suspend fun loadAll() {
        coroutineScope {
            val c = async { api.contacts() }
            val b = async { api.books() }
            val g = async { runCatching { api.groups() }.getOrDefault(groups) }
            val s = async { runCatching { api.settings() }.getOrNull() }
            val p = async { runCatching { api.people() }.getOrDefault(people) }
            contacts = c.await(); books = b.await(); groups = g.await(); people = p.await()
            s.await()?.let { settings = it }
        }
        loaded = true
    }

    suspend fun photo(c: ConContact): ByteArray? {
        if (!c.hasPhoto) return null
        val key = c.id + "|" + c.photoTag
        if (photos.containsKey(key)) return photos[key]
        val bytes = runCatching { api.photo(c) }.getOrNull()
        photos[key] = bytes
        return bytes
    }

    suspend fun create(d: ConDraft): ConContact = api.create(d).also { loadAll() }
    suspend fun save(c: ConContact, d: ConDraft): ConContact = api.update(c, d).also { loadAll() }
    suspend fun delete(c: ConContact) { api.delete(c.id); loadAll() }
    suspend fun setFavorite(c: ConContact, on: Boolean) { api.patch(c, mapOf("favorite" to kotlinx.serialization.json.JsonPrimitive(on))); loadAll() }

    /** Whether the install has Photos (the link row shows only then). */
    var photosAvailable by mutableStateOf(false)
    suspend fun loadPhotosAvailable() { photosAvailable = runCatching { api.photosPeople().available }.getOrDefault(false) }

    suspend fun link(c: ConContact, personId: Int?, usePhoto: Boolean) { api.linkPhotosPerson(c, personId, usePhoto); loadAll() }
    suspend fun setPhoto(c: ConContact, jpeg: ByteArray) { api.setPhoto(c, jpeg); loadAll() }
    suspend fun removePhoto(c: ConContact) { api.removePhoto(c); loadAll() }

    suspend fun createBook(name: String, color: String, family: Boolean) { api.createBook(name, color, family); loadAll() }
    suspend fun updateBook(b: ConBook, name: String, color: String) { api.updateBook(b.id, name, color); loadAll() }
    suspend fun deleteBook(b: ConBook) { api.deleteBook(b.id); if ((filter as? ConFilter.Book)?.id == b.id) filter = ConFilter.All; loadAll() }
    suspend fun share(b: ConBook, grants: List<ConGrant>) { api.setGrants(b.id, grants); loadAll() }
    suspend fun renameGroup(from: String, to: String) { api.renameGroup(from, to); if ((filter as? ConFilter.Group)?.name == from) filter = ConFilter.Group(to); loadAll() }
    suspend fun deleteGroup(name: String) { api.deleteGroup(name); if ((filter as? ConFilter.Group)?.name == name) filter = ConFilter.All; loadAll() }
    suspend fun merge(ids: List<String>) { api.merge(ids); loadAll() }
    suspend fun saveSettings(sortBy: String, displayOrder: String) { settings = api.saveSettings(sortBy, displayOrder) }

    fun reset() {
        contacts = emptyList(); books = emptyList(); groups = emptyList(); people = emptyList(); settings = ConSettings()
        filter = ConFilter.All; query = ""; loaded = false; photos.clear(); photosAvailable = false
    }
}
