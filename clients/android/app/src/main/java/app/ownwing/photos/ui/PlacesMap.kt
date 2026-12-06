package app.ownwing.photos.ui

import app.ownwing.ui.isDark
import androidx.compose.material3.MaterialTheme
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.BitmapFactory
import android.graphics.Paint
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.graphics.toArgb
import kotlinx.coroutines.launch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.ownwing.core.Http
import app.ownwing.core.t
import app.ownwing.photos.MapCluster
import app.ownwing.photos.MapPoint
import app.ownwing.photos.TimelineQuery
import okhttp3.Interceptor
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.module.http.HttpRequestUtil
import org.maplibre.android.style.expressions.Expression
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.layers.SymbolLayer
import org.maplibre.android.style.sources.GeoJsonSource
import kotlin.math.hypot

/**
 * Places' map: the install's own basemap, the one Photos' web draws (Protomaps tiles, fonts and
 * sprites from Photos' `/map/`, with this phone's Photos session), so a map view never leaves the
 * server. The style is the web's, generated into `assets/map/` by `clients/android/scripts/map-style.mjs`.
 * A server without the basemap shows the pins on a plain background.
 */
/** What the floating controls over the map do: zoom, and frame every photo again. */
class MapController {
    internal var map: MapLibreMap? = null
    internal var points: List<MapPoint> = emptyList()
    fun zoomIn() { map?.animateCamera(CameraUpdateFactory.zoomIn()) }
    fun zoomOut() { map?.animateCamera(CameraUpdateFactory.zoomOut()) }
    fun showAll() { map?.let { frame(it, points, animate = true) } }
}

@Composable
fun PlacesMap(model: PhotosModel, points: List<MapPoint>, controller: MapController, onPin: (MapCluster) -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val colors = MaterialTheme.colorScheme
    val badge = colors.primary.toArgb(); val badgeText = colors.onPrimary.toArgb(); val ring = colors.surface.toArgb(); val fill = colors.primaryContainer.toArgb()
    val dark = MaterialTheme.colorScheme.isDark
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val view = remember {
        MapLibre.getInstance(ctx)
        photosSession(model)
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
        onDispose {
            lifecycle.removeObserver(watch)
            view.onPause(); view.onStop(); view.onDestroy()
        }
    }
    DisposableEffect(points, dark) {
        var forget: () -> Unit = {}
        view.getMapAsync { map ->
            controller.map = map; controller.points = points
            map.uiSettings.isRotateGesturesEnabled = false
            map.uiSettings.isTiltGesturesEnabled = false
            map.setMinZoomPreference(1.0)
            map.setStyle(Style.Builder().fromJson(mapStyle(ctx, model, dark))) { style ->
                style.addSource(GeoJsonSource(PINS))
                style.addLayer(
                    SymbolLayer(PINS, PINS).withProperties(
                        PropertyFactory.iconImage(Expression.get("icon")),
                        PropertyFactory.iconAllowOverlap(true),
                        PropertyFactory.iconIgnorePlacement(true),
                    ),
                )
                var clusters = emptyList<MapCluster>()
                fun redraw() {
                    val box = map.projection.visibleRegion.latLngBounds
                    clusters = MapCluster.compute(points, box.center.latitude, box.center.longitude, box.latitudeSpan / 2, box.longitudeSpan / 2)
                    for (c in clusters) {
                        val icon = pinId(c)
                        if (style.getImage(icon) == null) {
                            style.addImage(icon, pin(c.count, null, badge, badgeText, ring, fill))
                            scope.launch {
                                val photo = runCatching { model.client.bytes(model.api.thumbPath(c.cover.key, app.ownwing.photos.PhotosAPI.Size.SMALL)) }.getOrNull()
                                    ?.let { BitmapFactory.decodeByteArray(it, 0, it.size) } ?: return@launch
                                if (style.isFullyLoaded) style.addImage(icon, pin(c.count, photo, badge, badgeText, ring, fill))
                            }
                        }
                    }
                    (style.getSource(PINS) as? GeoJsonSource)?.setGeoJson(geoJson(clusters))
                }
                frame(map, points)
                val idle = MapLibreMap.OnCameraIdleListener { if (style.isFullyLoaded) redraw() }
                val click = MapLibreMap.OnMapClickListener { at ->
                    val tap = map.projection.toScreenLocation(at)
                    val hit = clusters.minByOrNull { c -> map.projection.toScreenLocation(LatLng(c.lat, c.lon)).let { hypot((it.x - tap.x).toDouble(), (it.y - tap.y).toDouble()) } }
                        ?.takeIf { c -> map.projection.toScreenLocation(LatLng(c.lat, c.lon)).let { hypot((it.x - tap.x).toDouble(), (it.y - tap.y).toDouble()) } < 36 * ctx.resources.displayMetrics.density }
                        ?: return@OnMapClickListener false
                    if (hit.count <= 40 || (hit.n - hit.s) < 0.01) onPin(hit)
                    else map.animateCamera(CameraUpdateFactory.newLatLngBounds(LatLngBounds.from(hit.n + 0.001, hit.e + 0.001, hit.s - 0.001, hit.w - 0.001), 80))
                    true
                }
                map.addOnCameraIdleListener(idle)
                map.addOnMapClickListener(click)
                forget = { map.removeOnCameraIdleListener(idle); map.removeOnMapClickListener(click) }
                redraw()
            }
        }
        onDispose { forget() }
    }
    AndroidView(factory = { view }, modifier = Modifier.fillMaxSize())
}

