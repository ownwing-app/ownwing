package app.ownwing.app

import androidx.compose.animation.core.EaseOut
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.ownwing.core.t
import app.ownwing.ui.AppCard
import app.ownwing.ui.OwnWingRefresh
import app.ownwing.ui.PressCard
import app.ownwing.ui.isDark
import app.ownwing.ui.symbols.Sym

/** An app card's mark on Home. */
val TileMark: Dp = 44.dp

/** An app on Home: [mark] is its 44 dp squircle; [dimmed] while it can't be used yet (it still opens). */
class HubTile(val key: String, val name: String, val dimmed: Boolean, val open: () -> Unit, val mark: @Composable () -> Unit)

/** Today's Next card: the first event still to come, else the first reminder due; [time] is `3:00 PM`, `All day`, `Overdue` or `Today`. */
class HubNext(val key: String, val mark: @Composable (Dp) -> Unit, val time: String, val title: String, val subtitle: String?, val open: () -> Unit)

/** A count card (Calendar's events today, Reminders' due): its app's [name] and [mark], the [count] and its [caption]; a tap opens the app. */
class HubCount(val key: String, val name: String, val mark: @Composable (Dp) -> Unit, val count: Int, val caption: String, val open: () -> Unit)

/** Today as Home draws it: Next and up to two count cards. */
class HubToday(val next: HubNext?, val counts: List<HubCount>) {
    val isEmpty: Boolean get() = next == null && counts.isEmpty()
}

/** A hit: [thumb] loads its picture (null: its app's mark stands in). */
class HubResultRow(val key: String, val title: String, val subtitle: String?, val thumb: (suspend () -> ImageBitmap?)?, val open: () -> Unit)

/** One app's hits, headed by its [mark] (a squircle, drawn at the size asked) and [name]. */
class HubResultGroup(val key: String, val name: String, val mark: @Composable (Dp) -> Unit, val rows: List<HubResultRow>)

/** The search under way or answered: [unavailable] are the names of the apps that weren't searched. */
class HubResults(val query: String, val searching: Boolean, val groups: List<HubResultGroup>, val unavailable: List<String>)

private val MaxContent = 720.dp
private val Gutter = 20.dp
private val SectionGap = 28.dp
private val Gap = 10.dp
/** Today's count cards (Next is two of them and a gap: 234 dp). */
private val CardHeight = 112.dp
private val ListShape = RoundedCornerShape(20.dp)
private val FadeIn = tween<Float>(200, easing = EaseOut)

/** The accent the web and the iPhone fill Next and tint the glow with: OwnWing blue, lighter in dark (white text on both). */
private object HomeAccent {
    val light = Color(0xFF1068F0)
    val dark = Color(0xFF3D8BFF)
}

/**
 * Home's colours: the web's and the iPhone's grouped look from the scheme's roles. Light: a grey page with white
 * cards; dark: a near-black page with lifted cards. [accent] fills Next (the brand blue in both).
 */
private class HomeColors(val page: Color, val card: Color, val hairline: Color, val ink: Color, val ink2: Color, val accent: Color)

@Composable
private fun homeColors(): HomeColors {
    val c = MaterialTheme.colorScheme
    return if (c.isDark) HomeColors(c.surface, c.surfaceContainer, c.outlineVariant, c.onSurface, c.onSurfaceVariant, HomeAccent.dark)
    else HomeColors(c.surfaceContainer, c.surfaceContainerLowest, c.outlineVariant, c.onSurface, c.onSurfaceVariant, HomeAccent.light)
}

/**
 * Home's picture, drawn from plain data (the screenshots draw it without a server), the same as the web's and
 * the iPhone's (`.claude/skills/ownwing-design/references/home.md`): the date and the avatar, the greeting big on two
 * lines ([hello], then the [name]; read aloud as [spoken]), the search pill, then either the [results] or Today's bento
 * and the apps as cards in two groups ([workspace]: OwnWing's own; [more]: the extensions). One column at most
 * 720 dp wide, centred; app cards two to a row under 600 dp, three from 600.
 *
 * [arrival] plays the entrance (§ Arriving); null draws everything in place and still (the screenshots).
 */
