package app.ownwing.adaptive

/** Where `map` pins sit on the plain plate (an install without a basemap): the web's `map.tsx` arithmetic. */
object MapMath {
    class Box(val n: Double, val s: Double, val w: Double, val e: Double) {
        val spanLat: Double get() = maxOf(0.01, n - s) * 1.3
        val spanLon: Double get() = maxOf(0.01, e - w) * 1.3
        val midLat: Double get() = (n + s) / 2
        val midLon: Double get() = (w + e) / 2
    }

    /** The box around the pins and the centre. */
    fun box(pins: List<Pair<Double, Double>>, centerLat: Double, centerLon: Double): Box {
        val lats = pins.map { it.first } + centerLat
        val lons = pins.map { it.second } + centerLon
        return Box(lats.max(), lats.min(), lons.min(), lons.max())
    }

    /** A pin's place on the plate, as fractions of its width and height (0..1, from the top start corner). */
    fun plate(lat: Double, lon: Double, box: Box): Pair<Double, Double> =
        (0.5 + (lon - box.midLon) / box.spanLon) to (0.5 - (lat - box.midLat) / box.spanLat)

    /** The map's first view when the document gives no `center`: one pin at zoom 11, else the box of them all. */
    fun usesBounds(count: Int): Boolean = count > 1

    fun hex(argb: Int): String = "#%06X".format(argb and 0xFFFFFF)
}
