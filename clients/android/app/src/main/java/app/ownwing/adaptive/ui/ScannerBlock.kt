package app.ownwing.adaptive.ui

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.SystemClock
import android.provider.Settings
import android.util.Size
import android.view.HapticFeedbackConstants
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.AspectRatioStrategy
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.FilledIconToggleButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size as GSize
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.ownwing.adaptive.Barcode
import app.ownwing.adaptive.ScanOnce
import app.ownwing.adaptive.doc.Block
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Whether the screen a block is drawn in is the one in front: false for a screen under a sheet. Set by [AdaptiveApp];
 * the `scanner` stops its camera while it is false (README § 4.13).
 */
val LocalScreenInFront = compositionLocalOf { true }

/** Only one scanner runs the camera at a time: the first one drawn (README § 4.13). */
private object CameraClaim {
    var owner by mutableStateOf<Any?>(null)
}

private enum class Cam { ASKING, ON, DENIED, NONE }

private const val DEFAULT_HEIGHT = 280.0
/** At most 8 reads a second. */
private const val READ_EVERY_MS = 125L

/**
 * `scanner` (README § 4.13, revision 5): the back camera drawn in the screen (CameraX: a `Preview` in a `PreviewView`, an
 * `ImageAnalysis` keeping the latest frame), each frame read by ZXing (no Play services: the app is on F-Droid) and passed
 * through [Barcode.normalize]; a code is reported once while it stays in view ([ScanOnce]): `bind` set, a success haptic,
 * TalkBack says "Scanned <code>", `onScan` runs with `event: {code, format}`. Where the camera can't run (no camera, refused,
 * a preview) the block's `fallback` is drawn instead, else a plate saying why.
 */
@Composable
fun ScannerBlock(b: Block, ctx: Ctx, modifier: Modifier) {
    val context = LocalContext.current
    val preview = isPreview()
    val canAsk = LocalActivityResultRegistryOwner.current != null
    val hasCamera = remember(preview) { !preview && context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY) }
    if (!hasCamera || !canAsk) { Unavailable(b, ctx, modifier, denied = false); return }

    var cam by remember { mutableStateOf(if (granted(context)) Cam.ON else Cam.ASKING) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> cam = if (ok) Cam.ON else Cam.DENIED }
    // the phones ask when the block first appears
    LaunchedEffect(Unit) { if (cam == Cam.ASKING) ask.launch(Manifest.permission.CAMERA) }
    // back from Settings with the camera allowed
    val lifecycle = LocalLifecycleOwner.current
    DisposableEffect(lifecycle) {
        val watch = LifecycleEventObserver { _, e -> if (e == Lifecycle.Event.ON_RESUME && (cam == Cam.ASKING || cam == Cam.DENIED) && granted(context)) cam = Cam.ON }
        lifecycle.lifecycle.addObserver(watch)
        onDispose { lifecycle.lifecycle.removeObserver(watch) }
    }
    if (cam == Cam.DENIED || cam == Cam.NONE) { Unavailable(b, ctx, modifier, denied = cam == Cam.DENIED); return }

    // the camera runs while the block is drawn, its screen in front, and no other scanner holds it
    val me = remember { Any() }
    val wants = cam == Cam.ON && LocalScreenInFront.current
    val owner = CameraClaim.owner
    LaunchedEffect(wants, owner) {
        if (wants && owner == null) CameraClaim.owner = me
        else if (!wants && owner === me) CameraClaim.owner = null
    }
    DisposableEffect(Unit) { onDispose { if (CameraClaim.owner === me) CameraClaim.owner = null } }
    val running = wants && owner === me

    val hint = hintOf(b, ctx)
    Frame(b, ctx, modifier) {
        Box(sized(b, ctx).clip(shapeOf(b, ctx) ?: MaterialTheme.shapes.large)) {
            when {
                cam == Cam.ASKING -> Plate(hint, t("android.adaptive.scanner.use_camera", "Use the camera") to { ask.launch(Manifest.permission.CAMERA) })
                !running && owner != null && owner !== me -> Plate(hint, null)
                else -> CameraView(b, ctx, hint, running) { cam = Cam.NONE }
            }
        }
    }
}

