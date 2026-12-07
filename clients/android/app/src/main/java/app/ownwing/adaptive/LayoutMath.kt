package app.ownwing.adaptive

import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Values

/** Layout rules the views follow, pure so the JVM tests hold them (packages/contracts/ui/README.md § 4.3, § 5). */
object LayoutMath {
    /**
     * The `tabs` block's places on a navigation rail on the start side instead of the bottom bar: a window wider than
     * tall and under 480 dp tall (a phone on its side: Material 3's compact height), so the page keeps its height.
     */
    fun tabsRail(widthDp: Double, heightDp: Double): Boolean = widthDp > heightDp && heightDp < 480

    /**
     * The block a stack lays out for a child: an `if` or a `switch` stands for the branch it shows (null: none), so that
     * branch's `grow` (or a `spacer`) takes the stack's leftover space as it would as a child (README § 5.1). [prop]
     * evaluates a block's property.
     */
    fun shown(b: Block, prop: (Block, String) -> Any?): Block? = when (b.type) {
        "if" -> (if (Values.truthy(prop(b, "cond"))) b.block("then") else b.block("else"))?.let { shown(it, prop) }
        "switch" -> ((b["cases"] as? Map<*, *>)?.get(Values.str(prop(b, "value"))).let(Block::asBlock) ?: b.block("default"))?.let { shown(it, prop) }
        else -> b
    }

    /** A stack child's `grow`, through an `if` or `switch` (0: none). */
    fun grow(b: Block, prop: (Block, String) -> Any?): Float = shown(b, prop)?.let { (prop(it, "grow") as? Double)?.toFloat() } ?: 0f

    /** A button's measures by its `size` (README § 4.4), in dp: the web's and the iPhone's (32, 44, 52 tall). */
    data class ButtonSize(val height: Int, val padding: Int, val icon: Int, val gap: Int)

    fun buttonSize(size: String?): ButtonSize = when (size) {
        "small" -> ButtonSize(32, 14, 18, 6)
        "large" -> ButtonSize(52, 24, 22, 8)
        else -> ButtonSize(44, 20, 20, 8)
    }
}
