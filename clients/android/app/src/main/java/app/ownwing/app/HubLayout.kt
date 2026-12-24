package app.ownwing.app

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.ownwing.R
import app.ownwing.core.t
import app.ownwing.ui.Bird
import app.ownwing.ui.Brand
import app.ownwing.ui.EmptyState
import app.ownwing.ui.OwenWithKey
import app.ownwing.ui.OwnWingMark
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.SystemBarIcons
import app.ownwing.ui.isDark
import app.ownwing.ui.room
import app.ownwing.ui.segmentShape
import app.ownwing.ui.symbols.Sym

/** An event or a reminder of the day: its app's [mark] and [piece] (its colour), [time] `3:00 PM`, `All day`, `Overdue` or `Today`. */
class HubLine(val key: String, val mark: @Composable (Dp) -> Unit, val piece: Color, val time: String, val title: String, val subtitle: String?, val open: () -> Unit)

/** Today as Home draws it: [next] large, the [rest] of the day under it, and how many [more] there are. */
class HubToday(val next: HubLine?, val rest: List<HubLine>, val more: Int = 0)

/** A hit: [thumb] loads its picture (null: its app's mark stands in). */
class HubResultRow(val key: String, val title: String, val subtitle: String?, val thumb: (suspend () -> ImageBitmap?)?, val open: () -> Unit)

/** One app's hits, headed by its [mark] (drawn at the size asked) and [name]. */
class HubResultGroup(val key: String, val name: String, val mark: @Composable (Dp) -> Unit, val rows: List<HubResultRow>)

/** The search under way or answered: [unavailable] are the names of the apps that weren't searched. */
class HubResults(val query: String, val searching: Boolean, val groups: List<HubResultGroup>, val unavailable: List<String>)

/** From this width Home is the web's wide one: Today beside the library, Owen large on the sheet's edge. */
private val WideFrom = 800.dp
private val MaxContent = 1180.dp
private val SectionGap = 28.dp
private val CardShape = RoundedCornerShape(20.dp)
private val SheetCorner = 28.dp

/**
 * Home's picture, drawn from plain data (the screenshots draw it without a server), the same as the web's and the
 * iPhone's: on the paint the logo with the bell and the avatar, the date, the greeting big on two lines ([hello], then the
 * [name]; read aloud as [spoken]), and the search field with Owen standing on it; on the sheet either the [results] or the
 * library of [apps] and [today]; [emptyText] says so when there is no app. It all scrolls as one page.
 *
 * [arrival] plays the entrance ([HubEntrance]); null draws everything in place and still (the screenshots).
 */