private fun granted(context: Context) = ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

/** The `hint`: the document's, or the renderer's own words; an empty one draws nothing. */
@Composable
private fun hintOf(b: Block, ctx: Ctx): String =
    if (b.has("hint")) ctx.str(b, "hint") ?: "" else t("android.adaptive.scanner.hint", "Point the camera at a barcode")

/** The preview's size: the block's `height` (set by [Frame]) or 280 dp, the parent's width. */
private fun sized(b: Block, ctx: Ctx): Modifier =
    Modifier.fillMaxWidth().then(if (ctx.p(b, "height") == null) Modifier.height(DEFAULT_HEIGHT.dp) else Modifier.fillMaxHeight())

/** No camera, or the person refused it: the block's `fallback`, else a plate saying why. */
@Composable
private fun Unavailable(b: Block, ctx: Ctx, modifier: Modifier, denied: Boolean) {
    val fb = b.block("fallback")
    if (fb != null) { RenderBlock(fb, ctx, modifier); return }
    val context = LocalContext.current
    Frame(b, ctx, modifier) {
        Box(sized(b, ctx).clip(shapeOf(b, ctx) ?: MaterialTheme.shapes.large)) {
            if (denied) Plate(
                t("android.adaptive.scanner.denied", "Allow the camera in Settings to scan"),
                t("android.adaptive.scanner.open_settings", "Open Settings") to {
                    runCatching {
                        context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                    }
                },
                tonal = true,
            ) else Plate(t("android.adaptive.scanner.none", "The camera isn't available"), null)
        }
    }
}

