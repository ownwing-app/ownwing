package app.ownwing.contacts

import kotlinx.serialization.Serializable
import java.net.URLEncoder
import java.text.Normalizer
import java.time.LocalDate

/*
 * What Contacts' server answers (packages/contracts/contacts/README.md, apps/contacts/server/src/api.rs), the
 * iPhone's ContactsCore/Models.swift. Decoding is lenient (OwnWingJson): a field a server leaves out
 * takes its empty value.
 */

@Serializable
data class ConPerson(val sub: String = "", val username: String = "", val name: String = "") {
    val display: String get() = name.ifEmpty { username }
}

@Serializable data class ConGrantee(val kind: String = "person", val sub: String = "") { val isFamily: Boolean get() = kind == "family" }
@Serializable data class ConGrant(val grantee: ConGrantee = ConGrantee(), val role: String = "viewer")

@Serializable
data class ConBook(
    val id: String,
    val owner: ConPerson = ConPerson(),
    val slug: String = "",
    val name: String = "",
    val color: String = "#8e8e93",
    val role: String = "viewer",
    val readonly: Boolean = false,
    val family: Boolean = false,
    val grants: List<ConGrant> = emptyList(),
    val ctag: String = "",
    val count: Int = 0,
) {
    val writable: Boolean get() = !readonly && (role == "owner" || role == "editor")
    val shareable: Boolean get() = role == "owner" && !family
}

@Serializable data class ConLabeled(val label: String = "", val value: String = "")

@Serializable
data class ConAddress(
    val label: String = "", val street: String = "", val city: String = "", val region: String = "",
    val postalCode: String = "", val country: String = "",
) {
    /** The lines a card shows: street, "city, region postal", country. */
    val lines: List<String>
        get() {
            val place = listOf(city, listOf(region, postalCode).filter { it.isNotEmpty() }.joinToString(" ")).filter { it.isNotEmpty() }.joinToString(", ")
            return listOf(street, place, country).filter { it.isNotEmpty() }
        }
    val isEmpty: Boolean get() = lines.isEmpty()
}

@Serializable data class ConRelation(val label: String = "", val name: String = "")

@Serializable
data class ConName(
    val prefix: String = "", val given: String = "", val middle: String = "", val family: String = "", val suffix: String = "",
    val nickname: String = "", val phoneticGiven: String = "", val phoneticFamily: String = "",
)

@Serializable data class ConPhotosPerson(val id: Int = 0, val name: String? = null)

/** A birthday or date on a card: `--MM-DD` (no year) or `YYYY-MM-DD`. */
data class ConDate(val month: Int, val day: Int, val year: Int? = null) {
    val wire: String get() = if (year == null) "--%02d-%02d".format(month, day) else "%04d-%02d-%02d".format(year, month, day)

    /** The year, a leap year when there's none (so 29 February reads). */
    fun localDate(): LocalDate = LocalDate.of(year ?: 2000, month, day)

    fun age(now: LocalDate = LocalDate.now()): Int? {
        val y = year ?: return null
        var a = now.year - y
        if ((now.monthValue to now.dayOfMonth) < (month to day)) a -= 1
        return if (a >= 0) a else null
    }

    companion object {
        private fun valid(m: Int, d: Int) = m in 1..12 && d in 1..31
        private operator fun Pair<Int, Int>.compareTo(o: Pair<Int, Int>) = if (first != o.first) first - o.first else second - o.second

        fun parse(wire: String): ConDate? {
            val s = wire.trim()
            if (s.startsWith("--")) {
                val p = s.drop(2).split('-')
                if (p.size != 2) return null
                val m = p[0].toIntOrNull() ?: return null
                val d = p[1].toIntOrNull() ?: return null
                return if (valid(m, d)) ConDate(m, d) else null
            }
            val p = s.split('-')
            if (p.size != 3) return null
            val y = p[0].toIntOrNull() ?: return null
            val m = p[1].toIntOrNull() ?: return null
            val d = p[2].toIntOrNull() ?: return null
            // iOS writes 1604 for "no year"
            return if (valid(m, d)) ConDate(m, d, if (y <= 1604) null else y) else null
        }
    }
}

@Serializable data class ConDated(val label: String = "", val value: String = "") { val date: ConDate? get() = ConDate.parse(value) }

