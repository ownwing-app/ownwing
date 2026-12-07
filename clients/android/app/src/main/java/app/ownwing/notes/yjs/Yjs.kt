package app.ownwing.notes.yjs

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull

/*
 * A small Yjs (v1 update format) in Kotlin: enough of the CRDT to hold a note's document, apply what
 * the server and other people send over the live socket, and write the phone's own typing as updates.
 * The algorithm is Yjs' own (YATA): items with an origin and a right origin, integrated in an order
 * every client agrees on. Types are the ones the note's editor uses: XML fragment, element and text.
 * Contract: packages/contracts/notes/README.md § Live editing; vectors: packages/contracts/notes/yjs-vectors.json.
 */

class ID(val client: Long, val clock: Int) {
    override fun equals(other: Any?) = other is ID && other.client == client && other.clock == clock
    override fun hashCode() = client.hashCode() * 31 + clock
    override fun toString() = "$client:$clock"
}

/** What a [Item] holds: a run of text, a deleted run, a formatting mark, a nested type, values. */
sealed class Content {
    abstract val length: Int
    abstract val ref: Int
    abstract val countable: Boolean
    /** Cuts this content at [at], keeping the first part here; answers the second. */
    abstract fun splice(at: Int): Content
    abstract fun write(e: Encoder)

    class Str(var s: String) : Content() {
        override val length get() = s.length
        override val ref get() = 4
        override val countable get() = true
        override fun splice(at: Int): Content { val r = Str(s.substring(at)); s = s.substring(0, at); return r }
        override fun write(e: Encoder) = e.varString(s)
    }
    class Deleted(var len: Int) : Content() {
        override val length get() = len
        override val ref get() = 1
        override val countable get() = false
        override fun splice(at: Int): Content { val r = Deleted(len - at); len = at; return r }
        override fun write(e: Encoder) = e.varUint(len)
    }
    class Format(val key: String, val value: JsonElement) : Content() {
        override val length get() = 1
        override val ref get() = 6
        override val countable get() = false
        override fun splice(at: Int): Content = throw YjsException("a mark can't be split")
        override fun write(e: Encoder) { e.varString(key); e.varString(value.toString()) }
    }
    class Type(val type: YType) : Content() {
        override val length get() = 1
        override val ref get() = 7
        override val countable get() = true
        override fun splice(at: Int): Content = throw YjsException("a type can't be split")
        override fun write(e: Encoder) { e.varUint(type.typeRef); if (type.typeRef == YType.XML_ELEMENT || type.typeRef == YType.XML_HOOK) e.varString(type.nodeName ?: "") }
    }
    class Values(var list: List<Any?>) : Content() {
        override val length get() = list.size
        override val ref get() = 8
        override val countable get() = true
        override fun splice(at: Int): Content { val r = Values(list.drop(at)); list = list.take(at); return r }
        override fun write(e: Encoder) { e.varUint(list.size); list.forEach { e.any(it) } }
    }
    class Json(var list: List<String>) : Content() {
        override val length get() = list.size
        override val ref get() = 2
        override val countable get() = true
        override fun splice(at: Int): Content { val r = Json(list.drop(at)); list = list.take(at); return r }
        override fun write(e: Encoder) { e.varUint(list.size); list.forEach { e.varString(it) } }
    }
    class Embed(val json: String) : Content() {
        override val length get() = 1
        override val ref get() = 5
        override val countable get() = true
        override fun splice(at: Int): Content = throw YjsException("an embed can't be split")
        override fun write(e: Encoder) = e.varString(json)
    }
    class Binary(val data: ByteArray) : Content() {
        override val length get() = 1
        override val ref get() = 3
        override val countable get() = true
        override fun splice(at: Int): Content = throw YjsException("bytes can't be split")
        override fun write(e: Encoder) = e.varBytes(data)
    }
}