@Composable
fun HubLayout(
    hello: String, name: String, spoken: String, date: String, avatar: @Composable () -> Unit,
    query: String, onQuery: (String) -> Unit,
    results: HubResults?, today: HubToday, workspace: List<HubTile>, more: List<HubTile>,
    refreshing: Boolean, onRefresh: () -> Unit,
    arrival: HubArrival? = null,
) {
    val k = homeColors()
    val reduced = arrival?.reduced ?: false
    val now: () -> Float = arrival?.elapsed ?: { HubEntrance.DONE }
    // search results arrive row after row each time a new answer is drawn
    val resultsKey = results?.takeIf { !it.searching }?.let { r -> r.query + "|" + r.groups.joinToString(",") { g -> g.key + ":" + g.rows.size } }
    val resultsClock = rememberHubClock(resultsKey, arrival != null && resultsKey != null, HubEntrance.resultsEnd(results?.groups?.sumOf { it.rows.size } ?: 0))
    val resultsNow = { resultsClock.value }
    BoxWithConstraints(Modifier.fillMaxSize().background(k.page).testTag("hub")) {
        val cols = if (maxWidth >= 600.dp) 3 else 2
        val insets = WindowInsets.safeDrawing.asPaddingValues()
        val dir = LocalLayoutDirection.current
        OwnWingRefresh(refreshing, onRefresh, Modifier.fillMaxSize()) {
            LazyColumn(
                Modifier.fillMaxSize().testTag("hub.list"),
                contentPadding = PaddingValues(
                    start = Gutter + insets.calculateStartPadding(dir), end = Gutter + insets.calculateEndPadding(dir),
                    top = insets.calculateTopPadding() + 12.dp, bottom = insets.calculateBottomPadding() + 24.dp,
                ),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                item(key = "top") {
                    // the glow sits behind the top row (it doesn't fade with it), the row itself arrives on its own layer
                    Box(Modifier.content().glow(now, reduced)) {
                    Row(Modifier.fillMaxWidth().arrive { HubEntrance.topRow(now(), reduced) }, verticalAlignment = Alignment.CenterVertically) {
                        Text(date, style = MaterialTheme.typography.bodyLarge.merge(TextStyle(fontSize = 15.sp, lineHeight = 20.sp)), color = k.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Box(Modifier.padding(start = 12.dp)) { avatar() }
                    }
                    }
                }
                item(key = "greeting") { Greeting(hello, name, spoken, k, Modifier.content().padding(top = 14.dp), now, reduced) }
                item(key = "search") {
                    SearchPill(query, onQuery, k, Modifier.content().padding(top = 22.dp).arrive { HubEntrance.search(now(), reduced) }.testTag("hub.search"))
                }
                if (results != null) {
                    if (results.searching) item(key = "searching") { Note(t("android.hub.searching", "Searching…"), k, Modifier.fadeIn(this)) }
                    else {
                        if (results.groups.isEmpty()) item(key = "none") {
                            Note(t("android.hub.no_results_for", "No results for “{query}”", mapOf("query" to results.query)), k, Modifier.fadeIn(this))
                        }
                        var first = 0
                        results.groups.forEach { g ->
                            val base = first
                            first += g.rows.size
                            item(key = "group-${g.key}") {
                                ResultGroup(g, k, Modifier.content().arrive { HubEntrance.resultRow(base, resultsNow(), reduced).copy(rise = 0f) }.testTag("hub.results.${g.key}")) { i ->
                                    Modifier.arrive { HubEntrance.resultRow(base + i, resultsNow(), reduced) }
                                }
                            }
                        }
                        if (results.unavailable.isNotEmpty()) item(key = "unavailable") {
                            Text(
                                t("android.hub.not_searched", "Not searched: {apps}", mapOf("apps" to results.unavailable.joinToString(", "))),
                                style = SmallHead.copy(fontWeight = FontWeight.Normal), color = k.ink2,
                                modifier = Modifier.fadeIn(this).padding(top = 16.dp, start = 12.dp, end = 12.dp),
                            )
                        }
                    }
                } else {
                    if (!today.isEmpty) {
                        item(key = "today-title") { Title(t("android.hub.today", "Today"), k, Modifier.content().arrive { HubEntrance.title(HubEntrance.TODAY_AT, now(), reduced) }) }
                        item(key = "today") { TodayBento(today, k, Modifier.content().testTag("hub.today"), now, reduced) }
                    }
                    if (workspace.isEmpty() && more.isEmpty()) item(key = "no-apps") {
                        Text(
                            t("android.hub.no_apps", "No apps yet. Your OwnWing admin chooses which apps you get."),
                            style = MaterialTheme.typography.bodyMedium, color = k.ink2, modifier = Modifier.content().padding(top = SectionGap),
                        )
                    }
                    // two groups, each left out when empty: OwnWing's own apps, then the extensions; each title, then its
                    // cards in reading order, 40 ms apart, from 760 ms
                    var at = HubEntrance.APPS_AT
                    listOf("workspace" to (t("android.hub.workspace", "Workspace") to workspace), "more" to (t("android.hub.more_apps", "More apps") to more))
                        .forEach { (id, group) ->
                            val (title, tiles) = group
                            if (tiles.isEmpty()) return@forEach
                            val titleAt = at
                            item(key = "$id-title") { Title(title, k, Modifier.content().arrive { HubEntrance.title(titleAt, now(), reduced) }) }
                            tiles.chunked(cols).forEachIndexed { i, row ->
                                item(key = "$id-$i") {
                                    Row(Modifier.content().padding(top = if (i == 0) 0.dp else Gap), horizontalArrangement = Arrangement.spacedBy(Gap)) {
                                        row.forEachIndexed { j, tile ->
                                            val cardAt = titleAt + 40f * (i * cols + j + 1)
                                            AppCard(tile.name, tile.dimmed, tile.open, k.card, Modifier.weight(1f).arrive { HubEntrance.card(cardAt, now(), reduced) }.testTag("hub.tile.${tile.key}"), tile.mark)
                                        }
                                        repeat(cols - row.size) { Spacer(Modifier.weight(1f)) }
                                    }
                                }
                            }
                            at = titleAt + 40f * (tiles.size + 1)
                        }
                }
            }
        }
    }
}

/** Every part of Home sits in one column, at most 720 dp wide. */
private fun Modifier.content(): Modifier = widthIn(max = MaxContent).fillMaxWidth()

/** "Searching…", "No results" and the footer fade in (200 ms, ease-out; the system's animator scale turns it off). */
private fun Modifier.fadeIn(scope: LazyItemScope): Modifier {
    val self = this
    return with(scope) { self.animateItem(fadeInSpec = FadeIn, placementSpec = null, fadeOutSpec = null) }.content()
}

/** One part arriving: its [frame] read while drawing (only the layer changes, nothing is composed again); taps go through. */
private fun Modifier.arrive(frame: () -> Arrive): Modifier = graphicsLayer {
    val f = frame()
    alpha = f.alpha
    translationY = f.rise.dp.toPx()
    scaleX = f.scale
    scaleY = f.scale
}

/**
 * The accent glow behind the top of the page (§ Arriving): an ellipse of OwnWing blue (22 % light, 34 % dark at its
 * centre) filling a box from 20 dp outside the content's sides and 10 dp above the top row, 420 dp high, fading to
 * nothing at its edges; drawn from the top row, so it scrolls with the page.
 */
private fun Modifier.glow(now: () -> Float, reduced: Boolean): Modifier = composed {
    val dark = MaterialTheme.colorScheme.isDark
    val strength = if (dark) 0.34f else 0.22f
    drawBehind {
        val g = HubEntrance.glow(now(), reduced)
        if (g.alpha <= 0f) return@drawBehind
        val rx = size.width / 2f + 20.dp.toPx()
        val ry = 210.dp.toPx()
        val c = Offset(size.width / 2f, -10.dp.toPx() + ry)
        val blue = if (dark) HomeAccent.dark else HomeAccent.light
        withTransform({ scale(g.scale * rx / ry, g.scale, c) }) {
            drawCircle(
                Brush.radialGradient(0f to blue.copy(alpha = strength), 0.55f to blue.copy(alpha = strength * 0.5f), 1f to Color.Transparent, center = c, radius = ry),
                radius = ry, center = c, alpha = g.alpha,
            )
        }
    }
}

// Home's text sizes, each on the theme's style of its size so the brand font (and its optical size) comes with it
/** The small heads (Next, a count card's app, the results' apps) and the footer: 13 sp semibold. */
private val SmallHead: TextStyle @Composable get() = MaterialTheme.typography.labelLarge.merge(TextStyle(fontSize = 13.sp, lineHeight = 18.sp, fontWeight = FontWeight.SemiBold))
private val Caption: TextStyle @Composable get() = MaterialTheme.typography.bodyMedium.merge(TextStyle(fontSize = 13.sp, lineHeight = 17.sp, fontWeight = FontWeight.Normal))
private val CardTitle: TextStyle @Composable get() = MaterialTheme.typography.titleMedium.merge(TextStyle(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.SemiBold))
private val RowTitle: TextStyle @Composable get() = MaterialTheme.typography.bodyLarge.merge(TextStyle(fontSize = 16.sp, lineHeight = 21.sp))
private val RowSub: TextStyle @Composable get() = MaterialTheme.typography.bodyMedium.merge(TextStyle(fontSize = 14.sp, lineHeight = 19.sp))
/** The big numbers of the Today cards: 34 sp bold. */
private val BigNumber: TextStyle @Composable get() = MaterialTheme.typography.headlineLarge.merge(TextStyle(fontSize = 34.sp, lineHeight = 36.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.5).sp, fontFeatureSettings = "tnum"))

