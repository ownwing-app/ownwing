package app.ownwing.app

import app.ownwing.adaptive.live.LiveCenter
import android.app.Application
import android.os.Build
import android.provider.Settings
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.ownwing.core.Account
import app.ownwing.core.ApiClient
import app.ownwing.core.ApiError
import app.ownwing.core.AppEntry
import app.ownwing.core.I18n
import app.ownwing.core.LanguageApp
import app.ownwing.core.LanguageRules
import app.ownwing.core.isCoreApp
import app.ownwing.core.ModuleID
import app.ownwing.core.OwnWingID
import app.ownwing.core.OwnWingJson
import app.ownwing.core.Person
import app.ownwing.core.ServerSettings
import app.ownwing.core.isUnauthorized
import app.ownwing.core.t
import app.ownwing.calendar.CalendarAPI
import app.ownwing.calendar.CalendarModel
import app.ownwing.contacts.ContactsAPI
import app.ownwing.contacts.ContactsModel
import app.ownwing.files.FilesAPI
import app.ownwing.BuildConfig
import app.ownwing.photos.BackupPrompt
import app.ownwing.photos.PhotosAPI
import app.ownwing.photos.backup.BackupScheduler
import app.ownwing.photos.backup.BackupStatus
import app.ownwing.photos.backup.PhotosBackend
import app.ownwing.reminders.RemindersAPI
import app.ownwing.reminders.RemindersModel
import app.ownwing.core.OWNWING_AUDIENCE
import app.ownwing.core.enrollStepUpKey
import app.ownwing.core.setLocale
import app.ownwing.security.AppLock
import app.ownwing.security.FaceSignIn
import app.ownwing.security.StepUpCoordinator
import app.ownwing.security.StepUpKey
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl

/**
 * The app's state, the iPhone's `AppModel`: where OwnWing is, whether this phone is signed in,
 * who it is and their apps, each module's connection. Sign-in, the apps' addresses from OwnWing,
 * and each module's credential by token exchange all go through here.
 */
class AppModel(application: Application) : AndroidViewModel(application) {
    val prefs = Prefs(application)
    val secrets = SecureStore(application)
    val servers = ServerSettings(prefs)

    var serverAddress by mutableStateOf(servers.ownwingID)
        private set
    val ownwingID = OwnWingID(serverAddress ?: UNSET, secrets)
    var signedIn by mutableStateOf(ownwingID.isSignedIn)
        private set
    var signInNotice by mutableStateOf<String?>(null)
    var person by mutableStateOf(prefs.string(PERSON)?.let { runCatching { OwnWingJson.decodeFromString<Person>(it) }.getOrNull() })
        private set
    var account by mutableStateOf<Account?>(null)
        private set
    /** OwnWing's launcher list: every app this person may open, native or not. */
    var directory by mutableStateOf(prefs.string(DIRECTORY)?.let { runCatching { OwnWingJson.decodeFromString<List<AppEntry>>(it) }.getOrNull() } ?: emptyList())
        private set
    /** system, light or dark: the account's, for every app. */
    var appearance by mutableStateOf(prefs.string(APPEARANCE) ?: "system")
        private set
    /** Settings › Appearance › Wallpaper colours (Android 12+): this phone's, off by default. */
    var wallpaperColors by mutableStateOf(prefs.string(WALLPAPER_COLORS) == "1")
        private set

    /** Files shared into the app from another app's share sheet ("Save to OwnWing"): the content URIs, until handled. */
    var incomingShare by mutableStateOf<List<android.net.Uri>?>(null)
    /** "Add to Notes": text another app shared (a title and its words). */
    var incomingText by mutableStateOf<Pair<String, String>?>(null)

    /** A module to open as soon as the hub is on screen (after "Save to OwnWing"). */
    var pendingModule by mutableStateOf<ModuleID?>(null)
    /** Home's entrance has played in this session (app start, sign-in); coming back to Home doesn't play it again. */
    var homeArrived = false
    /** A Home hit or Today line to open in its module (`WorkspaceSearch.target`): the module it is for opens there once, then clears it. */
    var pendingFound by mutableStateOf<app.ownwing.core.FoundTarget?>(null)

    /** After connecting to Photos with backup off: the "Back up this phone's photos?" dialog is shown. */
    var askBackup by mutableStateOf(false)

