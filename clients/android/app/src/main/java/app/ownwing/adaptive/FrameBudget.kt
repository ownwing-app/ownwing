package app.ownwing.adaptive

/**
 * README § 8.6: a renderer stops evaluating a screen after 100 ms in one frame, keeping the previous
 * values, and logs it. [run] measures each evaluation; once a frame has spent [limitNanos], further
 * evaluations of that frame answer the last value of the same expression until [onFrame]'s next
 * callback starts a new window. "The same expression" is the source in the same scope ([variant]: a repeat's
 * items share a source and differ in what `item` is: one item's value is never another's), and what was skipped
 * is evaluated again in the next frame ([retry] is read by every evaluation, so a skip recomposes them).
 */
class FrameBudget(
    private val limitNanos: Long = 100_000_000L,
    private val now: () -> Long = System::nanoTime,
    private val onFrame: (Runnable) -> Unit = {},
    private val log: (String) -> Unit = { println("adaptive: $it") },
) {
    private var spent = 0L
    private var armed = false
    private var logged = false
    private val last = HashMap<String, Any?>()
    private var skipped = false
    /** Bumped in the frame after one that skipped evaluations: what read it is composed again. */
    private val retry = androidx.compose.runtime.mutableIntStateOf(0)

    val exhausted: Boolean get() = spent >= limitNanos

    /** The value of [key] (the expression's source): computed within the budget, else the previous one. */
    fun run(key: String, variant: Int = 0, compute: () -> Any?): Any? {
        retry.intValue
        if (!armed) { armed = true; onFrame(Runnable { spent = 0; armed = false; logged = false; if (skipped) { skipped = false; retry.intValue++ } }) }
        val k = if (variant == 0) key else "$variant\u0000$key"
        if (spent >= limitNanos) {
            if (!logged) { logged = true; log("a frame passed the ${limitNanos / 1_000_000} ms budget: values kept from the last frame") }
            skipped = true
            return last[k]
        }
        val t0 = now()
        val v = compute()
        spent += now() - t0
        last[k] = v
        return v
    }

    /** A new frame, for a test or a host without a frame clock. */
    fun newFrame() { spent = 0; armed = false; logged = false }

    companion object {
        /** The phone's: a window is one Choreographer frame (no budget where there is none, as in a JVM test). */
        val main: FrameBudget by lazy {
            FrameBudget(onFrame = { r ->
                try { android.view.Choreographer.getInstance().postFrameCallback { r.run() } } catch (_: Throwable) { r.run() }
            })
        }
    }
}