/** The greeting, 44 sp on two lines (the hour's greeting regular, the name bold), each shrinking to stay on one line (down to 28 sp). */
@Composable
private fun Greeting(hello: String, name: String, spoken: String, k: HomeColors, modifier: Modifier, now: () -> Float, reduced: Boolean) {
    // line height 1.05, nothing added around it: the two lines sit 46 sp apart as on the web and the iPhone
    val big = MaterialTheme.typography.displayMedium.merge(
        TextStyle(
            color = k.ink, fontSize = 44.sp, lineHeight = 1.05.em, letterSpacing = (-0.6).sp,
            platformStyle = androidx.compose.ui.text.PlatformTextStyle(includeFontPadding = false),
            lineHeightStyle = androidx.compose.ui.text.style.LineHeightStyle(androidx.compose.ui.text.style.LineHeightStyle.Alignment.Center, androidx.compose.ui.text.style.LineHeightStyle.Trim.None),
        ),
    )
    val size = TextAutoSize.StepBased(minFontSize = 28.sp, maxFontSize = 44.sp, stepSize = 1.sp)
    Column(modifier.testTag("hub.greeting").clearAndSetSemantics { contentDescription = spoken; heading() }) {
        // each line in a 46 dp slot (1.05 × 44): an auto-sized line keeps the font's own taller box, centred in its slot
        listOf(hello to FontWeight.Normal, name to FontWeight.Bold).forEachIndexed { i, (line, weight) ->
            Box(Modifier.fillMaxWidth().height(46.dp).wrapContentHeight(Alignment.CenterVertically, unbounded = true).arrive { HubEntrance.greetingLine(i, now(), reduced) }) {
                BasicText(line, style = big.copy(fontWeight = weight), maxLines = 1, autoSize = size)
            }
        }
    }
}