/** A Yjs type: the root fragment, an element (with its node name) or a text. */
class YType(val typeRef: Int, val nodeName: String? = null) {
    var item: Item? = null
    var rootKey: String? = null
    var start: Item? = null
    val map = HashMap<String, Item>()

    companion object {
        const val ARRAY = 0; const val MAP = 1; const val TEXT = 2; const val XML_ELEMENT = 3; const val XML_FRAGMENT = 4; const val XML_HOOK = 5; const val XML_TEXT = 6
    }

    /** The live (not deleted) items in order. */
    fun items(): List<Item> { val out = ArrayList<Item>(); var i = start; while (i != null) { if (!i.deleted) out.add(i); i = i.right }; return out }

    /** The nested types, in order. */
    fun children(): List<YType> = items().mapNotNull { (it.content as? Content.Type)?.type }

    /** An attribute's value (the last one set, unless deleted). */
    fun attribute(name: String): Any? {
        val i = map[name]?.takeIf { !it.deleted } ?: return null
        return (i.content as? Content.Values)?.list?.lastOrNull()
    }
}

sealed class Struct(val client: Long, var clock: Int, var length: Int)
class GC(client: Long, clock: Int, length: Int) : Struct(client, clock, length)

class Item(client: Long, clock: Int, var content: Content, var origin: ID?, var rightOrigin: ID?, var parent: YType?, var parentSub: String?) : Struct(client, clock, content.length) {
    var left: Item? = null
    var right: Item? = null
    var deleted = false
    /** how the parent was named in an update, until it is found */
    var parentKey: String? = null
    var parentID: ID? = null
    val id get() = ID(client, clock)
    val lastID get() = ID(client, clock + length - 1)
}

/** One change a person made: the items it added and the ranges it deleted, ready to be sent. */
class Change(val items: List<Item>, val deletes: List<Triple<Long, Int, Int>>) {
    val isEmpty get() = items.isEmpty() && deletes.isEmpty()
}

/** A Yjs document. [clientID] is this phone's own id in it (one per open note). */
class YDoc(val clientID: Long = (java.security.SecureRandom().nextInt().toLong() and 0xffffffffL)) {
    private val store = HashMap<Long, ArrayList<Struct>>()
    private val share = HashMap<String, YType>()
    private var pending = ArrayList<Struct>()
    private var pendingDeletes = ArrayList<Triple<Long, Int, Int>>()

    /** The root type named [key] (an XML fragment unless it exists). */
    fun fragment(key: String): YType = share.getOrPut(key) { YType(YType.XML_FRAGMENT).also { it.rootKey = key } }

    fun state(client: Long): Int = store[client]?.lastOrNull()?.let { it.clock + it.length } ?: 0

    /** True when updates wait for something that hasn't arrived. */
    val hasPending: Boolean get() = pending.isNotEmpty() || pendingDeletes.isNotEmpty()

    // ---------- finding structs ----------

    private fun indexOf(list: List<Struct>, clock: Int): Int {
        var lo = 0
        var hi = list.size - 1
        while (lo <= hi) {
            val mid = (lo + hi) ushr 1
            val s = list[mid]
            when {
                clock < s.clock -> hi = mid - 1
                clock >= s.clock + s.length -> lo = mid + 1
                else -> return mid
            }
        }
        throw YjsException("no struct at $clock")
    }

    private fun find(id: ID): Struct { val l = store[id.client] ?: throw YjsException("no client ${id.client}"); return l[indexOf(l, id.clock)] }

    private fun split(item: Item, diff: Int): Item {
        val rightContent = item.content.splice(diff)
        val r = Item(item.client, item.clock + diff, rightContent, ID(item.client, item.clock + diff - 1), item.rightOrigin, item.parent, item.parentSub)
        r.deleted = item.deleted
        r.right = item.right
        r.left = item
        item.right?.left = r
        item.right = r
        if (r.parentSub != null && r.right == null) item.parent!!.map[r.parentSub!!] = r
        item.length = diff
        val l = store[item.client]!!
        l.add(l.indexOf(item) + 1, r)
        return r
    }

