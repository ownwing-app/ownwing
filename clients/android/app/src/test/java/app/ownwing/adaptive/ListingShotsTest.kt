package app.ownwing.adaptive

import android.graphics.BitmapFactory
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.adaptive.expr.AndroidCldr
import app.ownwing.adaptive.expr.CldrHolder
import app.ownwing.adaptive.expr.NumberOptions
import app.ownwing.adaptive.model.EnvStore
import app.ownwing.adaptive.model.ExtensionInfo
import app.ownwing.adaptive.model.Phase
import app.ownwing.adaptive.model.ScreenModel
import app.ownwing.adaptive.ui.AccessoryHost
import app.ownwing.adaptive.ui.AdaptiveScreen
import app.ownwing.adaptive.ui.ImageLoader
import app.ownwing.adaptive.ui.LocalPreview
import app.ownwing.adaptive.ui.ScreenHostImpl
import app.ownwing.ui.MarkImage
import app.ownwing.ui.MonogramMark
import app.ownwing.ui.OwnWingTheme
import java.io.File
import java.time.Instant
import java.util.Base64
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test

/**
 * The listing's Android pictures (tools/scripts/app-listing/): an extension's answers recorded once on its demo
 * data, drawn with no server. It reads build/listing/recording.json (the app-listing tool writes it there; without it
 * the test is skipped) and takes each picture whose platform is android, as the app shows it: the screen at its
 * address, the accessory over it, the extension's colour, the clock where the answers were recorded.
 */
object ListingShots {
    private val file = File("build/listing/recording.json")
    val present get() = file.isFile

    private fun open(path: String, info: ExtensionInfo, routes: Map<String, String>, now: String, timeZone: String): ScreenModel {
        val env = EnvStore(Fixtures.env + mapOf("now" to now, "timeZone" to timeZone, "app" to linkedMapOf("id" to info.id, "name" to info.name, "color" to info.color))).also { it.ticking = false }
        val m = ScreenModel(path, info, FakeTransport(routes), null, env, CoroutineScope(SupervisorJob() + Dispatchers.Default))
        runBlocking {
            m.load()
            var waited = 0
            while (m.phase is Phase.Loading && waited < 5000) { delay(20); waited += 20 }
            if (m.phase is Phase.Ready) m.awaitFirstValues()
        }
        return m
    }

    fun take(p: Paparazzi, dark: Boolean) {
        CldrHolder.cldr = try { AndroidCldr().also { it.formatNumber(1.0, NumberOptions(), "en-US") } } catch (_: Throwable) { Icu4jCldr() }
        val rec = Json.parseToJsonElement(file.readText()).jsonObject
        val ext = rec["app"]!!.jsonObject
        val id = ext["id"]!!.jsonPrimitive.content
        val name = ext["name"]?.jsonPrimitive?.contentOrNull ?: id
        val hex = ext["color"]?.jsonPrimitive?.contentOrNull ?: "#1068F0"
        val color = Color(0xFF000000 or hex.removePrefix("#").toLong(16))
        val mark = ext["mark"]?.jsonPrimitive?.contentOrNull?.let { Base64.getDecoder().decode(it) }?.let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() }
        val info = ExtensionInfo(id, name, hex, emptyMap())
        val now = Instant.ofEpochMilli(rec["now"]!!.jsonPrimitive.long).toString()
        val tz = rec["timeZone"]?.jsonPrimitive?.contentOrNull ?: "Europe/Paris"
        val answers = (rec["routes"] as JsonObject).mapValues { (_, v) -> v.jsonObject }
        val routes = answers.filterValues { "body" in it }.mapValues { (_, v) -> v["body"].toString() }
        // the recorded pictures, loaded before a screen is drawn: a snapshot is one frame and waits for none
        val pictures = FakeTransport(emptyMap()).also { t -> t.images = answers.filterValues { "base64" in it }.mapValues { (_, v) -> Base64.getDecoder().decode(v["base64"]!!.jsonPrimitive.content) } }
        runBlocking { pictures.images.keys.forEach { ImageLoader.load(it, pictures) } }
        val accessoryPath = rec["accessory"]?.jsonPrimitive?.contentOrNull
        rec["shots"]!!.jsonArray.map { it.jsonObject }.filter { it["platform"]?.jsonPrimitive?.content == "android" }.forEach { shot ->
            val n = shot["n"]!!.jsonPrimitive.int
            val model = open(shot["screen"]!!.jsonPrimitive.content, info, routes, now, tz)
            val accessory = accessoryPath?.let { path ->
                open(path, info, routes, now, tz).let { m ->
                    AccessoryHost(m, ScreenHostImpl(m, CoroutineScope(Dispatchers.Unconfined), NoNav, NoEnv, name, SnackbarHostState(), File(System.getProperty("java.io.tmpdir"))))
                }
            }
            FrameBudget.main.newFrame()
            // an ambient screen is dark by default; the light picture is it switched to light
            app.ownwing.adaptive.ui.AmbientLook.set(id, !dark)
            p.snapshot("store_${n}_${if (dark) "dark" else "light"}") {
                OwnWingTheme(if (dark) "dark" else "light", seed = color, mark = { h -> if (mark != null) MarkImage(mark, h) else MonogramMark(name, hex, h) }) {
                    CompositionLocalProvider(LocalPreview provides true) {
                        AdaptiveScreen(model, NoNav, NoEnv, name, isRoot = true, inSheet = false, onClose = {}, accessory = accessory)
                    }
                }
            }
        }
    }
}

class ListingShotsTest {
    @get:Rule val light = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)

    @Test fun light() {
        assumeTrue("no recording in build/listing/", ListingShots.present)
        ListingShots.take(light, false)
    }
}

class ListingDarkShotsTest {
    @get:Rule val dark = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)

    @Test fun dark() {
        assumeTrue("no recording in build/listing/", ListingShots.present)
        ListingShots.take(dark, true)
    }
}
