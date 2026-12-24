package app.ownwing.security

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.ui.Bird
import app.ownwing.ui.FloorScene
import app.ownwing.ui.InkButton
import app.ownwing.ui.MomentText
import app.ownwing.ui.SystemBarIcons
import app.ownwing.ui.isDark
import app.ownwing.ui.room
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch

/** Over the whole app while it is locked (Settings › App Lock): nothing behind it is drawn or tappable. */
@Composable
fun LockScreen(lock: AppLock) {
    if (!lock.locked) return
    val activity = LocalContext.current.activity()
    val scope = rememberCoroutineScope()
    val title = t("android.lock.title", "OwnWing is locked")
    val reason = t("android.lock.reason", "Unlock to open your apps.")
    fun unlock() {
        val a = activity ?: return
        scope.launch { if (AppLock.authenticate(a, title, reason)) lock.unlocked() }
    }
    LaunchedEffect(lock.locked) { unlock() }
    LockContent(title, reason, ::unlock)
}

/** The lock's page: Luna on her floor, what is locked and the one button; the prompt itself is the system's. */
@Composable
fun LockContent(title: String, reason: String, onUnlock: () -> Unit) {
    SystemBarIcons(darkStatus = !MaterialTheme.colorScheme.isDark, darkNavigation = MaterialTheme.room.onPaint.luminance() < 0.5f)
    FloorScene(Bird.Locked, Modifier.fillMaxSize().clickable(enabled = false) {}.testTag("lock"), level = 0.44f, birdHeight = 230.dp) {
        MomentText(title, reason)
        InkButton(t("android.lock.unlock", "Unlock"), onUnlock, Modifier.padding(top = 12.dp), icon = Sym.Fingerprint)
    }
}