    /** A debug build seeded from dev.json (DevSeed): no prompts there. */
    private val devMode: Boolean get() = BuildConfig.DEBUG && java.io.File(getApplication<Application>().getExternalFilesDir(null), "dev.json").exists()

    val connected = mutableStateMapOf<ModuleID, Boolean>()
    val connectErrors = mutableStateMapOf<ModuleID, String>()

    private val clients = ModuleID.entries.associateWith { m -> ApiClient(servers.url(m)).also { if (m == ModuleID.PHOTOS) it.cookieName = PhotosAPI.COOKIE; it.bearer = secrets.load(credKey(m)) } }
    val files = FilesAPI(clients.getValue(ModuleID.FILES))
    val photos = PhotosAPI(clients.getValue(ModuleID.PHOTOS))
    val notes = app.ownwing.notes.NotesAPI(clients.getValue(ModuleID.NOTES))
    val calendar = CalendarAPI(clients.getValue(ModuleID.CALENDAR))
    val reminders = RemindersAPI(CalendarAPI(clients.getValue(ModuleID.REMINDERS)))
    val contacts = ContactsAPI(clients.getValue(ModuleID.CONTACTS))
    // what each module's screens hold, kept here so a turn of the phone doesn't lose it
    /** A person in Photos to open when Photos next shows (a contact's "Open in Photos"). */
    /** Calendar's FAB menu asked for a new reminder: Reminders opens its editor once, then clears it. */
    var pendingNewReminder by mutableStateOf(false)
    var pendingPhotosPerson by mutableStateOf<app.ownwing.photos.Person?>(null)
    /** A tap on an extension's live activity (README § 2.2): its id and the screen to open; the extension's screens take it once. */
    var pendingAdaptive by mutableStateOf<Pair<String, String?>?>(null)
    /** A tap on a notification's alert: the inbox opens it (id, app, url), or the inbox alone (all null). */
    var pendingNotification by mutableStateOf<Triple<String?, String?, String?>?>(null)
    /** The bells' counts and the open app's look for what's new (decision 0019). */
    val inbox = NotificationsCenter(this)
    val calendarModel by lazy { CalendarModel(calendar) }
    val remindersModel by lazy { RemindersModel(reminders, calendar) }
    val contactsModel by lazy { ContactsModel(contacts) }

    // --- security and accounts (OwnWing & the shell) ---
    val stepUpKey = StepUpKey(application)
    val stepUp = StepUpCoordinator()
    val lock = AppLock(prefs)
    val accounts = Accounts(prefs, secrets)
    /** "Sign in with fingerprint": each person's passcode behind this phone's fingerprint or face. */
    val faceSignIn = FaceSignIn(prefs)

    /** Where the app is: the hub and what is open on top of it (kept here so a language change rebuilds the screens but keeps the place). */
    val navStack = mutableStateListOf<Screen>(Screen.Hub)

    // --- language: the account's, one choice for every app on the phones and the web ---
    /** Bumped when the choice changes: the root is built again. */
    var languageRevision by mutableIntStateOf(0)
        private set
    /** The account's language as a BCP 47 tag; "" is Automatic (the phone's own). */
    var language by mutableStateOf(prefs.string(Language.KEY) ?: "")
        private set

    /** What OwnWing answers for the account's language (every account view). */
    fun useLanguage(tag: String?) {
        val next = LanguageRules.match(tag)?.tag.orEmpty()
        if (next == language) return
        language = next
        prefs.set(Language.KEY, next)
        Language.load(getApplication(), prefs)
        // an extension's screens are asked for again in the new language
        for (e in adaptiveExtensions.values) e.restart()
        adaptiveExtensions.clear()
        languageRevision++
    }

    /** Settings › Language: here at once, then at OwnWing (undone when it refuses). */
    suspend fun chooseLanguage(tag: String) {
        val before = language
        useLanguage(tag)
        try {
            ownwingID.setLocale(tag)
        } catch (e: Exception) {
            useLanguage(before)
            throw e
        }
    }

    /** What each app speaks, for the language list: this app (every core app in it), then each extension OwnWing lists with its languages. */
    val languageApps: List<LanguageApp>
        get() = listOf(LanguageApp("OwnWing") { it in I18n.spoken }) +
            directory.filter { !it.isCore }.mapNotNull { e -> e.languages?.let { LanguageApp(e.name, LanguageRules.speaksTags(it)) } }

