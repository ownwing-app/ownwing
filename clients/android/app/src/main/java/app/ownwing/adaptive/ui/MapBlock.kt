package app.ownwing.adaptive.ui

import app.ownwing.ui.isDark
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.fillMaxHeight
import app.ownwing.core.t
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.ownwing.adaptive.MapMath
import app.ownwing.adaptive.doc.Block
import app.ownwing.core.Http
import okhttp3.Interceptor
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.module.http.HttpRequestUtil
import org.maplibre.android.style.expressions.Expression
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource

/** The install's own basemap: Photos' `/map/` (tiles, fonts, sprites) with this phone's Photos session; the phone never asks a third party. */
class Basemap(val baseUrl: String, val headers: () -> Map<String, String>)

private class Pin(val item: Any?, val lat: Double, val lon: Double, val title: String, val color: Color)

/**
 * `map` (README § 4.3): MapLibre on the install's basemap, or a plain plate that places the pins by
 * latitude and longitude where the install has none (and in a preview). Each pin is also an
 * accessibility action of the map, so TalkBack and a switch reach it.
 */
@Composable
fun MapBlock(b: Block, ctx: Ctx) {
    val p = palette()
    val accent = ctx.host.accent ?: p.primary
    val list = ctx.p(b, "pins") as? List<*> ?: emptyList<Any?>()
    val pins = list.mapIndexedNotNull { i, item ->
        val c = ctx.child("item" to item, "index" to i.toDouble())
        val lat = c.p(b, "lat") as? Double ?: return@mapIndexedNotNull null
        val lon = c.p(b, "lon") as? Double ?: return@mapIndexedNotNull null
        Pin(item, lat, lon, c.str(b, "title") ?: "", c.color(b, "color", p, accent)!!)
    }
    val center = ctx.p(b, "center") as? Map<*, *>
    val cLat = center?.get("lat") as? Double ?: pins.firstOrNull()?.lat ?: 0.0
    val cLon = center?.get("lon") as? Double ?: pins.firstOrNull()?.lon ?: 0.0
    val zoom = (ctx.num(b, "zoom") ?: 11.0).coerceIn(0.0, 20.0)
    val height = (ctx.num(b, "height") ?: 240.0).dp
    val basemap = ctx.host.basemap
    val onPin = rememberUpdatedState { i: Int -> ctx.run(b["onPin"], mapOf("event" to mapOf("item" to pins[i].item))) }
    // the frame's own `height` is the map's: each pin is also an action of the map for TalkBack and a switch
    val actions = pins.mapIndexed { i, pin -> CustomAccessibilityAction(pin.title) { onPin.value(i); true } }
    val label = t("android.adaptive.map", "Map, {n, plural, one {# place} other {# places}}", mapOf("n" to pins.size))
    Box(Modifier.fillMaxWidth().then(if (ctx.p(b, "height") == null) Modifier.height(height) else Modifier.fillMaxHeight()).clip(RoundedCornerShape(16.dp)).background(p.surfaceContainer).semantics { contentDescription = label; customActions = actions }) {
        if (basemap != null && !isPreview()) {
            GlMap(basemap, pins, center != null, cLat, cLon, zoom, p.isDark) { onPin.value(it) }
        } else {
            val box = MapMath.box(pins.map { it.lat to it.lon }, cLat, cLon)
            BoxWithConstraints(Modifier.fillMaxSize().clearAndSetSemantics { }) {
                val r = 14.dp
                for ((i, pin) in pins.withIndex()) {
                    val (fx, fy) = MapMath.plate(pin.lat, pin.lon, box)
                    Box(Modifier.offset(maxWidth * fx.toFloat() - r, maxHeight * fy.toFloat() - r).size(r * 2).clip(CircleShape).background(pin.color).clickable { onPin.value(i) }, contentAlignment = Alignment.Center) {
                        Icon(AdaptiveIcons.of("location"), null, tint = Color.White, modifier = Modifier.size(16.dp))
                    }
                }
            }
        }
    }
}

private const val PINS = "adaptive-pins"

