package app.ownwing.security

import android.content.Context
import android.content.ContextWrapper
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import app.ownwing.ui.BrandCookie
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import app.ownwing.app.AppModel
import app.ownwing.app.sentence
import app.ownwing.core.OwnWingID
import app.ownwing.core.enrollStepUpKey
import app.ownwing.core.stepUp
import app.ownwing.core.t
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * How the app answers "is this really its person, now?" (OwnWing ID's step-up, the iPhone's
 * `OwnWingStepUp`): one request at a time; [StepUpHost] shows the fingerprint prompt, or the
 * passcode where this phone has no key, and answers with a 60-second OwnWing token for the audience.
 */
class StepUpCoordinator {
    class Request(val audience: String, val reason: String) {
        val result = CompletableDeferred<String>()
    }

    var request by mutableStateOf<Request?>(null)
        private set
    private val one = Mutex()

    /** A step-up token for [audience] (a module's client id, or `ownwing-id`); [BiometricCancelled] when the person backs out. */
    suspend fun token(audience: String, reason: String): String = one.withLock {
        val r = Request(audience, reason)
        request = r
        try {
            r.result.await()
        } finally {
            request = null
        }
    }
}

internal tailrec fun Context.activity(): FragmentActivity? = when (this) {
    is FragmentActivity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/** Over everything: the step-up prompt while one is asked for. */
@Composable
fun StepUpHost(app: AppModel) {
    val req = app.stepUp.request ?: return
    val activity = LocalContext.current.activity()
    var passcode by remember(req) { mutableStateOf(false) }
    var note by remember(req) { mutableStateOf<String?>(null) }
    LaunchedEffect(req) {
        val account = app.keyAccount
        if (activity == null || account == null || !app.stepUpKey.has(account) || !app.stepUpKey.canUseBiometrics()) {
            passcode = true
            return@LaunchedEffect
        }
        try {
            val token = app.ownwingID.stepUp(req.audience) { msg ->
                app.stepUpKey.sign(
                    activity, account, msg,
                    t("android.stepup.title", "Confirm it's you"), req.reason, t("android.stepup.use_passcode", "Use passcode"),
                )
            }
            req.result.complete(token)
        } catch (e: BiometricCancelled) {
            passcode = true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            note = e.sentence
            passcode = true
        }
    }
    if (passcode) PasscodeStepUp(app, req, note)
}

@Composable
private fun PasscodeStepUp(app: AppModel, req: StepUpCoordinator.Request, note: String?) {
    val scope = rememberCoroutineScope()
    var passcode by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var needCode by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    ModalBottomSheet(
        onDismissRequest = { if (!busy) req.result.completeExceptionally(BiometricCancelled()) },
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
    ) {
        PasscodeStepUpContent(
            message = error ?: note ?: req.reason, isError = error != null, passcode = passcode, onPasscode = { passcode = it },
            code = if (needCode) code else null, onCode = { code = it }, busy = busy,
            onCancel = { req.result.completeExceptionally(BiometricCancelled()) },
            onConfirm = {
                busy = true
                scope.launch {
                    try {
                        val token = app.ownwingID.stepUp(req.audience, passcode, code.ifBlank { null })
                        // a phone with a fingerprint or face but no key yet gets one now, registered with this passcode
                        val account = app.keyAccount
                        if (account != null && !app.stepUpKey.has(account) && app.stepUpKey.canUseBiometrics()) {
                            runCatching { app.ownwingID.enrollStepUpKey(app.stepUpKey.create(account), passcode, code.ifBlank { null }) }
                                .onFailure { app.stepUpKey.delete(account) }
                        }
                        req.result.complete(token)
                    } catch (e: OwnWingID.CodeRequired) {
                        needCode = true
                        error = e.message
                    } catch (e: Exception) {
                        error = e.sentence
                    } finally {
                        busy = false
                    }
                }
            },
        )
    }
}

/** The step-up sheet's content: the cookie, "Confirm it's you", why, the passcode (and the two-step code when asked), a full-width button. */
@Composable
fun PasscodeStepUpContent(
    message: String, isError: Boolean, passcode: String, onPasscode: (String) -> Unit, code: String?, onCode: (String) -> Unit,
    busy: Boolean, onCancel: () -> Unit, onConfirm: () -> Unit,
) {
    val c = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).imePadding().padding(start = 24.dp, end = 24.dp, bottom = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        BrandCookie(80.dp)
        Text(t("android.stepup.title", "Confirm it's you"), style = MaterialTheme.typography.headlineSmallEmphasized, color = c.onSurface, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 4.dp))
        Text(message, style = MaterialTheme.typography.bodyMedium, color = if (isError) c.error else c.onSurfaceVariant, textAlign = TextAlign.Center)
        OutlinedTextField(
            value = passcode, onValueChange = onPasscode, singleLine = true, shape = MaterialTheme.shapes.large,
            label = { Text(t("android.stepup.passcode", "OwnWing passcode")) },
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            modifier = Modifier.fillMaxWidth(),
        )
        if (code != null) OutlinedTextField(
            value = code, onValueChange = onCode, singleLine = true, shape = MaterialTheme.shapes.large,
            label = { Text(t("android.stepup.code", "Two-step code")) },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            onClick = onConfirm, enabled = !busy && passcode.isNotEmpty(), shapes = ButtonDefaults.shapes(),
            modifier = Modifier.fillMaxWidth().heightIn(min = ButtonDefaults.MediumContainerHeight),
            contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight),
        ) {
            if (busy) LoadingIndicator(Modifier.padding(end = 12.dp).size(28.dp), color = c.onPrimary)
            Text(t("android.stepup.confirm", "Confirm"), style = MaterialTheme.typography.titleMedium)
        }
        TextButton(onClick = onCancel) { Text(t("android.settings.cancel", "Cancel")) }
    }
}
