package app.ownwing.photos.backup

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.os.PowerManager
import android.provider.MediaStore
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import app.ownwing.photos.BackupConditions
import app.ownwing.photos.BackupGate
import app.ownwing.photos.BackupSettings
import java.util.concurrent.TimeUnit

/** What the phone can tell about right now (network, power), for [BackupGate]. */
fun backupConditions(context: Context, b: PhotosBackend, remembered: Boolean = true): BackupConditions {
    val cm = context.getSystemService(ConnectivityManager::class.java)
    val caps = cm.getNetworkCapabilities(cm.activeNetwork)
    val network = when {
        caps == null || !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) -> BackupConditions.Network.NONE
        caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> BackupConditions.Network.CELLULAR
        !caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) -> BackupConditions.Network.CELLULAR
        else -> BackupConditions.Network.WIFI
    }
    val battery = context.getSystemService(BatteryManager::class.java)
    return BackupConditions(
        network = network,
        charging = battery.isCharging,
        powerSave = context.getSystemService(PowerManager::class.java).isPowerSaveMode,
        access = hasMediaAccess(context),
        signedIn = b.signedIn,
        // what Photos answered last time: shown by the screens, but a pass still tries (the worker passes remembered = false)
        hasLibrary = !(remembered && b.backupPrefs.noLibrary),
        serverFull = remembered && b.backupPrefs.serverFull,
        serverReachable = !(remembered && b.backupPrefs.unreachable),
    )
}

fun hasMediaAccess(context: Context): Boolean {
    fun granted(p: String) = context.checkSelfPermission(p) == android.content.pm.PackageManager.PERMISSION_GRANTED
    return if (android.os.Build.VERSION.SDK_INT >= 33) granted(android.Manifest.permission.READ_MEDIA_IMAGES)
    else granted(android.Manifest.permission.READ_EXTERNAL_STORAGE)
}

/** Backs up the camera roll while the work window lasts (about nine minutes), then asks to be run again if photos remain. */
class BackupWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val b = PhotosBackend.get(applicationContext)
        val settings = b.backupPrefs.settings
        try {
            val gate = BackupGate.of(settings, backupConditions(applicationContext, b, remembered = false))
            if (!gate.canRun) return Result.success()
            val start = System.currentTimeMillis()
            val outcome = BackupEngine(b).run {
                !isStopped && System.currentTimeMillis() - start < WINDOW_MS &&
                    BackupGate.of(b.backupPrefs.settings, backupConditions(applicationContext, b, remembered = false)).canRun
            }
            return when (outcome) {
                is BackupEngine.Outcome.Finished -> if (outcome.sent > 0 && outcome.remaining > 0) Result.retry() else Result.success()
                is BackupEngine.Outcome.Stopped -> when (outcome.why) {
                    BackupEngine.Why.TIME_UP, BackupEngine.Why.OFFLINE -> Result.retry()
                    // SESSION_ENDED: the app is told (BackupStatus.health) and signs in to Photos again, then runs a pass
                    // ERROR: recorded for the Backup screen; the periodic pass tries again
                    else -> Result.success()
                }
            }
        } finally {
            BackupScheduler.watchCameraRoll(applicationContext, b.backupPrefs.settings)
        }
    }

    companion object { const val WINDOW_MS = 9 * 60 * 1000L }
}

/** WorkManager's side: a periodic pass, one at once on demand, and one when the camera roll changes. */
object BackupScheduler {
    private const val PERIODIC = "photos-backup-periodic"
    private const val NOW = "photos-backup-now"
    private const val WATCH = "photos-backup-watch"

    private fun constraints(s: BackupSettings) = Constraints.Builder()
        .setRequiredNetworkType(if (s.cellular) NetworkType.CONNECTED else NetworkType.UNMETERED)
        .setRequiresCharging(s.chargingOnly)
        .build()

    /** Turns the schedule on or off to follow the settings. */
    fun apply(context: Context, s: BackupSettings) {
        val wm = WorkManager.getInstance(context)
        if (!s.enabled) { wm.cancelUniqueWork(PERIODIC); wm.cancelUniqueWork(WATCH); wm.cancelUniqueWork(NOW); return }
        wm.enqueueUniquePeriodicWork(
            PERIODIC, ExistingPeriodicWorkPolicy.UPDATE,
            PeriodicWorkRequestBuilder<BackupWorker>(15, TimeUnit.MINUTES).setConstraints(constraints(s)).setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS).build(),
        )
        watchCameraRoll(context, s)
    }

    /** Runs a pass now (Settings › Back up now; the first run after turning it on). */
    fun runNow(context: Context, s: BackupSettings) {
        WorkManager.getInstance(context).enqueueUniqueWork(
            NOW, ExistingWorkPolicy.REPLACE,
            OneTimeWorkRequestBuilder<BackupWorker>().setConstraints(constraints(s)).setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS).build(),
        )
    }

    /** A new photo starts a pass: a one-time job triggered by the camera roll changing, renewed after each run. */
    fun watchCameraRoll(context: Context, s: BackupSettings) {
        if (!s.enabled) return
        val c = Constraints.Builder()
            .setRequiredNetworkType(if (s.cellular) NetworkType.CONNECTED else NetworkType.UNMETERED)
            .setRequiresCharging(s.chargingOnly)
            .addContentUriTrigger(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, true)
            .addContentUriTrigger(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true)
            .setTriggerContentUpdateDelay(10, TimeUnit.SECONDS)
            .setTriggerContentMaxDelay(2, TimeUnit.MINUTES)
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(WATCH, ExistingWorkPolicy.REPLACE, OneTimeWorkRequestBuilder<BackupWorker>().setConstraints(c).build())
    }
}