@Composable
private fun GlMap(basemap: Basemap, pins: List<Pin>, centered: Boolean, cLat: Double, cLon: Double, zoom: Double, dark: Boolean, onPin: (Int) -> Unit) {
    val ctx = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val view = remember {
        MapLibre.getInstance(ctx)
        session(basemap)
        MapView(ctx).also { it.onCreate(null) }
    }
    DisposableEffect(lifecycle) {
        val watch = LifecycleEventObserver { _, e ->
            when (e) {
                Lifecycle.Event.ON_START -> view.onStart()
                Lifecycle.Event.ON_RESUME -> view.onResume()
                Lifecycle.Event.ON_PAUSE -> view.onPause()
                Lifecycle.Event.ON_STOP -> view.onStop()
                else -> {}
            }
        }
        lifecycle.addObserver(watch)
        onDispose { lifecycle.removeObserver(watch); view.onPause(); view.onStop(); view.onDestroy() }
    }
    val key = pins.joinToString("|") { "${it.lat},${it.lon},${it.color.toArgb()}" }
    DisposableEffect(key, dark, centered, cLat, cLon, zoom) {
        var forget: () -> Unit = {}
        view.getMapAsync { map ->
            map.uiSettings.isRotateGesturesEnabled = false
            map.uiSettings.isTiltGesturesEnabled = false
            map.setStyle(Style.Builder().fromJson(style(ctx, basemap, dark))) { style ->
                style.addSource(GeoJsonSource(PINS, geoJson(pins)))
                style.addLayer(
                    CircleLayer(PINS, PINS).withProperties(
                        PropertyFactory.circleRadius(9f),
                        PropertyFactory.circleColor(Expression.toColor(Expression.get("color"))),
                        PropertyFactory.circleStrokeColor("#FFFFFF"),
                        PropertyFactory.circleStrokeWidth(2f),
                    ),
                )
                if (centered || pins.size <= 1) map.moveCamera(CameraUpdateFactory.newCameraPosition(CameraPosition.Builder().target(LatLng(cLat, cLon)).zoom(zoom).build()))
                else {
                    val box = MapMath.box(pins.map { it.lat to it.lon }, cLat, cLon)
                    map.moveCamera(CameraUpdateFactory.newLatLngBounds(LatLngBounds.from(box.n + 0.002, box.e + 0.002, box.s - 0.002, box.w - 0.002), 60))
                }
                val click = org.maplibre.android.maps.MapLibreMap.OnMapClickListener { at ->
                    val hit = map.queryRenderedFeatures(map.projection.toScreenLocation(at), PINS).firstOrNull()?.getNumberProperty("i")?.toInt()
                    if (hit != null) { onPin(hit); true } else false
                }
                map.addOnMapClickListener(click)
                forget = { map.removeOnMapClickListener(click) }
            }
        }
        onDispose { forget() }
    }
    AndroidView(factory = { view }, modifier = Modifier.fillMaxSize())
}

/** The map's requests to the basemap's server carry the phone's session for it. */
private fun session(basemap: Basemap) {
    val host = Http.parseAddress(basemap.baseUrl)
    HttpRequestUtil.setOkHttpClient(
        Http.client.newBuilder().addInterceptor(Interceptor { chain ->
            val req = chain.request()
            if (host == null || req.url.host != host.host || req.url.port != host.port) chain.proceed(req)
            else chain.proceed(req.newBuilder().apply { for ((k, v) in basemap.headers()) header(k, v) }.build())
        }).build(),
    )
}

/** The web's style (assets/map, generated from the same basemap) pointed at this install. */
private fun style(ctx: Context, basemap: Basemap, dark: Boolean): String {
    val json = ctx.assets.open(if (dark) "map/style-dark.json" else "map/style-light.json").bufferedReader().use { it.readText() }
    return json.replace("{photos}", basemap.baseUrl.trimEnd('/'))
}

private fun geoJson(pins: List<Pin>): String = pins.withIndex().joinToString(",", "{\"type\":\"FeatureCollection\",\"features\":[", "]}") { (i, p) ->
    "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[${p.lon},${p.lat}]},\"properties\":{\"i\":$i,\"color\":\"${MapMath.hex(p.color.toArgb())}\"}}"
}
