package app.ownwing.contacts

/** A contact's picture on the way up: the centred square of the chosen image, at most [MAX] pixels (the server takes up to 8 MB). */
object ConPhoto {
    const val MAX = 1024

    /** The square to cut from a [width] x [height] image: left, top, side. */
    data class Crop(val left: Int, val top: Int, val side: Int)

    fun crop(width: Int, height: Int): Crop {
        val side = minOf(width, height).coerceAtLeast(1)
        return Crop((width - side) / 2, (height - side) / 2, side)
    }

    /** The edge the cropped square is scaled to: [MAX] at most, never enlarged. */
    fun edge(side: Int): Int = minOf(side, MAX)

    /** The ratio to sample a decode by (a power of two) so the image isn't read at full size. */
    fun sampleSize(width: Int, height: Int, target: Int = MAX): Int {
        var n = 1
        while (minOf(width, height) / (n * 2) >= target) n *= 2
        return n
    }
}