/** The search: one full-width pill, 48 dp, the card colour with a hairline; the magnifier at the start, a clear button once typed in. */
@Composable
private fun SearchPill(query: String, onQuery: (String) -> Unit, k: HomeColors, modifier: Modifier) {
    val text = MaterialTheme.typography.bodyLarge.merge(TextStyle(fontSize = 16.sp, lineHeight = 21.sp, color = k.ink))
    Row(
        modifier.height(48.dp).clip(CircleShape).background(k.card).border(Dp.Hairline, k.hairline, CircleShape).padding(start = 16.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Sym.Search, null, tint = k.ink2, modifier = Modifier.size(20.dp))
        Box(Modifier.weight(1f).padding(start = 10.dp), contentAlignment = Alignment.CenterStart) {
            if (query.isEmpty()) Text(t("android.hub.search", "Search your apps"), style = text, color = k.ink2, maxLines = 1)
            BasicTextField(query, onQuery, Modifier.fillMaxWidth(), textStyle = text, singleLine = true, cursorBrush = SolidColor(MaterialTheme.colorScheme.primary))
        }
        if (query.isNotEmpty()) {
            val clear = t("android.bars.clear", "Clear")
            Box(
                Modifier.size(24.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceContainerHighest).clickable { onQuery("") }.semantics { contentDescription = clear },
                contentAlignment = Alignment.Center,
            ) { Icon(Sym.Close, null, tint = k.ink2, modifier = Modifier.size(14.dp)) }
        }
    }
}

