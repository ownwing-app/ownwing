package app.ownwing.scan

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat

/**
 * The phone's camera app takes a picture into the [Uri] (`TakePicture`). The app declares `CAMERA` (the adaptive
 * `scanner` draws the camera itself), and Android refuses `ACTION_IMAGE_CAPTURE` to an app that declares it without
 * holding it: so the permission is asked first, and the camera app opens once it's given. [onResult] is false when the person
 * cancels or refuses; [onNoCamera] runs (then `onResult(false)`) where no camera app answers.
 */
@Composable
fun rememberTakePicture(onNoCamera: () -> Unit = {}, onResult: (Boolean) -> Unit): (Uri) -> Unit {
    val context = LocalContext.current
    val result by rememberUpdatedState(onResult)
    val none by rememberUpdatedState(onNoCamera)
    var pending by remember { mutableStateOf<Uri?>(null) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> result(ok) }
    fun shoot(uri: Uri) {
        try { camera.launch(uri) } catch (_: ActivityNotFoundException) { none(); result(false) }
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        val uri = pending ?: return@rememberLauncherForActivityResult
        pending = null
        if (granted) shoot(uri) else result(false)
    }
    return { uri ->
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) shoot(uri)
        else { pending = uri; permission.launch(Manifest.permission.CAMERA) }
    }
}