    /** A module's server and credential, for what works across the apps (search, the hub's cards, step-up). */
    fun client(m: ModuleID): ApiClient = clients.getValue(m)
    /** Who the step-up key belongs to on this phone: the signed-in username. */
    val keyAccount: String? get() = person?.username ?: lastUsername.ifEmpty { null }

    val deviceName: String
        get() = Settings.Global.getString(getApplication<Application>().contentResolver, Settings.Global.DEVICE_NAME)
            ?: "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"
    val ownwingIDHost: String get() = serverAddress?.host ?: ""

    init {
        app.ownwing.sync.SessionHolder.current = ownwingID
        // the live activities use an open extension's own session while the app runs
        LiveCenter.get(application).lend = { id -> adaptiveExtensions[id]?.transport }
        for (m in ModuleID.entries) if (clients.getValue(m).bearer != null) connected[m] = true
        if (signedIn) viewModelScope.launch { refreshAccount(); connectAll() }
        // the backup (it can run with no app on screen) found Photos refusing its session: reconnect through OwnWing
        PhotosBackend.get(application)
        viewModelScope.launch {
            BackupStatus.health.map { it.sessionEnded }.distinctUntilChanged().collect { ended ->
                if (!ended || !signedIn || !isSetUp(ModuleID.PHOTOS)) return@collect
                if (connected[ModuleID.PHOTOS] == true) handleUnauthorized(ModuleID.PHOTOS) else connect(ModuleID.PHOTOS)
            }
        }
    }

    /** Photos' session is good (sign-in or reconnect): the backup's trouble with it is over, a pass runs, and backup off is asked about. */
    private fun photosConnected() {
        val b = PhotosBackend.get(getApplication())
        b.clearHealth()
        val settings = b.backupPrefs.settings
        if (settings.enabled) BackupScheduler.runNow(getApplication(), settings)
        else if (!devMode && BackupPrompt.shouldAsk(settings, ModuleID.PHOTOS in modules)) askBackup = true
    }

    /** "Turn on" in the dialog: the same steps as Photos › Backup (the permission comes first, from the screen that asked). */
    fun enableBackup() {
        askBackup = false
        val b = PhotosBackend.get(getApplication())
        val s = b.backupPrefs.settings.copy(enabled = true, onboarded = true, pausedUntil = null)
        b.backupPrefs.settings = s
        BackupScheduler.apply(getApplication(), s)
        BackupScheduler.runNow(getApplication(), s)
    }

    /** The modules this person has (OwnWing's list; every one this build holds before the first answer). */
    val modules: List<ModuleID>
        get() = if (directory.isEmpty() && account?.apps == null) ModuleID.entries else ModuleID.entries.filter { m -> directory.any { it.id == m.id } || account?.apps?.any { it.id == m.id } == true }

    /** OwnWing's own app, or an extension's ("OwnWing apps" and "More apps"): OwnWing's `core`, else by id (an older server). */
    fun isCore(m: ModuleID): Boolean = directory.firstOrNull { it.id == m.id }?.isCore ?: account?.apps?.firstOrNull { it.id == m.id }?.core ?: isCoreApp(m.id)

    /** Apps OwnWing lists that have no native module here and no `ui`: opened in the browser. */
    val webApps: List<AppEntry> get() = directory.filter { e -> ModuleID.of(e.id) == null && e.ui == null }

    /** Extensions OwnWing lists with `ui` (packages/contracts/ui/README.md § 1): their screens are drawn here, natively. */
    val adaptiveApps: List<AppEntry> get() = directory.filter { e -> ModuleID.of(e.id) == null && e.ui != null }

    // read by the live activities off the main thread too
    private val adaptiveExtensions = java.util.concurrent.ConcurrentHashMap<String, app.ownwing.adaptive.ui.AdaptiveExtension>()

    /** One adaptive extension's session and screens (kept so a turn of the phone doesn't lose them). */
    fun adaptive(id: String): app.ownwing.adaptive.ui.AdaptiveExtension? {
        val e = adaptiveApps.firstOrNull { it.id == id } ?: return null
        return adaptiveExtensions.getOrPut(id) { app.ownwing.adaptive.ui.AdaptiveExtension(this, e) }
    }

    fun adaptiveAccent(e: AppEntry): androidx.compose.ui.graphics.Color = app.ownwing.ui.ModuleLook.of(e.color).accent

