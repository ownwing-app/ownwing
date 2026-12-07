package app.ownwing.app

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.ownwing.core.Http
import app.ownwing.core.OwnWingID
import app.ownwing.core.t
import app.ownwing.security.BiometricCancelled
import app.ownwing.security.activity
import app.ownwing.ui.BrandCookie
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.symbols.Sym
import kotlinx.coroutines.launch

/** The sign-in family's page: the OwnWing mark in a cookie, a `displaySmall` title, a line under it, then the form. */
@Composable
fun SignInFrame(title: String, subtitle: String, content: @Composable ColumnScope.() -> Unit) {
    val p = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxSize().background(p.surface).safeDrawingPadding().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Column(Modifier.padding(top = 40.dp, bottom = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            BrandCookie(112.dp)
            Text(title, style = MaterialTheme.typography.displaySmallEmphasized, color = p.onSurface, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 16.dp))
            Text(subtitle, style = MaterialTheme.typography.bodyLarge, color = p.onSurfaceVariant, textAlign = TextAlign.Center)
        }
        Column(Modifier.widthIn(max = 480.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp), content = content)
    }
}

/** The first launch: where this phone's OwnWing is. */
@Composable
fun ServerAddressScreen(app: AppModel) {
    val scope = rememberCoroutineScope()
    var address by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    fun go() {
        val url = Http.parseAddress(address)
        if (url == null) {
            error = t("android.signin.enter_address", "Enter an address, like ownwing.example.com.")
            return
        }
        busy = true
        error = null
        scope.launch {
            try { app.setOwnWingID(url) } catch (e: Exception) { error = e.sentence }
            busy = false
        }
    }
    ServerAddressForm(address, { address = it }, error, busy, ::go)
}

@Composable
fun ServerAddressForm(address: String, onAddress: (String) -> Unit, error: String?, busy: Boolean, go: () -> Unit) {
    val p = MaterialTheme.colorScheme
    SignInFrame(t("android.signin.welcome", "Welcome to OwnWing"), t("android.signin.tagline", "Your agentic private cloud.")) {
        OutlinedTextField(
            value = address,
            onValueChange = onAddress,
            label = { Text(t("android.signin.your_id", "Your OwnWing address")) },
            placeholder = { Text(t("android.signin.address_placeholder", "ownwing.example.com")) },
            supportingText = { Text(t("android.signin.address_help", "The address you sign in at in a browser. Whoever runs your OwnWing can tell you.")) },
            singleLine = true,
            shape = MaterialTheme.shapes.large,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go, autoCorrectEnabled = false),
            keyboardActions = KeyboardActions(onGo = { go() }),
            modifier = Modifier.fillMaxWidth().testTag("server.address"),
        )
        error?.let { ErrorBanner(it) }
        PrimaryButton(t("android.signin.continue", "Continue"), busy, onClick = go)
        Text(t("android.signin.talks_only", "OwnWing talks only to your server. Nothing goes anywhere else."), style = MaterialTheme.typography.bodySmall, color = p.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
    }
}

/** Sign in once on this phone: username, passcode, and the two-step code when the account has one. */
@Composable
fun SignInScreen(app: AppModel) {
    val scope = rememberCoroutineScope()
    var username by remember { mutableStateOf(app.lastUsername) }
    var passcode by remember { mutableStateOf("") }
    var code by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf(app.signInNotice) }
    var busy by remember { mutableStateOf(false) }
    fun go() {
        busy = true
        error = null
        scope.launch {
            try {
                app.signIn(username, passcode, code)
            } catch (e: OwnWingID.CodeRequired) {
                // first time: the code field appears; after a wrong code, say so
                if (code != null) error = e.message
                code = code ?: ""
            } catch (e: Exception) {
                error = e.sentence
            }
            busy = false
        }
    }
    val activity = androidx.compose.ui.platform.LocalContext.current.activity()
    val who = username.trim().lowercase()
    SignInForm(
        host = app.ownwingIDHost, username = username, onUsername = { username = it }, passcode = passcode, onPasscode = { passcode = it },
        code = code, onCode = { v -> code = v.filter { it.isDigit() }.take(6) }, error = error, busy = busy, go = ::go,
        faceOn = activity != null && !busy && app.faceSignIn.isOn(who),
        onFace = {
            val a = activity ?: return@SignInForm
            scope.launch {
                try {
                    passcode = app.faceSignIn.read(
                        a, who, t("android.settings.face_sign_in", "Sign in with Fingerprint"), who, t("android.settings.cancel", "Cancel"),
                        t("android.signin.face_changed", "Your fingerprints changed on this phone, so OwnWing needs the passcode once more."),
                    )
                    go()
                } catch (e: BiometricCancelled) {
                    // the person backed out
                } catch (e: Exception) {
                    error = e.sentence
                }
            }
        },
        backTo = app.accounts.list.firstOrNull()?.name, onBack = { app.cancelAddAccount() }, onOtherServer = { app.changeServer() },
    )
}

