package app.ownwing.adaptive.ui

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.expr.Values
import app.ownwing.core.t

/** Every block the renderer knows (README § 4). A type it doesn't know draws its `fallback`, else the placeholder (§ 13). A `scanner` (revision 5) draws its own frame or its `fallback` (`ScannerBlock`). */
private val KNOWN = setOf(
    "vstack", "hstack", "zstack", "overlay", "absolute", "grid", "scroll", "spacer", "divider", "text", "image", "icon", "shape", "path", "repeat", "if", "switch",
    "list", "settings", "section", "row", "detail", "form", "field", "button", "menuButton", "tabs", "segmented", "chart", "map", "media", "empty", "sheet", "alert", "progress",
    "timer", "document", "table", "richtext",
)

@Composable
fun RenderBlock(b: Block, ctx: Ctx, modifier: Modifier = Modifier) {
    // a block that was dropped (a `repeat` item, a `switch` case) is drawn once more, leaving
    if (ctx.leaving) { CompositionLocalProvider(LocalLeaving provides true) { RenderBlockNow(b, ctx, modifier) }; return }
    RenderBlockNow(b, ctx, modifier)
}

@Composable
private fun RenderBlockNow(b: Block, ctx: Ctx, modifier: Modifier) {
    if (b.has("if")) {
        // a block with a `transition` that the condition takes away stays one more transition (README § 4.1)
        val visible = Values.truthy(ctx.p(b, "if"))
        Presence(visible, b["transition"] as? String, ctx.model.env.reducedMotion.value) { RenderBody(b, ctx, modifier) }
        return
    }
    RenderBody(b, ctx, modifier)
}

@Composable
private fun RenderBody(b: Block, ctx: Ctx, modifier: Modifier) {
    when (b.type) {
        "if" -> {
            val on = Values.truthy(ctx.p(b, "cond"))
            val reduced = ctx.model.env.reducedMotion.value
            val yes = b.block("then"); val no = b.block("else")
            // each branch with a `transition` leaves as the other enters
            if (yes != null) Presence(on, yes["transition"] as? String, reduced) { RenderBlock(yes, ctx, modifier) }
            if (no != null) Presence(!on, no["transition"] as? String, reduced) { RenderBlock(no, ctx, modifier) }
        }
        "switch" -> {
            val v = ctx.p(b, "value")
            val cases = b["cases"] as? Map<*, *>
            val chosen = Block.asBlock(cases?.get(Values.str(v))) ?: b.block("default")
            // the case that was shown leaves (its `transition`) as the new one enters
            val shown = if (chosen == null) emptyList() else listOf(Slot(chosen, ctx, "case:" + (if (cases?.get(Values.str(v)) != null) Values.str(v) else "default")))
            for (s in leavingSlots(shown, ctx)) androidx.compose.runtime.key(s.key) { RenderBlock(s.block, s.ctx, modifier) }
        }
        "repeat" -> for (s in leavingSlots(expand(listOf(b), ctx), ctx)) androidx.compose.runtime.key(s.key) { RenderBlock(s.block, s.ctx, modifier) }
        "sheet" -> SheetBlock(b, ctx)
        "alert" -> AlertBlock(b, ctx)
        "scanner" -> ScannerBlock(b, ctx, modifier)
        in KNOWN -> Frame(b, ctx, modifier) { Content(b, ctx) }
        else -> {
            val fb = b.block("fallback")
            if (fb != null) RenderBlock(fb, ctx, modifier) else Placeholder(ctx, modifier)
        }
    }
}

@Composable
private fun Content(b: Block, ctx: Ctx) {
    when (b.type) {
        "vstack" -> VStack(b, ctx)
        "hstack" -> HStack(b, ctx)
        "zstack" -> ZStack(b, ctx)
        "overlay" -> Overlay(b, ctx)
        "absolute" -> Absolute(b, ctx)
        "grid" -> GridBlock(b, ctx)
        "scroll" -> ScrollBlock(b, ctx)
        "spacer" -> SpacerBlock(b, ctx, Modifier)
        "divider" -> DividerBlock(b, ctx)
        "text" -> TextBlock(b, ctx)
        "image" -> ImageBlock(b, ctx, Modifier.let { m -> val w = ctx.p(b, "width"); if (w == null) m.size(48.dp) else m })
        "icon" -> IconBlock(b, ctx)
        "shape" -> ShapeBlock(b, ctx, Modifier)
        "path" -> PathBlock(b, ctx, Modifier)
        "list" -> ListBlock(b, ctx, settings = false)
        "settings" -> ListBlock(b, ctx, settings = true)
        "section" -> SectionOrField(b, ctx)
        "row" -> RowBlock(b, ctx)
        "detail" -> DetailBlock(b, ctx)
        "form" -> FormBlock(b, ctx)
        "field" -> FieldBlock(b, ctx)
        "button" -> ButtonBlock(b, ctx)
        "menuButton" -> MenuButtonBlock(b, ctx)
        "tabs" -> TabsBlock(b, ctx)
        "segmented" -> SegmentedBlock(b, ctx)
        "chart" -> ChartBlock(b, ctx)
        "map" -> MapBlock(b, ctx)
        "media" -> MediaBlock(b, ctx)
        "empty" -> EmptyBlock(b, ctx)
        "progress" -> ProgressBlock(b, ctx)
        "timer" -> TimerBlock(b, ctx)
        "document" -> DocumentBlock(b, ctx)
        "table" -> TableBlock(b, ctx)
        "richtext" -> RichTextBlock(b, ctx)
    }
}

/** "This needs a newer version of the app" with an "Update" button (README § 13): an [app.ownwing.ui.EmptyState], inline in a tonal card when it stands for one block. */
@Composable
fun Placeholder(ctx: Ctx, modifier: Modifier = Modifier) {
    app.ownwing.ui.EmptyState(
        AdaptiveIcons.of("download"), t("android.adaptive.newer", "This needs a newer version of the app"), modifier = modifier,
        action = t("android.adaptive.update", "Update") to { ctx.host.update() },
    )
}