@Composable
fun HubLayout(
    hello: String, name: String, spoken: String, date: String, asleep: Boolean, avatar: @Composable () -> Unit,
    query: String, onQuery: (String) -> Unit,
    results: HubResults?, today: HubToday, apps: List<HubApp>, onAddApp: () -> Unit, emptyText: String?,
    refreshing: Boolean, onRefresh: () -> Unit,
    arrival: HubArrival? = null,
    bell: @Composable () -> Unit = {},
) {
    val c = MaterialTheme.colorScheme
    val room = MaterialTheme.room
    val reduced = arrival?.reduced ?: false
    val now: () -> Float = arrival?.elapsed ?: { HubEntrance.DONE }
    // search results arrive row after row each time a new answer is drawn
    val resultsKey = results?.takeIf { !it.searching }?.let { r -> r.query + "|" + r.groups.joinToString(",") { g -> g.key + ":" + g.rows.size } }
    val resultsClock = rememberHubClock(resultsKey, arrival != null && resultsKey != null, HubEntrance.resultsEnd(results?.groups?.sumOf { it.rows.size } ?: 0))
    val resultsNow = { resultsClock.value }
    SystemBarIcons(darkStatus = room.onPaint.luminance() < 0.5f, darkNavigation = !c.isDark)
    BoxWithConstraints(Modifier.fillMaxSize().background(room.paint).testTag("hub")) {
        val insets = WindowInsets.safeDrawing.asPaddingValues()
        val dir = LocalLayoutDirection.current
        val page = maxHeight
        val wide = maxWidth >= WideFrom
        val gutter = if (wide) 48.dp else 20.dp
        val side = Modifier.padding(start = gutter + insets.calculateStartPadding(dir), end = gutter + insets.calculateEndPadding(dir)).widthIn(max = MaxContent).fillMaxWidth()
        OwnWingRefresh(refreshing, onRefresh, Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).testTag("hub.list"), horizontalAlignment = Alignment.CenterHorizontally) {
                CompositionLocalProvider(LocalContentColor provides room.onPaint) {
                    Column(side.padding(top = insets.calculateTopPadding() + 2.dp)) {
                        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).arrive { HubEntrance.topRow(now(), reduced) }, verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.offset(x = (-4).dp)) { OwnWingMark(36.dp) }
                            Spacer(Modifier.weight(1f))
                            bell()
                            Box(Modifier.padding(start = 4.dp)) { avatar() }
                        }
                        Box {
                            Column(Modifier.padding(end = if (wide) 356.dp else 0.dp, bottom = if (wide) 40.dp else SectionGap)) {
                                Text(
                                    date, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.padding(top = 4.dp).arrive { HubEntrance.date(now(), reduced) },
                                )
                                Greeting(if (wide) listOf(spoken) else listOf(hello, name), spoken, if (wide) 0.dp else OwenRoom, Modifier.padding(top = 4.dp).arrive { HubEntrance.greeting(now(), reduced) })
                                Box(Modifier.padding(top = 14.dp)) {
                                    SearchField(query, onQuery, Modifier.arrive { HubEntrance.search(now(), reduced) }.testTag("hub.search"))
                                    if (!wide) Owen(asleep, 62.dp, Modifier.align(Alignment.TopEnd).padding(end = 4.dp).arrive { HubEntrance.owen(now(), reduced) })
                                }
                            }
                            // his feet just over the sheet's edge
                            if (wide) Owen(asleep, 190.dp, Modifier.align(Alignment.BottomEnd).arrive { HubEntrance.owen(now(), reduced) })
                        }
                    }
                }
                val surface = c.surface
                Column(
                    Modifier.fillMaxWidth().heightIn(min = page * 0.6f).drawBehind {
                        // past its end too: a short page is sheet to the bottom, and pulling it uncovers no other colour
                        drawRoundRect(surface, Offset.Zero, Size(size.width, size.height + page.toPx() * 2), CornerRadius(SheetCorner.toPx()))
                    }.padding(top = 20.dp, bottom = 28.dp + insets.calculateBottomPadding()),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Column(side) {
                        if (results != null) {
                            Column(Modifier.widthIn(max = 720.dp)) { Results(results, resultsNow, reduced) }
                            return@Column
                        }
                        val library = @Composable { m: Modifier -> HubLibrary(apps, onAddApp, emptyText, wide, m) { i -> Modifier.arrive { HubEntrance.app(i, now(), reduced) } } }
                        if (wide && today.next != null) Row(horizontalArrangement = Arrangement.spacedBy(56.dp)) {
                            library(Modifier.weight(1f))
                            Today(today, Modifier.width(344.dp).arrive { HubEntrance.today(now(), reduced) })
                        } else {
                            library(Modifier.fillMaxWidth())
                            if (today.next != null) Today(today, Modifier.padding(top = SectionGap).arrive { HubEntrance.today(now(), reduced) })
                        }
                    }
                }
            }
        }
    }
}

/** What the first name leaves free for Owen beside it, on a phone. */
private val OwenRoom = 104.dp

/** Owen with the key, his feet on the top edge of what he is aligned to; asleep at night. A picture: no words, no tap. */
@Composable
private fun Owen(asleep: Boolean, height: Dp, modifier: Modifier) {
    val flip = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1f else 1f
    // the drawings end 10 of their 430 units (460 asleep) under his feet
    Box(modifier.offset(y = -height * 0.972f).height(0.dp).wrapContentHeight(Alignment.Top, unbounded = true).graphicsLayer { scaleX = flip }.clearAndSetSemantics {}) {
        if (asleep) Image(painterResource(R.drawable.flock_owen_sleep), null, Modifier.height(height)) else OwenWithKey(height)
    }
}