/** A section title: 20 sp bold, the primary label colour, sentence case, 12 dp above its cards. */
@Composable
private fun Title(text: String, k: HomeColors, modifier: Modifier) {
    Text(
        text, style = MaterialTheme.typography.titleLarge.merge(TextStyle(fontSize = 20.sp, lineHeight = 25.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.3).sp)), color = k.ink,
        maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = modifier.padding(top = SectionGap, bottom = 12.dp).semantics { heading() },
    )
}

/**
 * Today's bento: Next in the accent on the left, two rows tall, and the count cards on the right one above the other;
 * Next alone spans both columns in one row; without Next the counts sit side by side.
 */
@Composable
private fun TodayBento(today: HubToday, k: HomeColors, modifier: Modifier, now: () -> Float, reduced: Boolean) {
    val next = today.next
    val counts = today.counts
    // the cards arrive in order: Next, then Calendar, then Reminders
    val countIndex = if (next != null) 1 else 0
    when {
        next != null && counts.isEmpty() -> NextCard(next, k, wide = true, modifier = modifier.height(CardHeight).arrive { HubEntrance.todayCard(0, now(), reduced) })
        next != null -> Row(modifier.height(CardHeight * 2 + Gap), horizontalArrangement = Arrangement.spacedBy(Gap)) {
            NextCard(next, k, wide = false, modifier = Modifier.weight(1f).fillMaxHeight().arrive { HubEntrance.todayCard(0, now(), reduced) })
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Gap)) {
                counts.forEachIndexed { i, c ->
                    CountCard(c, countIndex + i, k, Modifier.fillMaxWidth().height(CardHeight).arrive { HubEntrance.todayCard(countIndex + i, now(), reduced) }, now, reduced)
                }
            }
        }
        else -> Row(modifier.height(CardHeight), horizontalArrangement = Arrangement.spacedBy(Gap)) {
            counts.forEachIndexed { i, c ->
                CountCard(c, i, k, Modifier.weight(1f).fillMaxHeight().arrive { HubEntrance.todayCard(i, now(), reduced) }, now, reduced)
            }
            if (counts.size == 1) Spacer(Modifier.weight(1f))
        }
    }
}