    /** Where an adaptive extension keeps its offline screens: per person, per extension (README § 12). */
    fun adaptiveCacheDir(extension: String): java.io.File =
        java.io.File(getApplication<Application>().filesDir, "adaptive/${person?.username ?: "_"}/$extension")

    /** The screen an app's address opens on this phone: its native module, or its adaptive screens; null: the browser. */
    fun nativeScreen(e: AppEntry): Screen? = ModuleID.of(e.id)?.let { Screen.Module(it) } ?: if (e.ui != null) Screen.Adaptive(e.id) else null

    /** Sign-out: every adaptive extension forgets the person's session, and their offline screens go (README § 12); their live activities end. */
    private fun forgetAdaptive(username: String?) {
        LiveCenter.get(getApplication()).endAll()
        for (e in adaptiveExtensions.values) e.forget()
        adaptiveExtensions.clear()
        for (e in directory) if (e.ui != null) secrets.save(credKey(e.id), null)
        app.ownwing.adaptive.ui.TableWidthsStore.clear(getApplication())
        username?.let { java.io.File(getApplication<Application>().filesDir, "adaptive/$it").deleteRecursively() }
    }

    fun isSetUp(m: ModuleID) = servers.url(m) != null
    fun host(m: ModuleID) = servers.url(m)?.host ?: ""
    val isAdmin: Boolean get() = account?.admin ?: (person?.kind == "admin")

    /** What's wrong with a module's connection, for its row (null when it's fine). */
    fun problem(m: ModuleID): String? = when {
        connected[m] == true -> null
        !isSetUp(m) -> t("android.settings.not_set_up", "Not set up")
        connectErrors[m] == null -> t("android.settings.connecting", "Connecting…")
        else -> t("android.settings.offline", "Offline")
    }

    // --- OwnWing ---

    /** The first launch, or Settings: where this phone's OwnWing is. Another server forgets the apps' addresses. */
    suspend fun setOwnWingID(url: HttpUrl) {
        OwnWingID.check(url)
        val other = serverAddress?.let { it.host != url.host || it.port != url.port } ?: true
        servers.ownwingID = url
        ownwingID.baseUrl = url
        serverAddress = url
        if (other) {
            directory = emptyList()
            prefs.set(DIRECTORY, null)
            for (m in servers.setDiscovered(emptyList())) moved(m)
        }
    }

    /** The sign-in screen's "Use another server". */
    fun changeServer() {
        if (signedIn) return
        servers.ownwingID = null
        serverAddress = null
    }

    val lastUsername: String get() = prefs.string(USERNAME) ?: ""

    /** Without [totp] someone with two-step codes gets [OwnWingID.CodeRequired] and the screen asks for it. */
    suspend fun signIn(username: String, passcode: String, totp: String?) {
        ownwingID.signIn(username, passcode, deviceName, totp)
        homeArrived = false
        prefs.set(USERNAME, username.trim().lowercase())
        signedIn = true
        signInNotice = null
        // fingerprint or face for a step-up: this phone's key, registered with the passcode just typed
        if (stepUpKey.canUseBiometrics()) {
            runCatching { ownwingID.enrollStepUpKey(stepUpKey.create(username.trim().lowercase()), passcode, totp) }
                .onFailure { stepUpKey.delete(username.trim().lowercase()) }
        }
        refreshAccount()
        connectAll()
    }

    /** When the app opens: who is signed in, their apps and where they live, then their light or dark. */
    suspend fun refreshAccount() {
        if (!signedIn) return
        try {
            val a = ownwingID.account()
            account = a
            person = a.user
            useLanguage(a.locale)
            a.user?.let { accounts.remember(SavedAccount(it.username, it.name, it.sub)) }
            prefs.set(PERSON, a.user?.let { OwnWingJson.encodeToString(Person.serializer(), it) })
            discoverApps()
            ownwingID.prefs().theme?.takeIf { it in listOf("system", "light", "dark") }?.let { setAppearanceLocal(it) }
        } catch (e: Exception) {
            if (e.isUnauthorized) signedOutElsewhere()
        }
    }

    /** OwnWing's launcher list; each native module takes its address from it. Unreachable: last time's stay. */
    private suspend fun discoverApps() {
        val list = runCatching { ownwingID.apps() }.getOrNull() ?: return
        directory = list
        prefs.set(DIRECTORY, OwnWingJson.encodeToString(kotlinx.serialization.builtins.ListSerializer(AppEntry.serializer()), list))
        for (m in servers.setDiscovered(list)) moved(m)
    }

