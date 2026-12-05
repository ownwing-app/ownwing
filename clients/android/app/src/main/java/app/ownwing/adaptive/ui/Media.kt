package app.ownwing.adaptive.ui

import android.media.MediaPlayer
import android.net.Uri
import android.widget.MediaController
import android.widget.VideoView
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.Image
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.ownwing.adaptive.doc.Block
import app.ownwing.adaptive.net.MediaSource
import app.ownwing.core.t
import kotlinx.coroutines.delay

/**
 * `media` (README § 4.3): an image drawn; a video and audio played here with the platform's own
 * players (`VideoView`, `MediaPlayer`: no dependency), from the extension's address with its
 * session or from an `https://` one; a file opens its address. `autoplay` is always muted.
 */
@Composable
fun MediaBlock(b: Block, ctx: Ctx) {
    val kind = ctx.str(b, "kind") ?: "image"
    if (kind == "image") { ImageBlock(b, ctx, Modifier.fillMaxWidth().height(200.dp)); return }
    val src = ctx.str(b, "src") ?: ""
    val title = ctx.str(b, "title")
    val label = ctx.str(b, "alt") ?: title
    val source = if (kind == "video" || kind == "audio") ctx.host.transport.media(src) else null
    val sem = if (label != null) Modifier.semantics { contentDescription = label } else Modifier
    if (source == null) { MediaTile(kind, title ?: src.substringAfterLast('/'), ctx, sem) { if (src.startsWith("https://")) ctx.host.open(src) }; return }
    val autoplay = ctx.bool(b, "autoplay")
    val loop = ctx.bool(b, "loop")
    val controls = ctx.bool(b, "controls", true)
    if (kind == "video") VideoTile(source, ctx.str(b, "poster"), title, autoplay, loop, controls, ctx, sem)
    else AudioTile(source, title ?: src.substringAfterLast('/'), autoplay, loop, ctx, sem)
}

/** A tile with an icon and a title: what a file is, and what a player is where there is no player (a preview). */
@Composable
private fun MediaTile(kind: String, title: String, ctx: Ctx, modifier: Modifier, onClick: () -> Unit) {
    val p = palette()
    Row(modifier.fillMaxWidth().background(p.surfaceContainer, RoundedCornerShape(16.dp)).clickable { onClick() }.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(AdaptiveIcons.of(if (kind == "file") "doc" else "play"), null, tint = p.primary)
        Spacer(Modifier.width(10.dp))
        Text(title, color = p.onSurface, fontSize = 15.sp)
    }
}

@Composable
private fun PauseWithScreen(pause: () -> Unit) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(lifecycle) {
        val watch = LifecycleEventObserver { _, e -> if (e == Lifecycle.Event.ON_STOP) pause() }
        lifecycle.addObserver(watch)
        onDispose { lifecycle.removeObserver(watch) }
    }
}

@Composable
private fun VideoTile(source: MediaSource, poster: String?, title: String?, autoplay: Boolean, loop: Boolean, controls: Boolean, ctx: Ctx, modifier: Modifier) {
    val p = palette()
    if (isPreview()) { MediaTile("video", title ?: "", ctx, modifier) {}; return }
    var started by remember(source.url) { mutableStateOf(autoplay) }
    var failed by remember(source.url) { mutableStateOf(false) }
    var view by remember { mutableStateOf<VideoView?>(null) }
    PauseWithScreen { view?.pause() }
    Box(modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(16.dp)).background(Color.Black), contentAlignment = Alignment.Center) {
        if (started && !failed) {
            AndroidView(
                factory = { c ->
                    VideoView(c).also { v ->
                        view = v
                        v.setVideoURI(Uri.parse(source.url), source.headers)
                        if (controls) v.setMediaController(MediaController(c).also { it.setAnchorView(v) })
                        v.setOnPreparedListener { mp -> mp.isLooping = loop; if (autoplay) mp.setVolume(0f, 0f); v.start() }
                        v.setOnErrorListener { _, _, _ -> failed = true; true }
                    }
                },
                modifier = Modifier.fillMaxSize(),
                onRelease = { it.stopPlayback(); view = null },
            )
        } else {
            val bmp = rememberImage(poster, ctx.host.transport)
            if (bmp != null) Image(bmp, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            if (failed) Text(t("android.adaptive.media_error", "This video can't be played."), color = Color.White, fontSize = 14.sp, modifier = Modifier.padding(12.dp))
            else Box(Modifier.size(56.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.55f)).clickable(onClickLabel = t("android.adaptive.play", "Play")) { started = true }, contentAlignment = Alignment.Center) {
                Icon(AdaptiveIcons.of("play"), t("android.adaptive.play", "Play"), tint = Color.White, modifier = Modifier.size(32.dp))
            }
        }
    }
}

@Composable
private fun AudioTile(source: MediaSource, title: String, autoplay: Boolean, loop: Boolean, ctx: Ctx, modifier: Modifier) {
    val p = palette()
    if (isPreview()) { MediaTile("audio", title, ctx, modifier) {}; return }
    val context = LocalContext.current
    var ready by remember(source.url) { mutableStateOf(false) }
    var playing by remember(source.url) { mutableStateOf(false) }
    var failed by remember(source.url) { mutableStateOf(false) }
    var progress by remember(source.url) { mutableFloatStateOf(0f) }
    val player = remember(source.url) { MediaPlayer() }
    DisposableEffect(player) {
        try {
            player.setDataSource(context, Uri.parse(source.url), source.headers)
            player.isLooping = loop
            player.setOnPreparedListener { ready = true; if (autoplay) { it.setVolume(0f, 0f); it.start(); playing = true } }
            player.setOnCompletionListener { playing = false; progress = 0f }
            player.setOnErrorListener { _, _, _ -> failed = true; playing = false; true }
            player.prepareAsync()
        } catch (_: Exception) { failed = true }
        onDispose { runCatching { player.release() } }
    }
    PauseWithScreen { runCatching { if (player.isPlaying) { player.pause(); playing = false } } }
    LaunchedEffect(playing) {
        while (playing) { runCatching { progress = player.currentPosition / player.duration.coerceAtLeast(1).toFloat() }; delay(250) }
    }
    Row(modifier.fillMaxWidth().background(p.surfaceContainer, RoundedCornerShape(16.dp)).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        val word = if (playing) t("android.adaptive.pause", "Pause") else t("android.adaptive.play", "Play")
        Box(Modifier.size(40.dp).clip(CircleShape).background(ctx.host.accent ?: p.primary).clickable(enabled = ready, onClickLabel = word) {
            runCatching { if (player.isPlaying) { player.pause(); playing = false } else { player.start(); playing = true } }
        }, contentAlignment = Alignment.Center) {
            Icon(AdaptiveIcons.of(if (playing) "pause" else "play"), word, tint = inkOnAccent(ctx.host.accent ?: p.primary))
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(if (failed) t("android.adaptive.media_error_audio", "This audio can't be played.") else title, color = p.onSurface, fontSize = 15.sp, fontWeight = FontWeight.Medium)
            Spacer(Modifier.height(6.dp))
            androidx.compose.material3.LinearWavyProgressIndicator(progress = { progress }, Modifier.fillMaxWidth(), color = ctx.host.accent ?: p.primary)
        }
    }
}
