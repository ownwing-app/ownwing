package app.ownwing.adaptive.live

import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Build
import android.os.IBinder

/**
 * The focus sound of a live activity (README § 2.2 `sound`): noise or a soft tick made on the phone into an [AudioTrack],
 * in a media playback foreground service that holds the activity's ongoing notification while it plays. It asks for no
 * audio focus, so it mixes with what else plays. It stops when the timer is paused or ends, or the activity goes.
 */
class LiveSoundService : Service() {
    /** What to play: the extension, the sound, its volume, when a countdown ends, the notification to hold. */
    class Plan(val app: String, val kind: String, val volume: Double, val stopAt: Long?, val notificationId: Int, val notification: Notification)

    private var thread: Thread? = null
    @Volatile private var running = false
    private var plan: Plan? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val id = intent?.getStringExtra(LiveReceiver.EXTRA_APP)
        val next = id?.let { LiveCenter.get(this).soundPlan(it) }
        if (next == null) {
            // started for a plan that has gone since: a service started in the foreground must say so before it stops
            val held = plan
            if (held != null) hold(held)
            else {
                hold(Plan("", "", 0.0, null, NONE, Notification.Builder(this, LiveNotifications.CHANNEL_LIVE).setSmallIcon(app.ownwing.R.drawable.ic_live_timer).build()))
                stopForeground(STOP_FOREGROUND_REMOVE)
            }
            stopSelf()
            return START_NOT_STICKY
        }
        hold(next)
        val same = plan?.let { it.app == next.app && it.kind == next.kind && it.volume == next.volume } == true && running
        plan = next
        playing = next.app
        if (!same) { halt(); start(next) }
        return START_NOT_STICKY
    }

    private fun hold(p: Plan) {
        if (Build.VERSION.SDK_INT >= 29) startForeground(p.notificationId, p.notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        else startForeground(p.notificationId, p.notification)
    }

    private fun start(p: Plan) {
        running = true
        thread = Thread {
            val rate = 44_100
            val min = AudioTrack.getMinBufferSize(rate, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT)
            val track = try {
                AudioTrack.Builder()
                    .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
                    .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(rate).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                    .setBufferSizeInBytes(maxOf(min, 8192) * 2)
                    .setTransferMode(AudioTrack.MODE_STREAM)
                    .build()
            } catch (_: Exception) { running = false; return@Thread }
            val noise = Noise(p.kind, rate, System.nanoTime(), System.currentTimeMillis())
            val buf = ShortArray(2048)
            val volume = p.volume.toFloat().coerceIn(0f, 1f)
            var gain = 0f
            try {
                track.play()
                while (running) {
                    if (p.stopAt != null && System.currentTimeMillis() >= p.stopAt) break
                    noise.fill(buf)
                    // a one-second fade in, no click at the start
                    if (gain < 1f) for (i in buf.indices) { gain = minOf(1f, gain + 1f / rate); buf[i] = (buf[i] * gain).toInt().toShort() }
                    track.setVolume(volume)
                    if (track.write(buf, 0, buf.size) < 0) break
                }
            } catch (_: Exception) {
            } finally {
                runCatching { track.pause(); track.flush(); track.release() }
            }
            if (running) { running = false; stopSelf() }
        }.also { it.isDaemon = true; it.name = "ownwing-focus-sound"; it.start() }
    }

    private fun halt() {
        running = false
        thread?.join(500)
        thread = null
    }

    override fun onDestroy() {
        halt()
        val was = plan?.app
        plan = null
        if (playing == was) playing = null
        // the notification stays, as the activity's own again; then it is drawn for what is true now
        stopForeground(STOP_FOREGROUND_DETACH)
        if (was != null && was.isNotEmpty()) LiveCenter.get(this).render(was)
        super.onDestroy()
    }

    companion object {
        private const val NONE = 0x0FFE
        /** The extension whose sound plays now (one at a time). */
        @Volatile var playing: String? = null

        /** Starts (or changes) the sound of [id]. From the background Android may refuse it: then there is no sound. */
        fun play(context: Context, id: String) {
            val i = Intent(context, LiveSoundService::class.java).putExtra(LiveReceiver.EXTRA_APP, id)
            try { context.startForegroundService(i) } catch (_: Exception) {}
        }

        /** Stops the sound when it is [id]'s. */
        fun stop(context: Context, id: String) {
            if (playing == id) context.stopService(Intent(context, LiveSoundService::class.java))
        }
    }
}
