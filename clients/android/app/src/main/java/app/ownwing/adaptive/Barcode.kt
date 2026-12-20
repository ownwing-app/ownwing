package app.ownwing.adaptive

/**
 * What a `scanner` block reports (packages/contracts/ui/README.md § 4.13, revision 5): a port of `normalizeBarcode` in
 * `packages/sdk/typescript/src/ui/barcode.ts`, held equal by `barcodes` in packages/contracts/ui/vectors.json
 * (`BarcodeTest`). Pure Kotlin: the camera and the detector are `ui/ScannerBlock.kt`.
 */
object Barcode {
    /** Every format a scanner can read, by the name the document uses. */
    val FORMATS = listOf("ean13", "ean8", "upca", "upce", "code128", "code39", "code93", "itf", "codabar", "qr", "dataMatrix", "pdf417", "aztec")

    /** What a scanner reads when the block gives no `formats`: the retail product codes. */
    val DEFAULT_FORMATS = listOf("ean13", "ean8", "upca", "upce")

    /** The longest text a scanner reports (code points); a longer read is dropped. */
    const val MAX_TEXT = 4096

    private val DIGITS = mapOf("ean13" to 13, "ean8" to 8, "upca" to 12, "upce" to 8)

    data class Scanned(val code: String, val format: String)

    private fun allDigits(s: String) = s.isNotEmpty() && s.all { it in '0'..'9' }

    /** The GS1 check digit of [body] (the digits before the check digit): weights 3, 1, 3… from the right. */
    fun gtinCheckDigit(body: String): Int {
        var sum = 0
        for (i in body.indices) sum += (body[body.length - 1 - i] - '0') * (if (i % 2 == 0) 3 else 1)
        return (10 - sum % 10) % 10
    }

    /** A UPC-E code (8 digits: number system 0 or 1, six digits, the check digit) written out as its UPC-A, or null. */
    fun upceToUpca(code: String): String? {
        if (code.length != 8 || !allDigits(code) || (code[0] != '0' && code[0] != '1')) return null
        val n = code[0]
        val d = code.substring(1, 7)
        val c = code[7]
        val last = d[5]
        val body = when {
            last <= '2' -> "$n${d[0]}${d[1]}${last}0000${d[2]}${d[3]}${d[4]}"
            last == '3' -> "$n${d[0]}${d[1]}${d[2]}00000${d[3]}${d[4]}"
            last == '4' -> "$n${d[0]}${d[1]}${d[2]}${d[3]}00000${d[4]}"
            else -> "$n${d.substring(0, 5)}0000$last"
        }
        return body + c
    }

    /** Whether a numeric code of this product format has the right length and check digit. */
    fun checks(code: String, format: String): Boolean {
        val len = DIGITS[format] ?: return false
        if (code.length != len || !allDigits(code)) return false
        val full = if (format == "upce") upceToUpca(code) ?: return false else code
        return gtinCheckDigit(full.substring(0, full.length - 1)) == full.last() - '0'
    }

    /**
     * What the scanner reports for a read: [text] as the detector gave it, [format] by the document's name, [formats] the
     * block's list (null or empty: the product codes). Null when it isn't reported (README § 4.13).
     */
    fun normalize(text: String, format: String, formats: List<String>?): Scanned? {
        val wanted = (formats?.takeIf { it.isNotEmpty() } ?: DEFAULT_FORMATS).toSet()
        if (format !in FORMATS) return null
        if (format in DIGITS) {
            if (!checks(text, format)) return null
            if (format == "ean13" && text[0] == '0' && "upca" in wanted) return Scanned(text.substring(1), "upca")
            if (format == "upca" && "upca" !in wanted && "ean13" in wanted) return Scanned("0$text", "ean13")
            return if (format in wanted) Scanned(text, format) else null
        }
        if (format !in wanted) return null
        val length = text.codePointCount(0, text.length)
        if (length == 0 || length > MAX_TEXT) return null
        return Scanned(text, format)
    }

    /** The block's `formats` as the document gives them: the known names, each once; none (or none known): the defaults. */
    fun formatsOf(v: Any?): List<String> {
        val list = (v as? List<*>)?.filterIsInstance<String>()?.filter { it in FORMATS }?.distinct().orEmpty()
        return list.ifEmpty { DEFAULT_FORMATS }
    }
}

/**
 * A code is reported once while it stays in view (README § 4.13): the same code again only after it has been out of
 * view for [gapMs], or after another code was reported. Fed every detected frame, with the frame's normalized codes in
 * order, the time and whether codes are reported now (not while `paused`, nor while `onScan`'s actions run): while not
 * reporting, the last code still in view keeps its time fresh and every other code is dropped.
 */
class ScanOnce(private val gapMs: Long = 1500) {
    private var last: String? = null
    private var at: Long = 0

    /** The code to report from this frame, or null. */
    fun frame(codes: List<Barcode.Scanned>, now: Long, reporting: Boolean): Barcode.Scanned? {
        var chosen: Barcode.Scanned? = null
        for (c in codes) {
            if (c.code == last && now - at <= gapMs) { at = now; continue }
            if (reporting && chosen == null) chosen = c
        }
        if (chosen != null) { last = chosen.code; at = now }
        return chosen
    }
}