/** The `surface2` plate with the barcode glyph, a line and maybe a button. */
@Composable
private fun Plate(message: String, action: Pair<String, () -> Unit>?, tonal: Boolean = false) {
    val p = palette()
    Column(
        Modifier.fillMaxSize().background(p.surfaceContainerHigh).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(AdaptiveIcons.of("barcode"), null, tint = p.onSurfaceVariant, modifier = Modifier.size(36.dp))
        if (message.isNotEmpty()) Text(message, color = p.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
        if (action != null) {
            if (tonal) FilledTonalButton(onClick = action.second) { Text(action.first) }
            else Button(onClick = action.second) { Text(action.first) }
        }
    }
}

/** The camera itself: the preview cropped to fill, the viewfinder, the hint and the torch. */
@Composable
private fun CameraView(b: Block, ctx: Ctx, hint: String, running: Boolean, failed: () -> Unit) {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycle = LocalLifecycleOwner.current
    val formats = Barcode.formatsOf(ctx.p(b, "formats"))
    val formatsKey = formats.joinToString(",")
    val paused = ctx.bool(b, "paused")
    val torchAllowed = ctx.bool(b, "torch", true)
    // what the analysis thread reads without restarting the camera
    val pausedFlag = remember { AtomicBoolean(false) }
    val busy = remember { AtomicBoolean(false) }
    SideEffect { pausedFlag.set(paused) }
    val latest by rememberUpdatedState(b to ctx)
    val fail by rememberUpdatedState(failed)
    val report: (Barcode.Scanned) -> Unit = remember {
        { s ->
            val (blk, c) = latest
            view.performHapticFeedback(if (android.os.Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.VIRTUAL_KEY)
            @Suppress("DEPRECATION") view.announceForAccessibility(t("android.adaptive.scanner.scanned", "Scanned {code}", mapOf("code" to s.code)))
            c.str(blk, "bind")?.let { c.model.state.set(it, s.code) }
            val actions = blk["onScan"]
            if (actions == null) busy.set(false)
            else {
                val r = c.runner()
                c.host.launch { try { r.run(actions, mapOf("event" to mapOf("code" to s.code, "format" to s.format))) } finally { busy.set(false) } }
            }
        }
    }
    val previewView = remember {
        PreviewView(context).apply {
            scaleType = PreviewView.ScaleType.FILL_CENTER
            // a TextureView: clipped to the block's corners like any other view
            implementationMode = PreviewView.ImplementationMode.COMPATIBLE
        }
    }
    var camera by remember { mutableStateOf<Camera?>(null) }
    var torchOn by remember { mutableStateOf(false) }

    DisposableEffect(running, formatsKey, lifecycle) {
        if (!running) return@DisposableEffect onDispose { }
        var gone = false
        val main = ContextCompat.getMainExecutor(context)
        val executor = Executors.newSingleThreadExecutor()
        val reader = ZxingReader(formats)
        val once = ScanOnce()
        var lastRead = 0L
        val preview = Preview.Builder().setResolutionSelector(upTo(1920, 1080)).build().also { it.setSurfaceProvider(previewView.surfaceProvider) }
        val analysis = ImageAnalysis.Builder()
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
            .setResolutionSelector(upTo(1280, 720))
            .build()
        analysis.setAnalyzer(executor) { image ->
            try {
                val now = SystemClock.elapsedRealtime()
                if (now - lastRead >= READ_EVERY_MS) {
                    lastRead = now
                    val read = reader.read(image)
                    val codes = listOfNotNull(read?.let { Barcode.normalize(it.first, it.second, formats) })
                    // detection goes on while paused or busy: it keeps the code in view from being reported again
                    val hit = once.frame(codes, now, !pausedFlag.get() && !busy.get())
                    if (hit != null) {
                        busy.set(true)
                        main.execute { if (gone) busy.set(false) else report(hit) }
                    }
                }
            } catch (_: RuntimeException) {
                // a frame that fails to read is skipped
            } finally {
                image.close()
            }
        }
        var provider: ProcessCameraProvider? = null
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            if (gone) return@addListener
            try {
                val p = future.get().also { provider = it }
                if (!p.hasCamera(CameraSelector.DEFAULT_BACK_CAMERA)) { fail(); return@addListener }
                camera = p.bindToLifecycle(lifecycle, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
            } catch (_: Exception) {
                fail()
            }
        }, main)
        onDispose {
            gone = true
            provider?.unbind(preview, analysis)
            analysis.clearAnalyzer()
            executor.shutdown()
            camera = null
            torchOn = false
        }
    }

    val label = listOf(t("android.adaptive.scanner.label", "Barcode scanner"), hint).filter { it.isNotEmpty() }.joinToString(", ")
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        Box(Modifier.fillMaxSize().clearAndSetSemantics { contentDescription = label }) {
            AndroidView(factory = { previewView }, modifier = Modifier.fillMaxSize())
            Viewfinder(paused)
            if (hint.isNotEmpty()) {
                Text(
                    hint, color = Color.White, style = MaterialTheme.typography.labelLarge, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center,
                    modifier = Modifier.align(Alignment.BottomCenter).padding(16.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.55f)).padding(horizontal = 16.dp, vertical = 8.dp),
                )
            }
        }
        val cam = camera
        if (torchAllowed && cam != null && cam.cameraInfo.hasFlashUnit()) {
            FilledIconToggleButton(
                checked = torchOn,
                onCheckedChange = { on -> cam.cameraControl.enableTorch(on); torchOn = on },
                colors = IconButtonDefaults.filledIconToggleButtonColors(
                    containerColor = Color.Black.copy(alpha = 0.45f), contentColor = Color.White,
                    checkedContainerColor = Color.White, checkedContentColor = Color.Black,
                ),
                modifier = Modifier.align(Alignment.TopEnd).padding(12.dp),
            ) { Icon(if (torchOn) Sym.FlashlightOn else Sym.FlashlightOff, t("android.adaptive.scanner.torch", "Torch")) }
        }
    }
}

