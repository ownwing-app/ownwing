package app.ownwing.adaptive.live

import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.sin

/**
 * The focus sounds a live activity asks for (README § 2.2 `sound`), made on the phone, no file: white, pink and brown
 * noise, or a soft tick each second. 16-bit mono samples; pure, so the JVM tests can listen to it.
 */
class Noise(private val kind: String, private val sampleRate: Int = 44_100, seed: Long = 1, startMs: Long = 0) {
    private val random = java.util.Random(seed)
    // pink: Paul Kellet's filter; brown: leaky integrated white noise
    private var b0 = 0.0; private var b1 = 0.0; private var b2 = 0.0; private var b3 = 0.0; private var b4 = 0.0; private var b5 = 0.0; private var b6 = 0.0
    private var brown = 0.0
    /** The tick falls on the wall clock's whole seconds: how many samples into the current second the first one is. */
    private var inSecond: Int = ((startMs % 1000) * sampleRate / 1000).toInt()

    private fun white() = random.nextDouble() * 2 - 1

    /** The next sample, -1 to 1. */
    fun next(): Double = when (kind) {
        "pink" -> {
            val w = white()
            b0 = 0.99886 * b0 + w * 0.0555179; b1 = 0.99332 * b1 + w * 0.0750759; b2 = 0.96900 * b2 + w * 0.1538520
            b3 = 0.86650 * b3 + w * 0.3104856; b4 = 0.55000 * b4 + w * 0.5329522; b5 = -0.7616 * b5 - w * 0.0168980
            val out = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.11
            b6 = w * 0.115926
            out
        }
        "brown" -> {
            brown = (brown + 0.02 * white()) / 1.02
            brown * 3.5
        }
        "tick" -> {
            val t = inSecond.toDouble() / sampleRate
            inSecond = (inSecond + 1) % sampleRate
            // a 2 kHz click that fades within 15 ms
            if (t < 0.015) sin(2 * PI * 2000 * t) * exp(-t * 320) * 0.6 else 0.0
        }
        else -> white() * 0.5
    }.coerceIn(-1.0, 1.0)

    /** Fills [out] with the next samples as 16-bit PCM. */
    fun fill(out: ShortArray) {
        for (i in out.indices) out[i] = (next() * Short.MAX_VALUE).toInt().toShort()
    }
}