private const val PINS = "photos-pins"

/** The map's requests to Photos carry this phone's Photos session, like every other call. */
internal fun photosSession(model: PhotosModel) {
    HttpRequestUtil.setOkHttpClient(
        Http.client.newBuilder().addInterceptor(Interceptor { chain ->
            val req = chain.request()
            val photos = model.client.baseUrl
            if (photos == null || req.url.host != photos.host || req.url.port != photos.port) chain.proceed(req)
            else chain.proceed(req.newBuilder().apply { for ((k, v) in model.client.authHeaders()) header(k, v) }.build())
        }).build(),
    )
}

/** The web's style (assets/map) pointed at this install's Photos. */
internal fun mapStyle(ctx: Context, model: PhotosModel, dark: Boolean): String {
    val json = ctx.assets.open(if (dark) "map/style-dark.json" else "map/style-light.json").bufferedReader().use { it.readText() }
    val photos = model.client.baseUrl?.toString()?.trimEnd('/') ?: return json
    return json.replace("{photos}", photos)
}

/** The whole set in view, once. */
private fun frame(map: MapLibreMap, points: List<MapPoint>, animate: Boolean = false) {
    val sample = points.take(2000)
    if (sample.isEmpty()) return
    var s = sample.minOf { it.lat }; var n = sample.maxOf { it.lat }
    var w = sample.minOf { it.lon }; var e = sample.maxOf { it.lon }
    if (n - s < 0.01) { s -= 0.005; n += 0.005 }
    if (e - w < 0.01) { w -= 0.005; e += 0.005 }
    val update = CameraUpdateFactory.newLatLngBounds(LatLngBounds.from(n, e, s, w), 80)
    if (animate) map.animateCamera(update) else map.moveCamera(update)
}

private fun geoJson(clusters: List<MapCluster>): String = clusters.joinToString(",", "{\"type\":\"FeatureCollection\",\"features\":[", "]}") { c ->
    "{\"type\":\"Feature\",\"geometry\":{\"type\":\"Point\",\"coordinates\":[${c.lon},${c.lat}]},\"properties\":{\"icon\":\"${pinId(c)}\"}}"
}

private fun pinId(c: MapCluster) = "pin-${c.cover.id}-${minOf(c.count, 1000)}"

/** A pin: the cover photo in a circle with a surface ring, a count badge at its corner when it holds more than one. */
private fun pin(count: Int, photo: Bitmap?, badge: Int, badgeText: Int, ring: Int, fill: Int): Bitmap {
    val size = 144
    val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    val c = Canvas(bmp)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    val cx = size / 2f; val cy = size * 0.55f; val r = size * 0.4f
    paint.color = ring
    c.drawCircle(cx, cy, r + 6f, paint)
    paint.color = fill
    c.drawCircle(cx, cy, r, paint)
    if (photo != null) {
        val side = minOf(photo.width, photo.height)
        val src = android.graphics.Rect((photo.width - side) / 2, (photo.height - side) / 2, (photo.width + side) / 2, (photo.height + side) / 2)
        val layer = c.saveLayer(cx - r, cy - r, cx + r, cy + r, null)
        c.drawCircle(cx, cy, r, paint)
        paint.xfermode = android.graphics.PorterDuffXfermode(android.graphics.PorterDuff.Mode.SRC_IN)
        c.drawBitmap(photo, src, android.graphics.RectF(cx - r, cy - r, cx + r, cy + r), paint)
        paint.xfermode = null
        c.restoreToCount(layer)
    }
    if (count > 1) {
        val bx = cx + r * 0.72f; val by = cy - r * 0.72f; val br = size * 0.17f
        paint.color = ring; c.drawCircle(bx, by, br + 5f, paint)
        paint.color = badge; c.drawCircle(bx, by, br, paint)
        paint.color = badgeText; paint.textAlign = Paint.Align.CENTER; paint.isFakeBoldText = true
        val text = if (count > 99) "99+" else "$count"
        paint.textSize = if (text.length > 2) br * 0.95f else br * 1.15f
        c.drawText(text, bx, by + paint.textSize / 3, paint)
    }
    return bmp
}