    private fun cleanStart(id: ID): Struct { val s = find(id); return if (s is Item && s.clock < id.clock) split(s, id.clock - s.clock) else s }
    private fun cleanEnd(id: ID): Struct { val s = find(id); if (s is Item && id.clock != s.clock + s.length - 1) split(s, id.clock - s.clock + 1); return s }

    // ---------- applying an update ----------

    /** Applies a v1 update (a state or a change). Whatever depends on something not here yet waits. */
    fun apply(update: ByteArray) {
        val d = Decoder(update)
        val incoming = ArrayList<Struct>()
        val clients = d.varUint().toInt()
        repeat(clients) {
            val n = d.varUint().toInt()
            val client = d.varUint()
            var clock = d.varUint().toInt()
            repeat(n) {
                val info = d.uint8()
                when (val ref = info and 0x1f) {
                    0 -> { val len = d.varUint().toInt(); incoming.add(GC(client, clock, len)); clock += len }
                    10 -> clock += d.varUint().toInt()
                    else -> { val item = readItem(d, info, ref, client, clock); incoming.add(item); clock += item.length }
                }
            }
        }
        val deletes = ArrayList<Triple<Long, Int, Int>>()
        val dsClients = d.varUint().toInt()
        repeat(dsClients) {
            val client = d.varUint()
            val ranges = d.varUint().toInt()
            repeat(ranges) { val clock = d.varUint().toInt(); val len = d.varUint().toInt(); deletes.add(Triple(client, clock, len)) }
        }
        integrate(incoming)
        applyDeletes(deletes + pendingDeletes.also { pendingDeletes = ArrayList() })
    }

    private fun readItem(d: Decoder, info: Int, ref: Int, client: Long, clock: Int): Item {
        val origin = if (info and 0x80 != 0) ID(d.varUint(), d.varUint().toInt()) else null
        val rightOrigin = if (info and 0x40 != 0) ID(d.varUint(), d.varUint().toInt()) else null
        var parentKey: String? = null
        var parentID: ID? = null
        var parentSub: String? = null
        if (info and 0xc0 == 0) {
            if (d.varUint() == 1L) parentKey = d.varString() else parentID = ID(d.varUint(), d.varUint().toInt())
            if (info and 0x20 != 0) parentSub = d.varString()
        }
        val content: Content = when (ref) {
            1 -> Content.Deleted(d.varUint().toInt())
            2 -> Content.Json(List(d.varUint().toInt()) { d.varString() })
            3 -> Content.Binary(d.varBytes())
            4 -> Content.Str(d.varString())
            5 -> Content.Embed(d.varString())
            6 -> Content.Format(d.varString(), runCatching { Json.parseToJsonElement(d.varString()) }.getOrDefault(JsonNull))
            7 -> {
                val tr = d.varUint().toInt()
                Content.Type(YType(tr, if (tr == YType.XML_ELEMENT || tr == YType.XML_HOOK) d.varString() else null))
            }
            8 -> Content.Values(List(d.varUint().toInt()) { d.any() })
            else -> throw YjsException("a kind of content this phone can't read ($ref)")
        }
        return Item(client, clock, content, origin, rightOrigin, null, parentSub).also { it.parentKey = parentKey; it.parentID = parentID }
    }

    private fun known(id: ID?) = id == null || id.clock < state(id.client)

    private fun integrate(incoming: List<Struct>) {
        val queue = HashMap<Long, ArrayList<Struct>>()
        for (s in pending + incoming) queue.getOrPut(s.client) { ArrayList() }.add(s)
        for (l in queue.values) l.sortBy { it.clock }
        var progress = true
        while (progress) {
            progress = false
            for ((client, list) in queue) {
                while (list.isNotEmpty()) {
                    val s = list.first()
                    val local = state(client)
                    if (s.clock + s.length <= local) { list.removeAt(0); progress = true; continue }
                    if (s.clock > local) break
                    if (s is Item && !(known(s.origin) && known(s.rightOrigin) && known(s.parentID))) break
                    integrateStruct(s, local - s.clock)
                    list.removeAt(0)
                    progress = true
                }
            }
        }
        pending = ArrayList(queue.values.flatten())
    }