    /** A module's address changed: its credential was for the old one, so it reconnects. */
    private suspend fun moved(m: ModuleID) {
        val c = clients.getValue(m)
        c.baseUrl = servers.url(m)
        c.bearer = null
        secrets.save(credKey(m), null)
        connected.remove(m)
        connectErrors.remove(m)
        if (c.baseUrl != null) connect(m)
    }

    suspend fun connectAll() = coroutineScope {
        modules.filter { connected[it] != true }.map { async { connect(it) } }.awaitAll()
    }

    /** OwnWing token → the module's own credential. On sign-in, and when a module answers 401. */
    suspend fun connect(m: ModuleID) {
        if (!signedIn) return
        if (!isSetUp(m)) {
            connectErrors[m] = t("android.app.not_set_up", "This app isn't set up on your server yet.")
            return
        }
        try {
            val token = ownwingID.token(m.id)
            when (m) {
                ModuleID.FILES -> files.signIn(token)
                ModuleID.PHOTOS -> photos.signIn(token, deviceName)
                ModuleID.CALENDAR -> calendar.signIn(token)
                ModuleID.REMINDERS -> reminders.calendar.signIn(token)
                ModuleID.CONTACTS -> contacts.signIn(token)
                ModuleID.NOTES -> notes.signIn(token)
            }
            secrets.save(credKey(m), clients.getValue(m).bearer)
            connected[m] = true
            connectErrors.remove(m)
            if (m == ModuleID.PHOTOS) photosConnected()
        } catch (e: Exception) {
            connectErrors[m] = e.message ?: e.toString()
            if (e.isUnauthorized && !ownwingID.isSignedIn) signedOutElsewhere()
        }
    }

    /** A module's session ended (401): drop it and reconnect through OwnWing once. */
    fun handleUnauthorized(m: ModuleID) {
        if (connected[m] != true) return
        connected.remove(m)
        clients.getValue(m).bearer = null
        secrets.save(credKey(m), null)
        viewModelScope.launch { connect(m) }
    }

    /** OwnWing ended this phone's session: sign out of everything, never half signed in. */
    private suspend fun signedOutElsewhere() {
        if (!signedIn || ownwingID.isSignedIn) return
        signInNotice = t("android.app.signed_out", "This phone was signed out of OwnWing. Sign in again.")
        signOut()
    }

    suspend fun signOut() {
        val leaving = person?.username
        forgetAdaptive(leaving)
        person?.username?.let { if (lastUsername.isEmpty()) prefs.set(USERNAME, it) }
        ownwingID.signOut()
        for (m in ModuleID.entries) {
            when (m) {
                ModuleID.FILES -> if (connected[m] == true) files.signOut()
                ModuleID.PHOTOS -> if (connected[m] == true) photos.signOut()
                ModuleID.CALENDAR -> if (connected[m] == true) calendar.signOut()
                ModuleID.REMINDERS -> if (connected[m] == true) reminders.calendar.signOut()
                ModuleID.CONTACTS -> if (connected[m] == true) contacts.signOut()
                ModuleID.NOTES -> if (connected[m] == true) notes.signOut()
            }
            clients.getValue(m).bearer = null
            secrets.save(credKey(m), null)
        }
        connected.clear()
        connectErrors.clear()
        calendarModel.reset(); remindersModel.reset(); contactsModel.reset()
        app.ownwing.files.ui.FilesController.forget(); app.ownwing.notes.ui.NotesController.forget()
        wipeCaches()
        navStack.clear(); navStack.add(Screen.Hub)
        signedIn = false
        person = null
        account = null
        prefs.set(PERSON, null)
        directory = emptyList()
        prefs.set(DIRECTORY, null)
        useLanguage(null)
        if (leaving != null) {
            accounts.forget(leaving)
            stepUpKey.delete(leaving)
        }
        // someone else is still signed in on this phone: they take over
        accounts.list.firstOrNull()?.let { switchTo(it.username, parkCurrent = false) }
    }

