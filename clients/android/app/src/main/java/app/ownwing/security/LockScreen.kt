package app.ownwing.security

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.ownwing.core.t
import app.ownwing.ui.BrandCookie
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

/** The lock's page: the OwnWing cookie, a `displaySmall` title and a full-width Unlock button at the bottom; the prompt itself is the system's. */
@Composable
fun LockContent(title: String, reason: String, onUnlock: () -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxSize().background(p.surface).clickable(enabled = false) {}.safeDrawingPadding().padding(24.dp).testTag("lock"),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.weight(1f).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically)) {
            BrandCookie(136.dp)
            Text(title, style = MaterialTheme.typography.displaySmallEmphasized, color = p.onSurface, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 20.dp))
            Text(reason, style = MaterialTheme.typography.bodyLarge, color = p.onSurfaceVariant, textAlign = TextAlign.Center)
        }
        Button(
            onClick = onUnlock, shapes = ButtonDefaults.shapes(),
            modifier = Modifier.fillMaxWidth().heightIn(min = ButtonDefaults.MediumContainerHeight),
            contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight),
        ) {
            Icon(Sym.Fingerprint, null, Modifier.size(ButtonDefaults.iconSizeFor(ButtonDefaults.MediumContainerHeight)))
            Text(t("android.lock.unlock", "Unlock"), Modifier.padding(start = 8.dp), style = MaterialTheme.typography.titleMedium)
        }
    }
}
