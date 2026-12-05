package app.ownwing.contacts

import app.ownwing.core.ApiClient
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.MediaType.Companion.toMediaType

/**
 * Contacts' API, the same one the web and the iPhone use (packages/contracts/contacts/README.md), the iPhone's
 * `ContactsAPI`. Sign-in is OwnWing ID: the app's token (aud "contacts") becomes a session, sent as
 * `Authorization: Bearer`. Every change sends `X-Contacts: 1` (the server's CSRF guard).
 */
class ContactsAPI(val client: ApiClient) {
    init {
        client.writeHeaders = mapOf("X-Contacts" to "1")
    }

    suspend fun signIn(ownwingToken: String): ConSession = io {
        val s: ConSession = client.send("POST", "/api/auth/phone", buildJsonObject { put("token", ownwingToken) })
        client.bearer = s.token
        s
    }

    suspend fun signOut() = io {
        runCatching { client.call("POST", "/api/logout") }
        client.bearer = null
    }

    // --- who, settings ---

    suspend fun me(): ConMe = io { client.get("/api/me") }
    suspend fun people(): List<ConPerson> = io { client.get<ConPeople>("/api/people").people }
    suspend fun settings(): ConSettings = io { client.get("/api/settings") }

    suspend fun saveSettings(sortBy: String? = null, displayOrder: String? = null): ConSettings = io {
        client.send("PUT", "/api/settings", buildJsonObject {
            if (sortBy != null) put("sortBy", sortBy)
            if (displayOrder != null) put("displayOrder", displayOrder)
        })
    }

    // --- books ---

    suspend fun books(): List<ConBook> = io { client.get<ConBooks>("/api/books").books }

    suspend fun createBook(name: String, color: String? = null, family: Boolean = false): ConBook = io {
        client.send("POST", "/api/books", buildJsonObject { put("name", name); put("family", family); if (color != null) put("color", color) })
    }

    suspend fun updateBook(id: String, name: String? = null, color: String? = null): ConBook = io {
        client.send("PATCH", "/api/books/${ConIDs.path(id)}", buildJsonObject { if (name != null) put("name", name); if (color != null) put("color", color) })
    }

    /** Deletes it (the owner), or leaves one shared with you. */
    suspend fun deleteBook(id: String) { io { client.call("DELETE", "/api/books/${ConIDs.path(id)}") } }

    /** Who it is shared with (the owner only): the whole list. */
    suspend fun setGrants(id: String, grants: List<ConGrant>): ConBook = io {
        client.send("PUT", "/api/books/${ConIDs.path(id)}/grants", buildJsonObject {
            put("grants", JsonArray(grants.map { g ->
                buildJsonObject { put("grantee", buildJsonObject { put("kind", g.grantee.kind); put("sub", g.grantee.sub) }); put("role", g.role) }
            }))
        })
    }

    /** Every contact you can see (or [book]'s), as vCards or Google-style CSV. */
    suspend fun exportAll(csv: Boolean, book: String? = null): ByteArray = io {
        val q = linkedMapOf("format" to if (csv) "csv" else "vcard")
        if (book != null) q["book"] = book
        client.bytes("/api/contacts/export", q, mapOf("Accept" to if (csv) "text/csv" else "text/vcard"))
    }

    /** One card. */
    suspend fun export(contact: String, csv: Boolean = false): ByteArray = io {
        client.bytes("/api/contacts/${ConIDs.path(contact)}/export", mapOf("format" to if (csv) "csv" else "vcard"), mapOf("Accept" to if (csv) "text/csv" else "text/vcard"))
    }

    /** A .vcf or a Google or Outlook .csv into a book (`format` auto finds out which). */
    suspend fun importFile(data: ByteArray, book: String, csv: Boolean, format: String = "auto"): ConImported = io {
        val type = if (csv) "text/csv" else "text/vcard"
        val req: Request = client.request("POST", "/api/books/${ConIDs.path(book)}/import", null, mapOf("format" to format), mapOf("Content-Type" to type))
            .newBuilder().method("POST", data.toRequestBody(type.toMediaType())).build()
        val text = app.ownwing.core.Http.execute(req).use { res ->
            val body = res.body?.string() ?: ""
            if (!res.isSuccessful) throw (if (res.code == 401) app.ownwing.core.ApiError.Unauthorized(app.ownwing.core.Http.message(body) ?: "") else app.ownwing.core.ApiError.Server(res.code, app.ownwing.core.Http.message(body) ?: res.code.toString()))
            body
        }
        ApiClient.decode<ConImported>(text)
    }

    // --- contacts ---