    private fun addStruct(s: Struct) = store.getOrPut(s.client) { ArrayList() }.add(s)

    private fun integrateStruct(s: Struct, offset: Int) {
        if (s is GC) { if (offset > 0) { s.clock += offset; s.length -= offset }; addStruct(s); return }
        val item = s as Item
        if (offset > 0) {
            item.clock += offset
            val leftPart = cleanEnd(ID(item.client, item.clock - 1))
            item.origin = (leftPart as Item).lastID
            item.content = item.content.splice(offset)
            item.length = item.content.length
        }
        val left = item.origin?.let { cleanEnd(it) }
        val right = item.rightOrigin?.let { cleanStart(it) }
        item.left = left as? Item
        item.right = right as? Item
        var parent: YType? = item.parent
        if (left is GC || right is GC) parent = null
        else if (parent == null && item.parentKey == null && item.parentID == null) {
            val l = left as? Item
            val r = right as? Item
            if (l != null) { parent = l.parent; item.parentSub = l.parentSub } else if (r != null) { parent = r.parent; item.parentSub = r.parentSub }
        } else if (parent == null) {
            item.parentKey?.let { parent = fragment(it) }
            item.parentID?.let { pid -> val p = find(pid); parent = ((p as? Item)?.content as? Content.Type)?.type }
        }
        if (parent == null) { addStruct(GC(item.client, item.clock, item.length)); return }
        item.parent = parent
        place(item, parent)
        addStruct(item)
        when (val c = item.content) {
            is Content.Type -> c.type.item = item
            is Content.Deleted -> item.deleted = true
            else -> {}
        }
        if ((parent!!.item?.deleted == true) || (item.parentSub != null && item.right != null)) delete(item)
    }

    /** Yjs' conflict resolution: where an item goes among those that were put at the same place by others. */
    private fun place(item: Item, parent: YType) {
        var left = item.left
        if ((left == null && (item.right == null || item.right!!.left != null)) || (left != null && left.right !== item.right)) {
            var o: Item? = when {
                left != null -> left.right
                item.parentSub != null -> { var x = parent.map[item.parentSub!!]; while (x?.left != null) x = x.left; x }
                else -> parent.start
            }
            val conflicting = HashSet<Item>()
            val before = HashSet<Item>()
            while (o != null && o !== item.right) {
                before.add(o); conflicting.add(o)
                if (o.origin == item.origin) {
                    if (o.client < item.client) { left = o; conflicting.clear() }
                    else if (o.rightOrigin == item.rightOrigin) break
                } else if (o.origin != null && (find(o.origin!!) as? Item)?.let { before.contains(it) } == true) {
                    if (!conflicting.contains(find(o.origin!!) as? Item)) { left = o; conflicting.clear() }
                } else break
                o = o.right
            }
            item.left = left
        }
        if (item.left != null) {
            item.right = item.left!!.right
            item.left!!.right = item
        } else {
            var r: Item? = null
            if (item.parentSub != null) { r = parent.map[item.parentSub!!]; while (r?.left != null) r = r.left } else { r = parent.start; parent.start = item }
            item.right = r
        }
        if (item.right != null) item.right!!.left = item
        else if (item.parentSub != null) { parent.map[item.parentSub!!] = item; item.left?.let { delete(it) } }
    }

    private fun delete(item: Item) {
        if (item.deleted) return
        item.deleted = true
        (item.content as? Content.Type)?.type?.let { t ->
            var i = t.start
            while (i != null) { delete(i); i = i.right }
            t.map.values.forEach { delete(it) }
        }
    }

