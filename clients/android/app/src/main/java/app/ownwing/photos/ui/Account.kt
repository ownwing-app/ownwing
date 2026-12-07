package app.ownwing.photos.ui

import androidx.compose.runtime.Composable
import app.ownwing.core.t
import app.ownwing.ui.AccountItem
import app.ownwing.ui.ModuleAccountMenu
import app.ownwing.ui.symbols.Sym

/** Opens a Photos screen (provided by `PhotosApp`), for the avatar menu's Backup and Settings. */
val LocalPhotosPush = androidx.compose.runtime.compositionLocalOf<((PhotosPlace) -> Unit)?> { null }

/** Photos' avatar menu: the shared one with Backup before Settings. */
@Composable
fun AccountMenu() {
    val push = LocalPhotosPush.current ?: return
    ModuleAccountMenu(
        settings = { push(PhotosPlace.Settings) },
        extra = listOf(AccountItem(t("android.photos.backup", "Backup"), Sym.Backup) { push(PhotosPlace.Backup) }),
    )
}