    /** Everything you can see; the filters are the server's, the phone mostly filters what it holds. */
    suspend fun contacts(book: String? = null, group: String? = null, favorites: Boolean = false, q: String? = null): List<ConContact> = io {
        val query = linkedMapOf<String, String>()
        if (book != null) query["book"] = book
        if (group != null) query["group"] = group
        if (favorites) query["favorites"] = "1"
        if (!q.isNullOrEmpty()) query["q"] = q
        client.get<ConContacts>("/api/contacts", query).contacts
    }

    suspend fun contact(id: String): ConContact = io { client.get("/api/contacts/${ConIDs.path(id)}") }

    suspend fun create(d: ConDraft): ConContact = io { client.send("POST", "/api/contacts", JsonObject(d.body())) }

    /** Saves a change; a new book moves the contact. */
    suspend fun update(c: ConContact, d: ConDraft): ConContact = io {
        val b = d.body().toMutableMap()
        if (c.etag.isNotEmpty()) b["etag"] = JsonPrimitive(c.etag)
        if (d.book == c.bookId) b.remove("book")
        client.send("PATCH", "/api/contacts/${ConIDs.path(c.id)}", JsonObject(b))
    }

    /** One field set or cleared (the favourite star, groups). */
    suspend fun patch(c: ConContact, fields: Map<String, JsonElement>): ConContact = io { client.send("PATCH", "/api/contacts/${ConIDs.path(c.id)}", JsonObject(fields)) }

    suspend fun delete(id: String) { io { client.call("DELETE", "/api/contacts/${ConIDs.path(id)}") } }

    /** A contact's picture (JPEG or PNG bytes); [ConContact.photoTag] changes with it. */
    suspend fun photo(c: ConContact): ByteArray = io { client.bytes("/api/contacts/${ConIDs.path(c.id)}/photo", mapOf("v" to c.photoTag)) }

    /** Sets the picture (up to 8 MB, JPEG or PNG). */
    suspend fun setPhoto(c: ConContact, image: ByteArray, type: String = "image/jpeg"): ConContact = io {
        val raw = client.raw("PUT", "/api/contacts/${ConIDs.path(c.id)}/photo", body = image.toRequestBody(type.toMediaType()))
        ApiClient.decode(String(raw.body))
    }

    suspend fun removePhoto(c: ConContact): ConContact = io { client.send("DELETE", "/api/contacts/${ConIDs.path(c.id)}/photo") }

    // --- Photos link ---

    /** Photos' people, when the install has Photos (`available` false otherwise). */
    suspend fun photosPeople(): ConPhotosPeople = io { client.get("/api/photos/people") }

    /** A face crop from Photos (JPEG). */
    suspend fun photosFace(face: Int): ByteArray = io { client.bytes("/api/photos/faces/$face") }

    /** Links a Photos person (their face becomes the photo when [usePhoto]; an unnamed one takes the contact's name), or with null unlinks. */
    suspend fun linkPhotosPerson(c: ConContact, personId: Int?, usePhoto: Boolean = true): ConContact = io {
        client.send("POST", "/api/contacts/${ConIDs.path(c.id)}/photos-link", buildJsonObject {
            put("personId", personId?.let { JsonPrimitive(it) } ?: JsonNull)
            put("usePhoto", usePhoto)
        })
    }

    // --- groups ---

    suspend fun groups(): List<ConGroup> = io { client.get<ConGroups>("/api/groups").groups }
    suspend fun renameGroup(from: String, to: String) { io { client.call("POST", "/api/groups/rename", buildJsonObject { put("from", from); put("to", to) }) } }
    suspend fun deleteGroup(name: String) { io { client.call("POST", "/api/groups/delete", buildJsonObject { put("name", name) }) } }
    suspend fun setMembers(name: String, add: List<String> = emptyList(), remove: List<String> = emptyList()) { io {
        client.call("PUT", "/api/groups/members", buildJsonObject {
            put("name", name)
            put("add", JsonArray(add.map { JsonPrimitive(it) }))
            put("remove", JsonArray(remove.map { JsonPrimitive(it) }))
        })
    } }

    // --- duplicates ---

    suspend fun duplicates(): List<ConDupGroup> = io { client.get<ConDuplicates>("/api/duplicates").groups }

    /** The fields of all, into [keep] (default: the first); the others are deleted. */
    suspend fun merge(ids: List<String>, keep: String? = null): ConContact = io {
        client.send("POST", "/api/duplicates/merge", buildJsonObject {
            put("ids", JsonArray(ids.map { JsonPrimitive(it) }))
            if (keep != null) put("keep", keep)
        })
    }

    suspend fun search(q: String, limit: Int = 30): ConSearch = io { client.get("/api/search", mapOf("q" to q, "limit" to limit.toString())) }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }

    @Suppress("unused")
    private val nul: JsonElement = JsonNull
}