/** A part of the sheet: its heading, and what stands at the end of it. */
@Composable
internal fun HubHeading(text: String, end: @Composable () -> Unit = {}) {
    // large text: what stands at the end goes under the heading
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, itemVerticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.heightIn(min = 48.dp).padding(end = 12.dp), contentAlignment = Alignment.CenterStart) {
            Text(text, style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.semantics { heading() })
        }
        end()
    }
}

/** What the search found, app after app, or that it found nothing. */
@Composable
private fun Results(results: HubResults, now: () -> Float, reduced: Boolean) {
    val c = MaterialTheme.colorScheme
    if (results.searching) { Note(t("android.hub.searching", "Searching…")); return }
    if (results.groups.isEmpty()) EmptyState(
        t("android.hub.no_results_for", "No results for “{query}”", mapOf("query" to results.query)), bird = Bird.Think,
        modifier = Modifier.padding(top = SectionGap).arrive { HubEntrance.resultRow(0, now(), reduced) },
    )
    var first = 0
    results.groups.forEach { g ->
        val base = first
        first += g.rows.size
        ResultGroup(g, Modifier.arrive { HubEntrance.resultRow(base, now(), reduced).copy(rise = 0f) }.testTag("hub.results.${g.key}")) { i ->
            Modifier.arrive { HubEntrance.resultRow(base + i, now(), reduced) }
        }
    }
    if (results.unavailable.isNotEmpty()) Text(
        t("android.hub.not_searched", "Not searched: {apps}", mapOf("apps" to results.unavailable.joinToString(", "))),
        style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, modifier = Modifier.padding(top = 16.dp, start = 16.dp, end = 16.dp),
    )
}

/** One part arriving: its [frame] read while drawing (only the layer changes, nothing is composed again); taps go through. */
private fun Modifier.arrive(frame: () -> Arrive): Modifier = graphicsLayer {
    val f = frame()
    alpha = f.alpha
    translationY = f.rise.dp.toPx()
    scaleX = f.scale
    scaleY = f.scale
}

/** The greeting, a line of the page each, shrinking to stay on one line (down to 28 sp); the last leaves [clear] at its end. */
@Composable
private fun Greeting(lines: List<String>, spoken: String, clear: Dp, modifier: Modifier) {
    val most = if (lines.size == 1) 64.sp else 44.sp
    val big = MaterialTheme.typography.displayMedium.merge(
        TextStyle(
            color = LocalContentColor.current, fontSize = most, lineHeight = 1.05.em,
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
            platformStyle = PlatformTextStyle(includeFontPadding = false),
        ),
    )
    val size = TextAutoSize.StepBased(minFontSize = 28.sp, maxFontSize = most, stepSize = 1.sp)
    Column(modifier.testTag("hub.greeting").clearAndSetSemantics { contentDescription = spoken; heading() }) {
        lines.forEachIndexed { i, line -> BasicText(line, Modifier.fillMaxWidth().padding(end = if (i == lines.lastIndex) clear else 0.dp), style = big, maxLines = 1, autoSize = size) }
    }
}

