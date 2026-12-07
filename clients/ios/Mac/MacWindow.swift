import SwiftUI
import AppKit
import OwnWingCore
import OwnWingUI

/// Where a window is: Home, the notifications' inbox, or one app.
enum MacPlace: Hashable {
    case home
    case notifications
    case module(ModuleID)

    var module: ModuleID? { if case .module(let m) = self { m } else { nil } }
    init(_ m: ModuleID?) { self = m.map { .module($0) } ?? .home }
}

/// A Mac window: the sidebar (Home, the Workspace apps, More apps) and the place it shows: Home (the iPhone's and the
/// web's one screen) or one app's own screens. Each window keeps its own place; the one in front follows what the app
/// opens (a search hit, Today, a live document, "See their photos").
struct MacWindow: View {
    static let sceneID = "main"
    @Environment(AppModel.self) private var app
    @Environment(\.controlActiveState) private var active
    @Environment(\.openSettings) private var openSettings
    @Environment(MacSettingsRoute.self) private var settingsRoute
    @SceneStorage("ownwing.mac.place") private var saved = ""
    @Environment(\.openWindow) private var openWindow
    @State private var selection: MacPlace?
    @SceneStorage("ownwing.mac.sidebar") private var sidebarShown = true
    @Namespace private var zoom

    var detail: some View {
        Group {
            switch selection ?? MacPlace(app.openModule) {
            case .home:
                HubView(zoom: zoom)
            case .notifications:
                // the inbox, the iPhone's screen (NotificationsView.swift)
                NavigationStack { NotificationsScreen(appID: nil) }
            case .module(let m):
                ModuleScreen(module: m)
                    .moduleContext(app) { settingsRoute.open([], with: openSettings) }
            }
        }
        .frame(minWidth: 520, minHeight: 480)
    }

    /// The sidebar beside the place, not a `NavigationSplitView`: a split view takes over each app's own
    /// `NavigationStack`, and the screens it pushes lose the environment the app gives them (its model, Home, the
    /// account), which ends the app on the first push. The sidebar keeps the system's source-list look.
    var frame: some View {
        HStack(spacing: 0) {
            if sidebarShown {
                // macOS 26's sidebar: a pane of Liquid Glass floating 8 from the window's edges, the traffic lights
                // on it, the content beside it (macos.md § 3)
                MacSidebar(selection: $selection)
                    .frame(width: 220)
                    .background {
                        Color.clear
                            .glassEffect(.regular, in: .rect(cornerRadius: 18))
                            .ignoresSafeArea(edges: [.top, .bottom])
                            .padding(.vertical, 8)
                    }
                    .padding(.leading, 8)
                    .transition(.move(edge: .leading))
            }
            detail
        }
        .animation(.easeOut(duration: 0.2), value: sidebarShown)
        .toolbar {
            ToolbarItem(placement: .navigation) {
                Button { sidebarShown.toggle() } label: { Label(t("ios.mac.menu.sidebar", "Show or hide the sidebar"), systemImage: "sidebar.left") }
                    .help(t("ios.mac.menu.sidebar", "Show or hide the sidebar"))
            }
        }
    }

    var body: some View {
        frame
        // works down to 760 × 520 (brand.md § 11); opens at 1180 × 780 (MacApp's defaultSize)
        .frame(minWidth: 760, minHeight: 520)
        .navigationTitle(title)
        #if DEBUG
        .task {
            // ext/<id>/menubar: the menu bar's live item drawn in a window once the live document has come
            guard ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("/menubar") == true else { return }
            try? await Task.sleep(for: .seconds(2))
            openWindow(id: MacLiveDev.sceneID)
        }
        .task {
            // a route's module, once the sidebar has its rows (a selection made before they come is dropped)
            guard MacWindow.devRoute else { return }
            try? await Task.sleep(for: .seconds(1))
            if selection?.module != app.openModule { selection = MacPlace(app.openModule) }
        }
        #endif
        // OwnWing's notifications: every 60 s while the app runs (one window at a time asks; another takes over)
        .task {
            while !Task.isCancelled {
                await app.notifications.watch()
                try? await Task.sleep(for: .seconds(Notifications.pollSeconds))
            }
        }
        // Home's bell, or a tapped summary alert: the inbox in the window in front
        .onChange(of: app.notifications.inboxRequests) { _, _ in
            guard active == .key else { return }
            selection = .notifications
        }
        .focusedSceneValue(\.macPlace, $selection)
        .focusedSceneValue(\.macSidebar, $sidebarShown)
        .onAppear {
            // a window restored from last time opens where it was; a new one where the app is
            var restored = saved.isEmpty ? nil : ModuleID(rawValue: saved)
            // a screenshot's route opens where it says, not where the last run's window was
            if MacWindow.devRoute { restored = nil }
            selection = MacPlace(restored.flatMap { app.modules.contains($0) ? $0 : nil } ?? app.openModule)
        }
        // a pick in the sidebar opens it; Home forgets what Home had opened (the iPhone's "‹ Home")
        .onChange(of: selection) { _, s in
            // no selection isn't a place: the sidebar's list drops a selection whose row isn't there yet (a module
            // still connecting); the content keeps showing what the app has open, and nothing navigates
            guard let s else { return }
            saved = s.module?.rawValue ?? ""
            guard active == .key, s.module != app.openModule else { return }
            app.open(s.module)
        }
        // what the app opens shows in the window in front
        .onChange(of: app.openModule) { _, m in
            guard active == .key || MacWindow.devRoute, selection?.module != m else { return }
            selection = MacPlace(m)
        }
        // the window in front is the one the app's "open" and "Home" speak to
        .onChange(of: active) { _, a in
            if a == .key { app.focus(selection?.module) }
        }
    }