    private fun applyDeletes(ranges: List<Triple<Long, Int, Int>>) {
        for ((client, clock, len) in ranges) {
            val state = state(client)
            val end = minOf(clock + len, state)
            if (clock < end) {
                val list = store[client]!!
                var idx = indexOf(list, clock)
                val first = list[idx]
                if (first is Item && !first.deleted && first.clock < clock) { split(first, clock - first.clock); idx++ }
                var c = clock
                while (idx < list.size && c < end) {
                    val s = list[idx]
                    if (s is Item && !s.deleted) { if (end < s.clock + s.length) split(s, end - s.clock); delete(s) }
                    c = s.clock + s.length
                    idx++
                }
            }
            if (clock + len > state) pendingDeletes.add(Triple(client, maxOf(clock, state), clock + len - maxOf(clock, state)))
        }
    }

    // ---------- writing ----------

    private fun writeItem(e: Encoder, item: Item) {
        // a deleted run needn't send its words; a type or a mark keeps its shape (children name it as their parent)
        val content = if (item.deleted && item.content !is Content.Type && item.content !is Content.Format && item.content !is Content.Deleted) Content.Deleted(item.length) else item.content
        val info = (content.ref and 0x1f) or (if (item.origin != null) 0x80 else 0) or (if (item.rightOrigin != null) 0x40 else 0) or (if (item.parentSub != null) 0x20 else 0)
        e.uint8(info)
        item.origin?.let { e.varUint(it.client); e.varUint(it.clock) }
        item.rightOrigin?.let { e.varUint(it.client); e.varUint(it.clock) }
        if (item.origin == null && item.rightOrigin == null) {
            val p = item.parent!!
            val pi = p.item
            if (pi == null) { e.varUint(1); e.varString(p.rootKey ?: throw YjsException("a type without a place")) } else { e.varUint(0); e.varUint(pi.client); e.varUint(pi.clock) }
            item.parentSub?.let { e.varString(it) }
        }
        content.write(e)
    }

    private fun writeStructs(e: Encoder, byClient: Map<Long, List<Struct>>) {
        e.varUint(byClient.size)
        for ((client, list) in byClient) {
            e.varUint(list.size); e.varUint(client); e.varUint(list.first().clock)
            for (s in list) if (s is GC) { e.uint8(0); e.varUint(s.length) } else writeItem(e, s as Item)
        }
    }

    private fun writeDeletes(e: Encoder, ranges: Map<Long, List<Pair<Int, Int>>>) {
        e.varUint(ranges.size)
        for ((client, l) in ranges) { e.varUint(client); e.varUint(l.size); for ((c, n) in l) { e.varUint(c); e.varUint(n) } }
    }

    /** The whole document as one update (what a client sends after being offline, and what the server stores). */
    fun encodeState(): ByteArray {
        val e = Encoder()
        writeStructs(e, store.filterValues { it.isNotEmpty() })
        val ds = HashMap<Long, List<Pair<Int, Int>>>()
        for ((client, list) in store) {
            val out = ArrayList<Pair<Int, Int>>()
            for (s in list) if (s is GC || (s as Item).deleted) {
                val last = out.lastOrNull()
                if (last != null && last.first + last.second == s.clock) out[out.lastIndex] = last.first to last.second + s.length else out.add(s.clock to s.length)
            }
            if (out.isNotEmpty()) ds[client] = out
        }
        writeDeletes(e, ds)
        return e.toByteArray()
    }

    /** What one local change adds, as an update for everyone else. */
    fun encode(change: Change): ByteArray {
        val e = Encoder()
        writeStructs(e, change.items.groupBy { it.client }.mapValues { (_, l) -> l.sortedBy { it.clock } })
        val ds = HashMap<Long, MutableList<Pair<Int, Int>>>()
        for ((c, clock, len) in change.deletes.sortedWith(compareBy({ it.first }, { it.second }))) {
            val l = ds.getOrPut(c) { ArrayList() }
            val last = l.lastOrNull()
            if (last != null && last.first + last.second >= clock) l[l.lastIndex] = last.first to maxOf(last.second, clock + len - last.first) else l.add(clock to len)
        }
        writeDeletes(e, ds)
        return e.toByteArray()
    }