/** The rounded viewfinder frame over a light scrim; dimmer while `paused`. */
@Composable
private fun Viewfinder(paused: Boolean) {
    Canvas(Modifier.fillMaxSize()) {
        val w = size.width * 0.78f
        val h = minOf(size.height * 0.55f, w * 0.62f)
        val topLeft = Offset((size.width - w) / 2, (size.height - h) / 2 - size.height * 0.04f)
        val r = CornerRadius(20.dp.toPx())
        val hole = Path().apply {
            fillType = PathFillType.EvenOdd
            addRect(androidx.compose.ui.geometry.Rect(Offset.Zero, size))
            addRoundRect(RoundRect(topLeft.x, topLeft.y, topLeft.x + w, topLeft.y + h, r))
        }
        drawPath(hole, Color.Black.copy(alpha = if (paused) 0.45f else 0.25f))
        drawRoundRect(Color.White.copy(alpha = if (paused) 0.45f else 0.95f), topLeft, GSize(w, h), r, style = Stroke(3.dp.toPx()))
    }
}

private fun upTo(w: Int, h: Int) = ResolutionSelector.Builder()
    .setAspectRatioStrategy(AspectRatioStrategy.RATIO_16_9_FALLBACK_AUTO_STRATEGY)
    .setResolutionStrategy(ResolutionStrategy(Size(w, h), ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER))
    .build()

/**
 * ZXing's readers limited to the block's formats, on the frame's luminance (the Y plane); a 1D code is also tried a
 * quarter turn round (bars upright on a phone held up are sideways to its sensor).
 */
private class ZxingReader(formats: List<String>) {
    private val all = reader(formats)
    private val oneD = formats.filter { it in ONE_D }.takeIf { it.isNotEmpty() }?.let { reader(it) }
    private var y = ByteArray(0)
    private var turned = ByteArray(0)

    /** The text and the document's format name of a code in [image], or null. */
    fun read(image: ImageProxy): Pair<String, String>? {
        val plane = image.planes[0]
        val buf = plane.buffer
        buf.rewind()
        val stride = plane.rowStride
        val width = image.width
        val height = image.height
        if (y.size < stride * height) y = ByteArray(stride * height)
        buf.get(y, 0, minOf(buf.remaining(), y.size))
        decode(all, PlanarYUVLuminanceSource(y, stride, height, 0, 0, width, height, false))?.let { return it }
        val r = oneD ?: return null
        if (turned.size < width * height) turned = ByteArray(width * height)
        for (row in 0 until height) {
            val from = row * stride
            val col = height - 1 - row
            for (x in 0 until width) turned[x * height + col] = y[from + x]
        }
        return decode(r, PlanarYUVLuminanceSource(turned, height, width, 0, 0, height, width, false))
    }

    private fun decode(reader: MultiFormatReader, source: LuminanceSource): Pair<String, String>? = try {
        val result = reader.decodeWithState(BinaryBitmap(HybridBinarizer(source)))
        NAMES[result.barcodeFormat]?.let { result.text to it }
    } catch (_: ReaderException) {
        null
    } finally {
        reader.reset()
    }

    companion object {
        val FORMATS = mapOf(
            "ean13" to BarcodeFormat.EAN_13, "ean8" to BarcodeFormat.EAN_8, "upca" to BarcodeFormat.UPC_A, "upce" to BarcodeFormat.UPC_E,
            "code128" to BarcodeFormat.CODE_128, "code39" to BarcodeFormat.CODE_39, "code93" to BarcodeFormat.CODE_93, "itf" to BarcodeFormat.ITF,
            "codabar" to BarcodeFormat.CODABAR, "qr" to BarcodeFormat.QR_CODE, "dataMatrix" to BarcodeFormat.DATA_MATRIX, "pdf417" to BarcodeFormat.PDF_417,
            "aztec" to BarcodeFormat.AZTEC,
        )
        val NAMES = FORMATS.entries.associate { (k, v) -> v to k }
        val ONE_D = setOf("ean13", "ean8", "upca", "upce", "code128", "code39", "code93", "itf", "codabar")

        fun reader(formats: List<String>) = MultiFormatReader().apply {
            setHints(mapOf(DecodeHintType.POSSIBLE_FORMATS to formats.mapNotNull { FORMATS[it] }))
        }
    }
}
