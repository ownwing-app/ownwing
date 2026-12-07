package app.ownwing.contacts

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** What the card editor holds: a new contact, or a copy of one being changed (the iPhone's `ConDraft`). */
data class ConDraft(
    val book: String,
    val kind: String = "person",
    val name: ConName = ConName(),
    val company: String = "",
    val department: String = "",
    val title: String = "",
    val phones: List<ConLabeled> = emptyList(),
    val emails: List<ConLabeled> = emptyList(),
    val addresses: List<ConAddress> = emptyList(),
    val urls: List<ConLabeled> = emptyList(),
    val social: List<ConLabeled> = emptyList(),
    val birthday: ConDate? = null,
    val dates: List<ConDated> = emptyList(),
    val relations: List<ConRelation> = emptyList(),
    val notes: String = "",
    val groups: List<String> = emptyList(),
    val favorite: Boolean = false,
) {
    /** The JSON the server takes. */
    fun body(): Map<String, JsonElement> {
        fun items(l: List<ConLabeled>) = JsonArray(l.filter { it.value.isNotBlank() }.map { JsonObject(mapOf("label" to JsonPrimitive(it.label), "value" to JsonPrimitive(it.value.trim()))) })
        return linkedMapOf(
            "kind" to JsonPrimitive(kind),
            "name" to JsonObject(mapOf(
                "prefix" to JsonPrimitive(name.prefix), "given" to JsonPrimitive(name.given), "middle" to JsonPrimitive(name.middle),
                "family" to JsonPrimitive(name.family), "suffix" to JsonPrimitive(name.suffix), "nickname" to JsonPrimitive(name.nickname),
                "phoneticGiven" to JsonPrimitive(name.phoneticGiven), "phoneticFamily" to JsonPrimitive(name.phoneticFamily),
            )),
            "company" to JsonPrimitive(company), "department" to JsonPrimitive(department), "title" to JsonPrimitive(title),
            "phones" to items(phones), "emails" to items(emails), "urls" to items(urls), "social" to items(social),
            "addresses" to JsonArray(addresses.filter { !it.isEmpty }.map { a ->
                JsonObject(mapOf(
                    "label" to JsonPrimitive(a.label), "street" to JsonPrimitive(a.street), "city" to JsonPrimitive(a.city),
                    "region" to JsonPrimitive(a.region), "postalCode" to JsonPrimitive(a.postalCode), "country" to JsonPrimitive(a.country),
                ))
            }),
            "dates" to JsonArray(dates.map { JsonObject(mapOf("label" to JsonPrimitive(it.label), "value" to JsonPrimitive(it.value))) }),
            "relations" to JsonArray(relations.filter { it.name.isNotBlank() }.map { JsonObject(mapOf("label" to JsonPrimitive(it.label), "name" to JsonPrimitive(it.name))) }),
            "notes" to JsonPrimitive(notes),
            "groups" to JsonArray(groups.map { JsonPrimitive(it) }),
            "favorite" to JsonPrimitive(favorite),
            "birthday" to (birthday?.let { JsonPrimitive(it.wire) } ?: JsonNull),
            "book" to JsonPrimitive(book),
        )
    }

    /** Something to save: a name, a company, a number or an email. */
    val valid: Boolean
        get() = (listOf(name.given, name.family, name.nickname, name.middle, company) + phones.map { it.value } + emails.map { it.value }).any { it.isNotBlank() }

    companion object {
        fun of(c: ConContact) = ConDraft(
            book = c.bookId, kind = if (c.kind == "company") "company" else "person", name = c.name, company = c.company,
            department = c.department, title = c.title, phones = c.phones, emails = c.emails, addresses = c.addresses, urls = c.urls,
            social = c.social, birthday = c.birthdayDate, dates = c.dates.filter { it.date != null }, relations = c.relations,
            notes = c.notes, groups = c.groups, favorite = c.favorite,
        )
    }
}
