package app.ownwing.photos.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.ownwing.core.t
import app.ownwing.photos.formatCoordinates
import app.ownwing.photos.parseCoordinates
import app.ownwing.photos.setPlace
import app.ownwing.ui.Button
import app.ownwing.ui.isDark
import app.ownwing.ui.room
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource

/**
 * Where it was taken (the iPhone's `PlaceSheet`): tap the install's own map, or paste coordinates;
 * or remove the place. One photo or a selection ([ids]); [onDone] runs after a change.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlacePickerSheet(model: PhotosModel, ids: List<Long>, onDone: () -> Unit, onDismiss: () -> Unit) {
    val p = MaterialTheme.colorScheme
    val ctx = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var text by remember { mutableStateOf("") }
    var hadPlace by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var mapRef by remember { mutableStateOf<MapLibreMap?>(null) }
    val spot = parseCoordinates(text)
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
        view.onStart(); view.onResume()
        onDispose { lifecycle.removeObserver(watch); view.onPause(); view.onStop(); view.onDestroy() }
    }
    LaunchedEffect(Unit) {
        if (ids.size == 1) runCatching { model.api.asset(ids[0]) }.getOrNull()?.let { a ->
            if (a.lat != null && a.lon != null) { hadPlace = true; text = formatCoordinates(a.lat, a.lon) }
        }
    }
    val dot = MaterialTheme.room.let { it.paint.toArgb() to it.onPaint.toArgb() }
    DisposableEffect(Unit) {
        view.getMapAsync { map ->
            map.uiSettings.isRotateGesturesEnabled = false
            map.uiSettings.isTiltGesturesEnabled = false
            map.setMinZoomPreference(1.0)
            val start = parseCoordinates(text)
            map.cameraPosition = CameraPosition.Builder().target(start?.let { LatLng(it.first, it.second) } ?: LatLng(30.0, 0.0)).zoom(if (start != null) 11.0 else 1.5).build()
            map.setStyle(Style.Builder().fromJson(mapStyle(ctx, model, p.isDark))) { style ->
                style.addSource(GeoJsonSource("pick"))
                style.addLayer(CircleLayer("pick", "pick").withProperties(PropertyFactory.circleRadius(9f), PropertyFactory.circleColor(dot.first), PropertyFactory.circleStrokeColor(dot.second), PropertyFactory.circleStrokeWidth(3f)))
                mapRef = map
            }
            map.addOnMapClickListener { at -> text = formatCoordinates(at.latitude, at.longitude); true }
        }
        onDispose { }
    }
    LaunchedEffect(spot, mapRef) {
        val map = mapRef ?: return@LaunchedEffect
        val style = map.style ?: return@LaunchedEffect
        val src = style.getSourceAs<GeoJsonSource>("pick") ?: return@LaunchedEffect
        src.setGeoJson(spot?.let { "{\"type\":\"Point\",\"coordinates\":[${it.second},${it.first}]}" } ?: "{\"type\":\"FeatureCollection\",\"features\":[]}")
        if (spot != null && map.cameraPosition.zoom < 3) map.animateCamera(CameraUpdateFactory.newLatLngZoom(LatLng(spot.first, spot.second), 9.0))
    }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 28.dp), verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(10.dp)) {
            Text(t("android.photos.where_taken", "Where it was taken"), color = p.onSurface, style = MaterialTheme.typography.titleLarge)
            Text(t("android.photos.tap_the_map", "Tap the map, or paste coordinates from any map app."), color = p.onSurfaceVariant)
            AndroidView(factory = { view }, modifier = Modifier.fillMaxWidth().height(280.dp))
            OutlinedTextField(text, { text = it }, label = { Text(t("android.photos.coordinates", "Coordinates")) }, placeholder = { Text(t("android.photos.coordinates_hint", "45.5019, -73.5674 (paste from a map)")) }, modifier = Modifier.fillMaxWidth(), singleLine = true)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.SpaceBetween) {
                if (hadPlace || ids.size > 1) TextButton(enabled = !busy, onClick = {
                    busy = true
                    model.act { try { model.api.setPlace(ids, null, null).let { model.bump(); model.say(t("android.photos.removed_place", "Removed place"), it.batch) }; onDone() } finally { busy = false } }
                }) { Text(t("android.photos.remove_the_place", "Remove the place"), color = MaterialTheme.colorScheme.error) }
                else Text("")
                Button(enabled = spot != null && !busy, onClick = {
                    val s = spot ?: return@Button
                    busy = true
                    model.act { try { model.api.setPlace(ids, s.first, s.second).let { model.bump(); model.say(t("android.photos.new_place", "New place"), it.batch) }; onDone() } finally { busy = false } }
                }) { Text(t("android.photos.save", "Save")) }
            }
        }
    }
}
