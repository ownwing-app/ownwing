package app.ownwing.notes.yjs

import java.io.ByteArrayOutputStream

/** lib0's `any` value that is JS `undefined` (everything else maps to Kotlin: null, Boolean, Long, Double, String, List, Map, ByteArray). */
object Undefined

/** Reads lib0's binary encoding (the Yjs v1 update format is made of it). */
class Decoder(private val b: ByteArray, var pos: Int = 0) {
    val hasMore: Boolean get() = pos < b.size

    fun uint8(): Int {
        if (pos >= b.size) throw YjsException("the update ends too soon")
        return b[pos++].toInt() and 0xff
    }

    fun varUint(): Long {
        var n = 0L
        var shift = 0
        while (true) {
            val r = uint8()
            n = n or ((r and 0x7f).toLong() shl shift)
            if (r < 0x80) return n
            shift += 7
            if (shift > 63) throw YjsException("a number is too long")
        }
    }

    fun varInt(): Long {
        var r = uint8()
        val negative = r and 0x40 != 0
        var n = (r and 0x3f).toLong()
        var shift = 6
        while (r and 0x80 != 0) {
            r = uint8()
            n = n or ((r and 0x7f).toLong() shl shift)
            shift += 7
            if (shift > 70) throw YjsException("a number is too long")
        }
        return if (negative) -n else n
    }

    fun bytes(n: Int): ByteArray {
        if (n < 0 || pos + n > b.size) throw YjsException("the update ends too soon")
        return b.copyOfRange(pos, pos + n).also { pos += n }
    }

    fun varBytes(): ByteArray = bytes(varUint().toInt())
    fun varString(): String = String(varBytes(), Charsets.UTF_8)

    fun any(): Any? = when (val tag = uint8()) {
        127 -> Undefined
        126 -> null
        125 -> varInt()
        124 -> java.lang.Float.intBitsToFloat(bytes(4).fold(0) { a, x -> (a shl 8) or (x.toInt() and 0xff) }).toDouble()
        123 -> java.lang.Double.longBitsToDouble(bytes(8).fold(0L) { a, x -> (a shl 8) or (x.toLong() and 0xff) })
        122 -> bytes(8).fold(0L) { a, x -> (a shl 8) or (x.toLong() and 0xff) }
        121 -> false
        120 -> true
        119 -> varString()
        118 -> { val n = varUint().toInt(); val m = LinkedHashMap<String, Any?>(); repeat(n) { val k = varString(); m[k] = any() }; m }
        117 -> { val n = varUint().toInt(); val l = ArrayList<Any?>(n); repeat(n) { l.add(any()) }; l }
        116 -> varBytes()
        else -> throw YjsException("unknown value type $tag")
    }
}

/** Writes lib0's binary encoding. */
class Encoder {
    private val out = ByteArrayOutputStream()

    fun uint8(v: Int) = out.write(v and 0xff)

    fun varUint(value: Long) {
        var v = value
        while (v > 0x7f) { out.write(((v and 0x7f) or 0x80).toInt()); v = v ushr 7 }
        out.write(v.toInt())
    }

    fun varUint(v: Int) = varUint(v.toLong())

    fun varInt(value: Long) {
        val neg = value < 0
        var v = if (neg) -value else value
        out.write(((if (v > 0x3f) 0x80 else 0) or (if (neg) 0x40 else 0) or (v and 0x3f).toInt()))
        v = v ushr 6
        while (v > 0) { out.write(((if (v > 0x7f) 0x80 else 0) or (v and 0x7f).toInt())); v = v ushr 7 }
    }

    fun bytes(b: ByteArray) = out.write(b)
    fun varBytes(b: ByteArray) { varUint(b.size); out.write(b) }
    fun varString(s: String) = varBytes(s.toByteArray(Charsets.UTF_8))

    fun any(v: Any?) {
        when (v) {
            Undefined -> uint8(127)
            null -> uint8(126)
            is Boolean -> uint8(if (v) 120 else 121)
            is Int -> { uint8(125); varInt(v.toLong()) }
            is Long -> if (v >= -(1L shl 53) && v <= (1L shl 53)) { uint8(125); varInt(v) } else { uint8(122); for (i in 7 downTo 0) uint8((v ushr (8 * i)).toInt()) }
            is Double -> if (v == Math.rint(v) && Math.abs(v) < 2147483647.0) { uint8(125); varInt(v.toLong()) } else { uint8(123); val bits = java.lang.Double.doubleToLongBits(v); for (i in 7 downTo 0) uint8((bits ushr (8 * i)).toInt()) }
            is String -> { uint8(119); varString(v) }
            is ByteArray -> { uint8(116); varBytes(v) }
            is List<*> -> { uint8(117); varUint(v.size); v.forEach { any(it) } }
            is Map<*, *> -> { uint8(118); varUint(v.size); v.forEach { (k, x) -> varString(k as String); any(x) } }
            else -> throw YjsException("can't write a ${v::class.simpleName}")
        }
    }

    fun toByteArray(): ByteArray = out.toByteArray()
}

class YjsException(message: String) : Exception(message)