    /// A Debug build launched at a route (the screenshots, launched behind other windows): it opens what the route
    /// opens, whether or not its window is in front yet.
    static var devRoute: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] != nil
        #else
        false
        #endif
    }

    var title: String {
        if selection == .notifications { return t("ios.notifications.title", "Notifications") }
        return (selection ?? MacPlace(app.openModule)).module?.title ?? t("ios.ui.home", "Home")
    }
}

/// The sidebar: Home, then the apps as Home groups them (Workspace, More apps), each with its mark; an app OwnWing
/// lists without a module here opens in the browser.
struct MacSidebar: View {
    @Binding var selection: MacPlace?
    @Environment(AppModel.self) private var app
    @Environment(\.openURL) private var openURL

    var body: some View {
        let mine = app.modules
        let core = mine.filter { app.isCore($0) }
        let more = mine.filter { !app.isCore($0) }
        let web = app.webApps
        List(selection: $selection) {
            Label(t("ios.ui.home", "Home"), systemImage: "house")
                .tag(MacPlace.home)
            // the inbox, under Home, with the unread count
            Label(t("ios.notifications.title", "Notifications"), systemImage: "bell")
                .badge(app.notifications.unread)
                .tag(MacPlace.notifications)
                .accessibilityIdentifier("mac.notifications")
            if !core.isEmpty || web.contains(where: \.core) {
                Section(t("ios.app.hub.workspace", "Workspace")) {
                    ForEach(core, id: \.self) { m in row(m) }
                    ForEach(web.filter(\.core)) { w in webRow(w) }
                }
            }
            if !more.isEmpty || web.contains(where: { !$0.core }) {
                Section(t("ios.app.hub.more_apps", "More apps")) {
                    ForEach(more, id: \.self) { m in row(m) }
                    ForEach(web.filter { !$0.core }) { w in webRow(w) }
                }
            }
        }
        .listStyle(.sidebar)
        // the system's source list: its row size is the person's (Sidebar icon size), section headers in small
        // secondary type; the glass behind it is the window's (MacWindow)
        .scrollContentBackground(.hidden)
    }

    func row(_ m: ModuleID) -> some View {
        Label {
            Text(m.title)
        } icon: {
            AppMark(m.mark, size: 16)
        }
        .opacity(app.connected.contains(m) || !app.isSetUp(m) ? 1 : 0.55)
        .tag(MacPlace.module(m))
    }

    func webRow(_ w: OwnWingAppEntry) -> some View {
        Button {
            if let u = w.url { openURL(u) }
        } label: {
            Label {
                HStack {
                    Text(w.title)
                    Spacer()
                    Image(systemName: "arrow.up.forward").font(.caption).foregroundStyle(.secondary)
                }
            } icon: {
                AppMark(w.mark, size: 16)
            }
        }
        .buttonStyle(.plain)
        .help(t("ios.ui.open_in_safari", "Open {app} in Safari", ["app": w.title]))
    }
}

struct MacSidebarKey: FocusedValueKey {
    typealias Value = Binding<Bool>
}

struct MacPlaceKey: FocusedValueKey {
    typealias Value = Binding<MacPlace?>
}

extension FocusedValues {
    /// The window in front's place, for the Go menu.
    var macPlace: Binding<MacPlace?>? {
        get { self[MacPlaceKey.self] }
        set { self[MacPlaceKey.self] = newValue }
    }
    /// The window in front's sidebar, for the View menu.
    var macSidebar: Binding<Bool>? {
        get { self[MacSidebarKey.self] }
        set { self[MacSidebarKey.self] = newValue }
    }
}
