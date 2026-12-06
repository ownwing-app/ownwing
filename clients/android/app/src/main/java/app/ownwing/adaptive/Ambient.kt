package app.ownwing.adaptive

/**
 * An ambient screen's manners (packages/contracts/ui/README.md § 2.3): the document's `ambient` read leniently, and the
 * burn-in shift. Pure, tested on the JVM.
 */
data class AmbientSpec(val keepAwake: Boolean, val dimSeconds: Int, val shift: Boolean) {
    companion object {
        /** The document's `ambient` (an object, possibly empty); null when the screen isn't ambient. A bad value takes its default. */
        fun of(v: Any?): AmbientSpec? {
            val m = v as? Map<*, *> ?: return null
            val dim = (m["dim"] as? Double)?.takeIf { it.isFinite() && it > 0 }?.let { Math.round(it).toInt().coerceIn(10, 3600) } ?: 0
            return AmbientSpec(m["keepAwake"] as? Boolean ?: true, dim, m["shift"] as? Boolean ?: true)
        }

        /** The body's opacity once it dims (§ 2.3). */
        const val DIMMED = 0.35f
        /** How long the Close button stays after a touch. */
        const val CLOSE_MS = 3000L
    }
}

object AmbientShift {
    /**
     * The eight steps, in points, the same on every platform (README § 2.3): x toward the right edge (never mirrored,
     * in right-to-left too), y down; at most 6 points from the centre, walked once every eight minutes.
     */
    private val STEPS = listOf(0.0 to 0.0, 4.0 to -4.0, 6.0 to 0.0, 4.0 to 4.0, 0.0 to 6.0, -4.0 to 4.0, -6.0 to 0.0, -4.0 to -4.0)

    /** The body's offset at [epochMs]: step `minutes since the epoch % 8`, so every device agrees. */
    fun at(epochMs: Long): Pair<Double, Double> = STEPS[Math.floorMod(Math.floorDiv(epochMs, 60_000L), STEPS.size.toLong()).toInt()]

    /** The next minute's start after [epochMs], when the body moves again. */
    fun nextMove(epochMs: Long): Long = (Math.floorDiv(epochMs, 60_000L) + 1) * 60_000L

    val steps: List<Pair<Double, Double>> get() = STEPS
}
