package app.ownwing.photos

/** Photos gathered into pins for the map (the iPhone's `MapCluster`): one pin per grid cell of the view. */
data class MapCluster(
    val id: String, val lat: Double, val lon: Double, val cover: MapPoint, val count: Int,
    val s: Double, val n: Double, val w: Double, val e: Double,
) {
    companion object {
        fun compute(points: List<MapPoint>, centerLat: Double, centerLon: Double, spanLat: Double, spanLon: Double, maxPins: Int = 80): List<MapCluster> {
            if (points.isEmpty()) return emptyList()
            val latD = maxOf(spanLat, 0.002)
            val lonD = maxOf(spanLon, 0.002)
            // a margin of half a screen each way so pins don't pop in at the edges
            val s = centerLat - latD; val n = centerLat + latD
            val w = centerLon - lonD; val e = centerLon + lonD
            val wholeWorld = lonD >= 180
            val cellLat = maxOf(latD / 6, 0.0005)
            val cellLon = maxOf(lonD / 5, 0.0005)
            class Acc(var sumLat: Double, var sumLon: Double, var cover: MapPoint, var count: Int, var s: Double, var n: Double, var w: Double, var e: Double)
            val cells = HashMap<Long, Acc>()
            for (p in points) {
                if (!wholeWorld && (p.lat < s || p.lat > n || p.lon < w || p.lon > e)) continue
                val k = Math.floor(p.lat / cellLat).toLong() * 1_000_003L + Math.floor(p.lon / cellLon).toLong()
                val c = cells[k]
                if (c != null) {
                    c.sumLat += p.lat; c.sumLon += p.lon; c.count++
                    if (p.taken > c.cover.taken) c.cover = p
                    c.s = minOf(c.s, p.lat); c.n = maxOf(c.n, p.lat); c.w = minOf(c.w, p.lon); c.e = maxOf(c.e, p.lon)
                } else cells[k] = Acc(p.lat, p.lon, p, 1, p.lat, p.lat, p.lon, p.lon)
            }
            return cells.map { (k, c) -> MapCluster("$k", c.sumLat / c.count, c.sumLon / c.count, c.cover, c.count, c.s, c.n, c.w, c.e) }
                .sortedByDescending { it.count }.take(maxPins).sortedBy { it.count }
        }
    }
}
