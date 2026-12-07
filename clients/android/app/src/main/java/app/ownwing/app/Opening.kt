package app.ownwing.app

import app.ownwing.core.ModuleID
import app.ownwing.core.WorkspaceSearch

/**
 * Opens something another place named by its address on its app (a search hit, a Today line, a notification): its
 * module when this person has it, at the item (`WorkspaceSearch.target`, read from the path of [url] on the app's
 * address: [origin], else the module's; the iPhone's `openFound`), an adaptive extension's screens, else the browser.
 * When that module is already on screen (a module's own Notifications, or the screen pushed over it) it opens there.
 */
fun openFound(app: AppModel, nav: Nav, appId: String, url: String, origin: String?, kind: String = "", title: String = "", subtitle: String? = null) {
    val m = ModuleID.of(appId)
    val stack = app.navStack
    when {
        m != null && m in app.modules -> {
            val target = WorkspaceSearch.target(m, WorkspaceSearch.path(url, origin ?: app.servers.url(m)?.toString()), kind, title, subtitle)
            val here = Screen.Module(m)
            when {
                stack.lastOrNull() == here -> app.pendingFound = target
                stack.lastOrNull() is Screen.Notifications && stack.getOrNull(stack.size - 2) == here -> { nav.pop(); app.pendingFound = target }
                else -> { app.pendingFound = target; nav.push(here) }
            }
        }
        app.adaptiveApps.any { it.id == appId } -> {
            if (stack.lastOrNull() is Screen.Notifications && stack.getOrNull(stack.size - 2) == Screen.Adaptive(appId)) nav.pop()
            else if (stack.lastOrNull() != Screen.Adaptive(appId)) nav.push(Screen.Adaptive(appId))
        }
        url.isNotEmpty() -> nav.openUrl(url)
    }
}