/** The search: a full-width 56 dp field of the sheet's colour on the paint; the magnifier at the start, a clear button once typed in. */
@Composable
private fun SearchField(query: String, onQuery: (String) -> Unit, modifier: Modifier) {
    val c = MaterialTheme.colorScheme
    val text = MaterialTheme.typography.bodyLarge.copy(color = c.onSurface)
    val label = t("android.hub.search", "Search your apps")
    Row(
        modifier.widthIn(max = 560.dp).heightIn(min = 56.dp).clip(CircleShape).background(c.surface).padding(start = 18.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Sym.Search, null, tint = c.onSurfaceVariant, modifier = Modifier.size(24.dp))
        BasicTextField(
            query, onQuery, Modifier.weight(1f).semantics { contentDescription = label }, textStyle = text, singleLine = true, cursorBrush = SolidColor(c.primary),
            decorationBox = { field ->
                Box(Modifier.heightIn(min = 56.dp).padding(start = 12.dp), contentAlignment = Alignment.CenterStart) {
                    if (query.isEmpty()) Text(label, style = text, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
            },
        )
        if (query.isNotEmpty()) IconButton(onClick = { onQuery("") }) { Icon(Sym.Close, t("android.bars.clear", "Clear"), tint = c.onSurfaceVariant) }
    }
}

/** Today: what's next, large, on its app's piece in ink; then the rest of the day as tiles. */
@Composable
private fun Today(today: HubToday, modifier: Modifier) {
    val next = today.next ?: return
    val ink = Brand.ink.day
    val c = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    Column(modifier.fillMaxWidth().testTag("hub.today")) {
        HubHeading(t("android.hub.today", "Today"))
        val source = remember { MutableInteractionSource() }
        val down by source.collectIsPressedAsState()
        val scale by animateFloatAsState(if (down) 0.97f else 1f, MaterialTheme.motionScheme.fastSpatialSpec(), label = "card-press")
        val words = @Composable { m: Modifier ->
            Column(m) {
                Text(t("android.hub.next", "Next"), style = type.bodyMedium, color = ink)
                Text(next.title, style = type.titleMedium, color = ink, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (next.subtitle != null) Text(next.subtitle, style = type.bodySmall, color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        val time = @Composable { Text(next.time, style = type.headlineLarge.merge(TextStyle(fontFeatureSettings = "tnum")), color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        val card = Modifier.fillMaxWidth().graphicsLayer { scaleX = scale; scaleY = scale }.clip(CardShape).background(next.piece)
            .clickable(source, indication = LocalIndication.current, role = Role.Button, onClick = next.open).padding(horizontal = 16.dp, vertical = 14.dp).testTag("hub.today.next")
        // large text: the time under the words
        if (LocalDensity.current.fontScale >= 1.5f) Column(card) { words(Modifier); time() }
        else Row(card, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) { words(Modifier.weight(1f)); time() }
        if (today.rest.isNotEmpty()) Column(Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            today.rest.forEachIndexed { i, l ->
                OwnWingRow(l.title, value = l.time, supporting = l.subtitle, icon = { l.mark(36.dp) }, onClick = l.open, shape = segmentShape(i == 0, i == today.rest.lastIndex), modifier = Modifier.testTag("hub.today.${l.key}"))
            }
        }
        if (today.more > 0) Text(
            t("android.hub.more_today", "{n, plural, one {# more today} other {# more today}}", mapOf("n" to today.more)),
            style = type.bodyMedium, color = c.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp, start = 16.dp),
        )
    }
}

@Composable
private fun Note(text: String) {
    Text(text, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(top = SectionGap, start = 16.dp, end = 16.dp))
}

/** One app's hits: its logo and name, then the rows as tiles. */
@Composable
private fun ResultGroup(g: HubResultGroup, modifier: Modifier, rowArrive: (Int) -> Modifier) {
    val c = MaterialTheme.colorScheme
    Column(modifier.padding(top = SectionGap)) {
        Row(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            g.mark(24.dp)
            Text(g.name, style = MaterialTheme.typography.titleSmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            g.rows.forEachIndexed { i, r ->
                OwnWingRow(
                    r.title, supporting = r.subtitle, icon = { Thumb(r.thumb, r.key) { g.mark(36.dp) } }, onClick = r.open,
                    shape = segmentShape(i == 0, i == g.rows.lastIndex), modifier = rowArrive(i).testTag("hub.result.${r.key}"),
                )
            }
        }
    }
}

/** A hit's thumbnail, 36 dp; its app's mark until (or unless) it loads. */
@Composable
private fun Thumb(load: (suspend () -> ImageBitmap?)?, key: String, fallback: @Composable () -> Unit) {
    val bitmap by produceState<ImageBitmap?>(null, key) { value = load?.let { runCatching { it() }.getOrNull() } }
    val shown = bitmap
    if (shown == null) fallback()
    else Image(shown, null, contentScale = ContentScale.Crop, modifier = Modifier.size(36.dp).clip(MaterialTheme.shapes.small))
}