@Composable
fun SignInForm(
    host: String, username: String, onUsername: (String) -> Unit, passcode: String, onPasscode: (String) -> Unit,
    code: String?, onCode: (String) -> Unit, error: String?, busy: Boolean, go: () -> Unit,
    faceOn: Boolean, onFace: () -> Unit, backTo: String?, onBack: () -> Unit, onOtherServer: () -> Unit,
) {
    val p = MaterialTheme.colorScheme
    SignInFrame(t("android.signin.sign_in", "Sign in"), host) {
        OutlinedTextField(
            value = username, onValueChange = onUsername,
            label = { Text(t("android.signin.username", "Username")) },
            singleLine = true, shape = MaterialTheme.shapes.large,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Next, autoCorrectEnabled = false),
            modifier = Modifier.fillMaxWidth().testTag("signin.username"),
        )
        OutlinedTextField(
            value = passcode, onValueChange = onPasscode,
            label = { Text(t("android.signin.passcode", "Passcode")) },
            singleLine = true, shape = MaterialTheme.shapes.large,
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = if (code == null) ImeAction.Go else ImeAction.Next),
            keyboardActions = KeyboardActions(onGo = { go() }),
            modifier = Modifier.fillMaxWidth().testTag("signin.passcode"),
        )
        code?.let { c ->
            OutlinedTextField(
                value = c, onValueChange = onCode,
                label = { Text(t("android.signin.code", "Two-step code")) },
                supportingText = { Text(t("android.core.enter_totp", "Enter the 6-digit code from your authenticator app.")) },
                singleLine = true, shape = MaterialTheme.shapes.large,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { go() }),
                modifier = Modifier.fillMaxWidth().testTag("signin.code"),
            )
        }
        error?.let { ErrorBanner(it) }
        PrimaryButton(t("android.signin.sign_in", "Sign in"), busy, enabled = username.isNotBlank() && passcode.isNotEmpty(), onClick = go)
        if (faceOn) FilledTonalButton(onClick = onFace, shapes = ButtonDefaults.shapes(), modifier = Modifier.fillMaxWidth().heightIn(min = ButtonDefaults.MediumContainerHeight), contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight)) {
            Icon(Sym.Fingerprint, null, Modifier.size(ButtonDefaults.iconSizeFor(ButtonDefaults.MediumContainerHeight)))
            Text(t("android.settings.face_sign_in", "Sign in with Fingerprint"), Modifier.padding(start = 8.dp))
        }
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            backTo?.let { name -> TextButton(onClick = onBack) { Text(t("android.signin.back_to", "Back to {name}", mapOf("name" to name))) } }
            TextButton(onClick = onOtherServer) { Text(t("android.signin.other_server", "Use another server")) }
        }
        Text(t("android.signin.note", "OwnWing keeps the session in this phone's keystore. Change the server address in Settings."), style = MaterialTheme.typography.bodySmall, color = p.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
    }
}

/** A full-width `Button` of medium height; while [busy] a small `LoadingIndicator` leads its label. */
@Composable
fun PrimaryButton(title: String, busy: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    Button(
        onClick = onClick,
        enabled = enabled && !busy,
        shapes = ButtonDefaults.shapes(),
        modifier = Modifier.fillMaxWidth().heightIn(min = ButtonDefaults.MediumContainerHeight),
        contentPadding = ButtonDefaults.contentPaddingFor(ButtonDefaults.MediumContainerHeight),
    ) {
        if (busy) LoadingIndicator(Modifier.padding(end = 12.dp).size(28.dp), color = MaterialTheme.colorScheme.onPrimary)
        Text(title, style = MaterialTheme.typography.titleMedium)
    }
}