    /** Signing out wipes what was cached from the person's apps, so the next person on a shared phone sees nothing of the last one's. */
    private fun wipeCaches() {
        app.ownwing.photos.ui.PhotoCache.clear()
        val cache = getApplication<Application>().cacheDir
        for (d in listOf("documents", "files-open", "scan")) java.io.File(cache, d).deleteRecursively()
    }

    // --- several people on one phone ---

    /** The step-up for [audience] (a module's client id or `ownwing-id`): the fingerprint or face, or the passcode. */
    suspend fun stepUpToken(audience: String, reason: String): String = stepUp.token(audience, reason)

    /** An OwnWing change that may need a fresh check: [block] gets no token first, and a step-up token when OwnWing answers `reauth`. */
    suspend fun <T> confirmed(reason: String, block: suspend (String?) -> T): T = try {
        block(null)
    } catch (e: OwnWingID.Reauth) {
        block(stepUp.token(OWNWING_AUDIENCE, reason))
    }

    /** "Add account" on a shared phone: this one is put away (still signed in) and the sign-in screen opens. */
    fun addAccount() {
        val u = person?.username ?: return
        accounts.park(u)
        reloadActive()
    }

    /** Back from the sign-in screen of "Add account" to who was signed in. */
    fun cancelAddAccount() {
        if (signedIn) return
        accounts.list.firstOrNull()?.let { switchTo(it.username, parkCurrent = false) }
    }

    fun switchTo(username: String, parkCurrent: Boolean = true) {
        val current = person?.username
        homeArrived = false
        if (parkCurrent) {
            if (current == username) return
            if (current != null) accounts.park(current)
        }
        accounts.restore(username)
        reloadActive()
        viewModelScope.launch { refreshAccount(); connectAll() }
    }

    /** The stored keys changed under us (another account is active): read the state again. */
    private fun reloadActive() {
        wipeCaches()
        LiveCenter.get(getApplication()).endAll()
        for (e in adaptiveExtensions.values) e.forget()
        adaptiveExtensions.clear()
        ownwingID.forgetAccess()
        signedIn = ownwingID.isSignedIn
        person = prefs.string(PERSON)?.let { runCatching { OwnWingJson.decodeFromString<Person>(it) }.getOrNull() }
        useLanguage(prefs.string(Language.KEY))
        directory = prefs.string(DIRECTORY)?.let { runCatching { OwnWingJson.decodeFromString<List<AppEntry>>(it) }.getOrNull() } ?: emptyList()
        account = null
        connected.clear()
        connectErrors.clear()
        signInNotice = null
        calendarModel.reset(); remindersModel.reset(); contactsModel.reset()
        app.ownwing.files.ui.FilesController.forget(); app.ownwing.notes.ui.NotesController.forget()
        for (m in ModuleID.entries) {
            val c = clients.getValue(m)
            c.bearer = secrets.load(credKey(m))
            if (c.bearer != null) connected[m] = true
        }
    }

    /** Settings › Appearance: one setting for every app, here and on the web. */
    fun chooseAppearance(value: String) {
        setAppearanceLocal(value)
        viewModelScope.launch { runCatching { ownwingID.setTheme(value) } }
    }

    fun chooseWallpaperColors(on: Boolean) {
        wallpaperColors = on
        prefs.set(WALLPAPER_COLORS, if (on) "1" else "0")
    }

    private fun setAppearanceLocal(value: String) {
        appearance = value
        prefs.set(APPEARANCE, value)
    }

    /** Settings › Apps › <app> › Server: a typed address, or null to go back to OwnWing's. */
    suspend fun setServer(m: ModuleID, url: HttpUrl?) {
        servers.setTyped(m, url)
        moved(m)
    }

    fun launch(block: suspend () -> Unit) = viewModelScope.launch { block() }

    override fun onCleared() {
        LiveCenter.get(getApplication()).lend = null
        super.onCleared()
    }

    companion object {
        val UNSET = "https://ownwing.invalid".toHttpUrl()
        const val PERSON = "person"
        const val DIRECTORY = "directory"
        const val USERNAME = "username"
        const val APPEARANCE = "ownwing.appearance"
        const val WALLPAPER_COLORS = "ownwing.wallpaper_colors"
        fun credKey(m: ModuleID) = "module.${m.id}"
        fun credKey(extension: String) = "module.$extension"
    }
}

/** Everything a screen can say went wrong, in a sentence. */
val Throwable.sentence: String get() = (this as? ApiError)?.message ?: message ?: toString()