    // ---------- local edits in a text ----------

    private fun newItem(content: Content, left: Item?, right: Item?, parent: YType, parentSub: String? = null): Item {
        val clock = state(clientID)
        val item = Item(clientID, clock, content, left?.lastID, right?.id, parent, parentSub)
        item.left = left; item.right = right
        if (left != null) left.right = item else parent.start = item
        right?.left = item
        addStruct(item)
        (content as? Content.Type)?.type?.item = item
        return item
    }

    private fun lookup(id: ID): Struct? {
        val l = store[id.client] ?: return null
        return if (id.clock < state(id.client)) l[indexOf(l, id.clock)] else null
    }

    /** The type that holds item [id] (the text a character belongs to); null when this document hasn't got it. */
    fun holder(id: ID): YType? = (lookup(id) as? Item)?.parent

    /** The type that the item [id] is (a node of the tree). */
    fun typeAt(id: ID): YType? = ((lookup(id) as? Item)?.content as? Content.Type)?.type

    /** Where character [id] stands in [t]'s text; a deleted one stands where it was. Null when [id] isn't in [t]. */
    fun indexIn(t: YType, id: ID): Int? {
        var pos = 0
        var i = t.start
        while (i != null) {
            if (i.client == id.client && id.clock >= i.clock && id.clock < i.clock + i.length) {
                return pos + if (!i.deleted && i.content.countable) id.clock - i.clock else 0
            }
            if (!i.deleted && i.content.countable) pos += i.length
            i = i.right
        }
        return null
    }

    /** The character at UTF-16 [index] of [t]'s text; null at the end. */
    fun idAt(t: YType, index: Int): ID? {
        var pos = 0
        var i = t.start
        while (i != null) {
            if (!i.deleted && i.content.countable) {
                if (index < pos + i.length) return ID(i.client, i.clock + (index - pos))
                pos += i.length
            }
            i = i.right
        }
        return null
    }

    /** The text of [t] (its live strings, marks skipped). */
    fun text(t: YType): String = buildString { t.items().forEach { (it.content as? Content.Str)?.let { s -> append(s.s) } } }

    /**
     * Types [s] into [t] at UTF-16 [index]: right after the character before it, so it takes that
     * character's marks (at 0, before everything). Answers the change.
     */
    fun insertText(t: YType, index: Int, s: String): Change {
        var left: Item? = null
        var pos = 0
        var i = t.start
        if (index > 0) {
            while (i != null) {
                if (!i.deleted && i.content.countable) {
                    if (pos + i.length >= index) {
                        if (pos + i.length > index) split(i, index - pos)
                        left = i
                        break
                    }
                    pos += i.length
                }
                i = i.right
            }
            if (left == null) throw YjsException("the text is shorter than $index")
        }
        val right = left?.right ?: if (left == null) t.start else null
        val item = newItem(Content.Str(s), left, right, t)
        return Change(listOf(item), emptyList())
    }

    /** Deletes [length] UTF-16 units of [t] from [index]. Answers the change (what was deleted). */
    fun deleteText(t: YType, index: Int, length: Int): Change {
        val deletes = ArrayList<Triple<Long, Int, Int>>()
        var pos = 0
        var remaining = length
        var i = t.start
        while (i != null && remaining > 0) {
            if (!i.deleted && i.content.countable) {
                if (pos + i.length <= index) { pos += i.length }
                else {
                    var cur: Item = i
                    if (pos < index) { cur = split(i, index - pos); pos = index }
                    if (cur.length > remaining) split(cur, remaining)
                    deletes.add(Triple(cur.client, cur.clock, cur.length))
                    remaining -= cur.length
                    cur.deleted = true
                    i = cur
                }
            }
            i = i.right
        }
        if (remaining > 0) throw YjsException("the text is shorter than ${index + length}")
        return Change(emptyList(), deletes)
    }
}
