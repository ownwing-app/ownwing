package app.ownwing

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import app.ownwing.core.ModuleID
import app.ownwing.ui.Avatar
import app.ownwing.ui.Bird
import app.ownwing.ui.Brand
import app.ownwing.ui.EmptyState
import app.ownwing.ui.ErrorBanner
import app.ownwing.ui.FabAction
import app.ownwing.ui.IconTile
import app.ownwing.ui.LoadingState
import app.ownwing.ui.ModuleSeed
import app.ownwing.ui.OwnWingFab
import app.ownwing.ui.OwnWingFabMenu
import app.ownwing.ui.OwnWingGroup
import app.ownwing.ui.OwnWingNavigationBar
import app.ownwing.ui.OwnWingNavigationItem
import app.ownwing.ui.OwnWingRow
import app.ownwing.ui.OwnWingSearchBar
import app.ownwing.ui.OwnWingSwitch
import app.ownwing.ui.OwnWingTheme
import app.ownwing.ui.PushedTopBar
import app.ownwing.ui.RootTopBar
import app.ownwing.ui.SectionHeader
import app.ownwing.ui.SettingsIcon
import app.ownwing.ui.extended
import app.ownwing.ui.room
import app.ownwing.ui.symbols.Sym
import com.android.resources.LayoutDirection
import org.junit.Rule
import org.junit.Test

/**
 * The OwnWing component set as still pictures (`app/src/test/snapshots/images/`): light, dark, 200 % font
 * scale and Arabic right to left, and each module's colour scheme. Look at them after changing `ui/`.
 */
object FoundationShots {
    val phone: DeviceConfig = DeviceConfig.PIXEL_5.copy(screenHeight = 2900)

    @Composable
    fun Gallery(arabic: Boolean = false) {
        fun s(en: String, ar: String) = if (arabic) ar else en
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
            Column {
                RootTopBar(s("Files", "الملفات"), subtitle = s("Friday, December 4", "الجمعة، ٤ ديسمبر"), actions = { Avatar("Alice Martin", 32.dp, own = true); Box(Modifier.size(12.dp)) })
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OwnWingSearchBar("", {}, s("Search your files", "ابحث في ملفاتك"))
                    Box(Modifier.height(8.dp))
                    OwnWingGroup(header = s("Storage", "التخزين"), footer = s("Everything stays on your server.", "كل شيء يبقى على خادمك.")) {
                        OwnWingRow(s("My Drive", "مساحتي"), supporting = s("1,204 items", "١٬٢٠٤ عنصر"), icon = { IconTile(Sym.Folder) }, value = "12 GB", onClick = {})
                        OwnWingRow(s("Shared", "المشاركة"), icon = { IconTile(Sym.Inbox) }, trailing = { OwnWingSwitch(true, {}) })
                        OwnWingRow(s("Starred", "المميزة بنجمة"), icon = { SettingsIcon(Sym.Star) }, onClick = {})
                        OwnWingRow(s("Delete all", "حذف الكل"), titleColor = MaterialTheme.colorScheme.error, onClick = {})
                    }
                    SectionHeader(s("Status", "الحالة"))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(s("Synced", "تمت المزامنة"), color = MaterialTheme.extended.success, style = MaterialTheme.typography.labelLarge)
                        Text(s("Careful", "انتبه"), color = MaterialTheme.extended.warning, style = MaterialTheme.typography.labelLarge)
                        Text(s("Failed", "فشل"), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.labelLarge)
                    }
                    ErrorBanner(s("Could not reach the server.", "تعذر الوصول إلى الخادم."))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Avatar("Alice Martin"); Avatar("Sara Lee"); Avatar("Omar K")
                        OwnWingFab(s("New note", "ملاحظة جديدة"), Sym.Edit, {}, expanded = true)
                        OwnWingFab(s("New note", "ملاحظة جديدة"), Sym.Edit, {}, expanded = false)
                    }
                    EmptyState(Bird.NoPhotos, s("No photos yet", "لا صور بعد"), s("Photos you back up show up here.", "الصور التي تحفظها تظهر هنا."), action = s("Back up now", "احفظ الآن") to {})
                    LoadingState()
                    Snackbar(action = { Text(s("Undo", "تراجع"), color = MaterialTheme.colorScheme.inversePrimary) }) { Text(s("Moved to trash", "نُقل إلى المهملات")) }
                }
                Box(Modifier.weight(1f))
                OwnWingNavigationBar {
                    OwnWingNavigationItem(true, {}, { Icon(Sym.Folder, null) }, label = { Text(s("My Drive", "مساحتي")) })
                    OwnWingNavigationItem(false, {}, { Icon(Sym.Inbox, null) }, label = { Text(s("Shared", "المشاركة")) })
                    OwnWingNavigationItem(false, {}, { Icon(Sym.Star, null) }, label = { Text(s("Starred", "المميزة")) })
                }
            }
        }
    }

    @Composable
    fun Pushed(arabic: Boolean = false) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
            Column {
                PushedTopBar(if (arabic) "الإعدادات" else "Settings", onBack = {})
                Column(Modifier.padding(horizontal = 16.dp)) {
                    OwnWingGroup(header = if (arabic) "عام" else "General") {
                        OwnWingRow(if (arabic) "المظهر" else "Appearance", value = if (arabic) "تلقائي" else "Automatic", icon = { SettingsIcon(Sym.Palette) }, onClick = {})
                        OwnWingRow(if (arabic) "الإشعارات" else "Notifications", icon = { SettingsIcon(Sym.Notifications) }, onClick = {})
                        OwnWingRow(if (arabic) "الأمان" else "Security", supporting = if (arabic) "رمز المرور والبصمة" else "Passcode and fingerprint", icon = { SettingsIcon(Sym.Lock) }, onClick = {})
                    }
                }
            }
        }
    }

    /** Every quiet page's bird, on the pale wall and on dusk. */
    @Composable
    fun Birds() {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.room.wall) {
            Column(Modifier.padding(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (row in Bird.entries.chunked(3)) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (b in row) androidx.compose.foundation.Image(androidx.compose.ui.res.painterResource(b.art), null, Modifier.weight(1f).height(80.dp))
                    repeat(3 - row.size) { Box(Modifier.weight(1f)) }
                }
            }
        }
    }

    @Composable
    fun Schemes() {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
            Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                val seeds = listOf<Pair<String, Color?>>("OwnWing" to null) + ModuleID.entries.map { it.name to ModuleSeed.of(it) } + ("Pomodoro" to Brand.pieces.getValue("pomodoro"))
                for ((name, seed) in seeds) OwnWingTheme(seed = seed) {
                    val c = MaterialTheme.colorScheme
                    val room = MaterialTheme.room
                    Column(Modifier.fillMaxWidth().background(c.surface).padding(6.dp)) {
                        Text(name, color = c.onSurface, style = MaterialTheme.typography.labelMedium)
                        Row(Modifier.fillMaxWidth().height(34.dp)) {
                            for ((bg, fg) in listOf(room.paint to room.onPaint, room.piece to room.onPiece, room.bar to room.onBar, c.primary to c.onPrimary, c.primaryContainer to c.onPrimaryContainer, c.surfaceContainerHigh to c.onSurface, c.surfaceContainer to c.onSurfaceVariant, c.errorContainer to c.onErrorContainer))
                                Box(Modifier.weight(1f).fillMaxSize().background(bg), contentAlignment = Alignment.Center) { Text("Aa", color = fg, style = MaterialTheme.typography.labelLarge) }
                        }
                    }
                }
            }
        }
    }
}

class FoundationLightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FoundationShots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun gallery() = paparazzi.snapshot("gallery_light") { OwnWingTheme("light") { FoundationShots.Gallery() } }
    @Test fun pushed() = paparazzi.snapshot("pushed_light") { OwnWingTheme("light") { FoundationShots.Pushed() } }
    @Test fun birds() = paparazzi.snapshot("birds_light") { OwnWingTheme("light") { FoundationShots.Birds() } }
    @Test fun schemes() = paparazzi.snapshot("schemes_light") { OwnWingTheme("light") { FoundationShots.Schemes() } }
    @Test fun fabMenu() = paparazzi.snapshot("fab_menu_light") {
        OwnWingTheme("light") {
            Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface).padding(16.dp), contentAlignment = Alignment.BottomEnd) {
                OwnWingFabMenu(true, {}, listOf(FabAction("Upload", Sym.CloudUpload) {}, FabAction("New folder", Sym.CreateNewFolder) {}, FabAction("Scan", Sym.Image) {}), Sym.Add)
            }
        }
    }
}

class FoundationDarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FoundationShots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)
    @Test fun gallery() = paparazzi.snapshot("gallery_dark") { OwnWingTheme("dark") { FoundationShots.Gallery() } }
    @Test fun pushed() = paparazzi.snapshot("pushed_dark") { OwnWingTheme("dark") { FoundationShots.Pushed() } }
    @Test fun birds() = paparazzi.snapshot("birds_dark") { OwnWingTheme("dark") { FoundationShots.Birds() } }
    @Test fun schemes() = paparazzi.snapshot("schemes_dark") { OwnWingTheme("dark") { FoundationShots.Schemes() } }
}

class FoundationLargeFontShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FoundationShots.phone.copy(fontScale = 2f, screenHeight = 4800), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun gallery() = paparazzi.snapshot("gallery_font200") { OwnWingTheme("light") { FoundationShots.Gallery() } }
}

@Composable
private fun Rtl(content: @Composable () -> Unit) =
    androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Rtl, content = content)

class FoundationArabicShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = FoundationShots.phone.copy(locale = "ar", layoutDirection = LayoutDirection.RTL), theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)
    @Test fun gallery() = paparazzi.snapshot("gallery_arabic_rtl") { Rtl { OwnWingTheme("light") { FoundationShots.Gallery(arabic = true) } } }
    @Test fun pushed() = paparazzi.snapshot("pushed_arabic_rtl") { Rtl { OwnWingTheme("light") { FoundationShots.Pushed(arabic = true) } } }
}