@Serializable
data class ConContact(
    val id: String,
    val uid: String = "",
    val book: String = "",
    /** person, company */
    val kind: String = "person",
    val displayName: String = "",
    val name: ConName = ConName(),
    val company: String = "",
    val department: String = "",
    val title: String = "",
    val phones: List<ConLabeled> = emptyList(),
    val emails: List<ConLabeled> = emptyList(),
    val addresses: List<ConAddress> = emptyList(),
    val urls: List<ConLabeled> = emptyList(),
    val social: List<ConLabeled> = emptyList(),
    val birthday: String? = null,
    val dates: List<ConDated> = emptyList(),
    val relations: List<ConRelation> = emptyList(),
    val notes: String = "",
    val groups: List<String> = emptyList(),
    val favorite: Boolean = false,
    val hasPhoto: Boolean = false,
    val photoTag: String = "",
    val photosPerson: ConPhotosPerson? = null,
    val role: String = "viewer",
    val readonly: Boolean = false,
    val etag: String = "",
    val updated: Long = 0,
) {
    val bookId: String get() = book.ifEmpty { ConIDs.parent(id) }
    val writable: Boolean get() = !readonly && (role == "owner" || role == "editor")
    val birthdayDate: ConDate? get() = birthday?.let { ConDate.parse(it) }
    val isCompany: Boolean get() = kind == "company"

    /** A line under the name: job title and company, or a company's department. */
    val subtitle: String get() = if (isCompany) department else listOf(title, company).filter { it.isNotEmpty() }.joinToString(" · ")

    /** The name to show: the server's, else an email or a number. */
    val shownName: String get() = displayName.ifEmpty { emails.firstOrNull()?.value ?: phones.firstOrNull()?.value ?: "—" }

    val initials: String
        get() {
            if (!isCompany && name.given.isNotEmpty()) return (name.given.take(1) + name.family.take(1)).uppercase()
            val words = shownName.split(' ').filter { it.isNotEmpty() }
            var out = words.firstOrNull()?.take(1) ?: "?"
            if (words.size > 1) out += words.last().take(1)
            return out.uppercase()
        }
}

@Serializable data class ConSettings(val sortBy: String = "family", val displayOrder: String = "given")

@Serializable
data class ConMe(
    val person: ConMePerson = ConMePerson(),
    val scopes: List<String> = emptyList(),
    val app: String = "contacts",
    val theme: String = "system",
    val locale: String? = null,
    val dav: ConDav? = null,
    val settings: ConSettings = ConSettings(),
)
@Serializable data class ConMePerson(val sub: String = "", val username: String = "", val name: String = "", val scopes: List<String> = emptyList())
@Serializable data class ConDav(val url: String = "", val username: String = "")

@Serializable data class ConPeople(val people: List<ConPerson> = emptyList())
@Serializable data class ConBooks(val books: List<ConBook> = emptyList())
@Serializable data class ConContacts(val contacts: List<ConContact> = emptyList())
@Serializable data class ConGroup(val name: String, val count: Int = 0)
@Serializable data class ConGroups(val groups: List<ConGroup> = emptyList())
@Serializable data class ConDupGroup(val reason: String = "name", val contacts: List<ConContact> = emptyList()) {
    val id: String get() = contacts.joinToString("|") { it.id }
}
@Serializable data class ConDuplicates(val groups: List<ConDupGroup> = emptyList())
@Serializable data class ConSearchItem(val id: String, val title: String = "", val subtitle: String = "", val kind: String = "contact", val url: String = "")
@Serializable data class ConSearch(val app: String = "", val items: List<ConSearchItem> = emptyList())
@Serializable data class ConImported(val imported: Int = 0, val merged: Int = 0, val skipped: Int = 0)
@Serializable data class ConOK(val ok: Boolean? = null, val changed: Int? = null)
@Serializable data class ConSession(val token: String, val person: ConPerson? = null)

@Serializable
data class ConPhotosPersonRow(val id: Int, val name: String? = null, val count: Int = 0, val face: Int? = null)
@Serializable data class ConPhotosPeople(val available: Boolean = false, val people: List<ConPhotosPersonRow> = emptyList())

@Serializable data class ConBirthday(val uid: String = "", val name: String = "", val date: String = "")
@Serializable data class ConBirthdays(val birthdays: List<ConBirthday> = emptyList())

object ConIDs {
    fun path(id: String): String = id.split('/').joinToString("/") { URLEncoder.encode(it, "UTF-8").replace("+", "%20") }
    fun parent(id: String): String {
        val parts = id.split('/')
        return if (parts.size > 2) parts.dropLast(1).joinToString("/") else parts.firstOrNull() ?: ""
    }
}

/** The label choices a field offers (the web's and the iPhone's lists; a label outside them is a custom one). */
object ConLabels {
    val phone = listOf("mobile", "iphone", "home", "work", "main", "home-fax", "work-fax", "pager", "other")
    val email = listOf("home", "work", "other")
    val address = listOf("home", "work", "other")
    val url = listOf("homepage", "home", "work", "other")
    val date = listOf("anniversary", "other")
    val relation = listOf("spouse", "partner", "child", "parent", "mother", "father", "sibling", "brother", "sister", "friend", "assistant", "manager", "other")
    val social = listOf("mastodon", "x", "facebook", "instagram", "linkedin", "github", "other")
}