/** Next: the accent, white text; `Next` and the app's mark in a white chip at the top, the time big, the title and the subtitle at the bottom. */
@Composable
private fun NextCard(n: HubNext, k: HomeColors, wide: Boolean, modifier: Modifier) {
    val white = Color.White
    PressCard(n.open, k.accent, modifier.testTag("hub.today.next")) {
        Text(t("android.hub.next", "Next"), style = SmallHead, color = white.copy(alpha = 0.8f), modifier = Modifier.align(Alignment.TopStart))
        Box(Modifier.align(Alignment.TopEnd).size(32.dp).clip(CircleShape).background(white.copy(alpha = 0.2f)), contentAlignment = Alignment.Center) { n.mark(20.dp) }
        val title = @Composable {
            Text(n.title, style = CardTitle, color = white, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (n.subtitle != null) Text(n.subtitle, style = Caption, color = white.copy(alpha = 0.8f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (wide) Row(Modifier.align(Alignment.BottomStart), verticalAlignment = Alignment.Bottom) {
            Text(n.time, style = BigNumber, color = white, maxLines = 1)
            Column(Modifier.padding(start = 12.dp, bottom = 2.dp)) { title() }
        } else Column(Modifier.align(Alignment.BottomStart)) {
            Text(n.time, style = BigNumber, color = white, maxLines = 1, modifier = Modifier.padding(bottom = 4.dp))
            title()
        }
    }
}

/** A count card: the app's name and mark at the top, the count big (counting up as it arrives) and its caption at the bottom. */
@Composable
private fun CountCard(c: HubCount, index: Int, k: HomeColors, modifier: Modifier, now: () -> Float, reduced: Boolean) {
    PressCard(c.open, k.card, modifier.testTag("hub.today.${c.key}")) {
        Text(c.name, style = SmallHead, color = k.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.align(Alignment.TopStart).padding(end = 36.dp))
        Box(Modifier.align(Alignment.TopEnd)) { c.mark(28.dp) }
        Column(Modifier.align(Alignment.BottomStart)) {
            Text("${HubEntrance.count(c.count, HubEntrance.todayCardAt(index), now(), reduced)}", style = BigNumber, color = k.ink, maxLines = 1)
            Text(c.caption, style = Caption, color = k.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun Note(text: String, k: HomeColors, modifier: Modifier) {
    Text(text, style = RowTitle, color = k.ink2, textAlign = TextAlign.Center, modifier = modifier.padding(top = SectionGap, start = 16.dp, end = 16.dp))
}

/** A results group's head, 8 dp above its list: the app's 20 dp mark and its name. */
@Composable
private fun SmallHeadRow(text: String, k: HomeColors, lead: @Composable () -> Unit) {
    Row(Modifier.padding(start = 12.dp, end = 12.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        lead()
        Text(text, style = SmallHead, color = k.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/**
 * One inset grouped list: a single rounded card, its rows split by hairlines that start where the text does.
 * Each row: [lead] in a slot [leadWidth] wide, the title (and the subtitle) one line each.
 */
@Composable
private fun <T> GroupedList(items: List<T>, k: HomeColors, leadWidth: Dp, row: (T) -> GroupedRow, rowArrive: (Int) -> Modifier = { Modifier }, lead: @Composable (T) -> Unit) {
    val textStart = 16.dp + leadWidth + 13.dp
    Column(Modifier.fillMaxWidth().clip(ListShape).background(k.card)) {
        items.forEachIndexed { i, item ->
            val r = row(item)
            if (i > 0) HorizontalDivider(Modifier.padding(start = textStart), thickness = Dp.Hairline, color = k.hairline)
            Row(
                Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(onClick = r.open).testTag(r.tag).padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp).then(rowArrive(i)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.width(leadWidth), contentAlignment = Alignment.Center) { lead(item) }
                Column(Modifier.weight(1f).padding(start = 13.dp)) {
                    Text(r.title, style = RowTitle, color = k.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (r.subtitle != null) Text(r.subtitle, style = RowSub, color = k.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

private class GroupedRow(val title: String, val subtitle: String?, val tag: String, val open: () -> Unit)

@Composable
private fun ResultGroup(g: HubResultGroup, k: HomeColors, modifier: Modifier, rowArrive: (Int) -> Modifier) {
    Column(modifier.padding(top = SectionGap)) {
        SmallHeadRow(g.name, k) { g.mark(20.dp) }
        GroupedList(g.rows, k, 36.dp, { r -> GroupedRow(r.title, r.subtitle, "hub.result.${r.key}", r.open) }, rowArrive) { r -> Thumb(r.thumb, r.key) { g.mark(36.dp) } }
    }
}

/** A hit's thumbnail, 36 dp with 8 dp corners; its app's mark until (or unless) it loads. */
@Composable
private fun Thumb(load: (suspend () -> ImageBitmap?)?, key: String, fallback: @Composable () -> Unit) {
    val bitmap by produceState<ImageBitmap?>(null, key) { value = load?.let { runCatching { it() }.getOrNull() } }
    val shown = bitmap
    if (shown == null) fallback()
    else Image(shown, null, contentScale = ContentScale.Crop, modifier = Modifier.size(36.dp).clip(RoundedCornerShape(8.dp)))
}