/** The list, its sections and its search, the web's (`contacts.ts`), the iPhone's `ConLayout`. */
object ConLayout {
    data class Section(val letter: String, val contacts: List<ConContact>)

    private fun fold(s: String): String = Normalizer.normalize(s, Normalizer.Form.NFD).replace(Regex("\\p{M}+"), "").lowercase()

    /** What the list sorts by: family name first, or given first; a company or a nameless card by its shown name. */
    fun sortKey(c: ConContact, by: String): String {
        val n = c.name
        val key = if (c.isCompany || (n.given.isEmpty() && n.family.isEmpty())) c.shownName
        else if (by == "family") listOf(n.family, n.given, n.middle).filter { it.isNotEmpty() }.joinToString(" ")
        else listOf(n.given, n.middle, n.family).filter { it.isNotEmpty() }.joinToString(" ")
        return fold(key)
    }

    fun letter(c: ConContact, by: String): String {
        val f = sortKey(c, by).firstOrNull() ?: return "#"
        return if (f.isLetter()) f.uppercaseChar().toString() else "#"
    }

    fun sorted(list: List<ConContact>, by: String): List<ConContact> =
        list.sortedWith(compareBy<ConContact>({ sortKey(it, by) }, { it.id }))

    /** A–Z sections, "#" last. */
    fun sections(list: List<ConContact>, by: String): List<Section> {
        val map = LinkedHashMap<String, MutableList<ConContact>>()
        for (c in sorted(list, by)) map.getOrPut(letter(c, by)) { ArrayList() } += c
        val letters = map.keys.filter { it != "#" } + map.keys.filter { it == "#" }
        return letters.map { Section(it, map.getValue(it)) }
    }

    /** Search as you type: every word must be in the name, company, notes, an email, a group, a web address or a number. */
    fun matches(c: ConContact, query: String): Boolean {
        val words = query.split(' ').map { fold(it) }.filter { it.isNotEmpty() }
        if (words.isEmpty()) return true
        val n = c.name
        val hay = fold((listOf(c.displayName, n.given, n.middle, n.family, n.nickname, c.company, c.department, c.title, c.notes) +
            c.emails.map { it.value } + c.groups + c.urls.map { it.value } + c.phones.map { it.value }).joinToString(" "))
        val digits = c.phones.joinToString(" ") { p -> p.value.filter { it.isDigit() } }
        return words.all { w -> hay.contains(w) || (w.all { it.isDigit() } && digits.contains(w)) }
    }

    /** The name as it shows: first name first or last name first (the person's setting). */
    fun displayed(c: ConContact, order: String): String {
        val n = c.name
        if (c.isCompany || (n.given.isEmpty() && n.family.isEmpty())) return c.shownName
        return if (order == "family") listOf(n.family, n.given).filter { it.isNotEmpty() }.joinToString(" ") else c.shownName
    }

    /** Mine, the family's, shared with me. */
    fun bookGroups(books: List<ConBook>): List<Triple<String, String, List<ConBook>>> = listOf(
        Triple("mine", "", books.filter { it.role == "owner" && !it.family }),
        Triple("family", "", books.filter { it.family }),
        Triple("shared", "", books.filter { it.role != "owner" && !it.family }),
    )

    /** Where a new contact goes by default: the first book of yours that can take it. */
    fun defaultBook(books: List<ConBook>): ConBook? =
        books.firstOrNull { it.role == "owner" && !it.family && it.writable } ?: books.firstOrNull { it.writable }

    data class Birthday(val contact: ConContact, val days: Int, val turning: Int?)

    /** Birthdays in the next [days] days, soonest first. 29 February in a common year is the 1st of March. */
    fun upcomingBirthdays(list: List<ConContact>, now: LocalDate = LocalDate.now(), days: Int = 30): List<Birthday> {
        val out = ArrayList<Birthday>()
        for (c in list) {
            val b = c.birthdayDate ?: continue
            for (y in listOf(now.year, now.year + 1)) {
                val d = if (b.month == 2 && b.day == 29 && !java.time.Year.isLeap(y.toLong())) LocalDate.of(y, 3, 1) else LocalDate.of(y, b.month, b.day)
                val n = java.time.temporal.ChronoUnit.DAYS.between(now, d).toInt()
                if (n >= 0) {
                    if (n <= days) out += Birthday(c, n, b.year?.let { y - it })
                    break
                }
            }
        }
        return out.sortedWith(compareBy({ it.days }, { it.contact.id }))
    }
}
