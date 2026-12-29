import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// A module's screens: the root screen in a navigation stack, pushed screens, sheets.
struct AdaptiveRootView: View {
    let module: AdaptiveModule
    @State private var navigator = UINavigator()
    @State private var root: UIScreenRef?
    /// the extension's accessory (revision 3): one instance for all its screens
    @State private var accessory: UIAccessoryHost?

    var body: some View {
        @Bindable var nav = navigator
        let ref = root ?? UIScreenRef(path: module.entry)
        NavigationStack(path: $nav.stack) {
            UIScreenHost(ref: ref, navigator: navigator, context: module.context, isRoot: true)
                .id(ref.id)
                .roomStack()
                .navigationDestination(for: UIScreenRef.self) { r in
                    UIScreenHost(ref: r, navigator: navigator, context: module.context, isRoot: false).roomPage()
                }
        }
        .reportsModuleDepth(nav.stack.count)
        // its own language, and that language's direction: English screens read left to right in an Arabic app
        .environment(\.locale, module.context.locale)
        .environment(\.layoutDirection, module.context.language.rightToLeft ? .rightToLeft : .leftToRight)
        .onAppear {
            if root == nil { root = ref }
            navigator.replaceFirst = { root = $0 }
            if accessory == nil, let path = module.accessory { accessory = UIAccessoryHost(path: path, context: module.context, navigator: navigator) }
        }
        .onDisappear { accessory?.stop(); accessory = nil }
        // a tap on the live activity or one of its alerts opens its screen (§ 2.2 `open`)
        .task { pushPendingOpen() }
        .onReceive(NotificationCenter.default.publisher(for: AdaptiveModule.openNotification)) { n in
            if n.object as? String == module.appID { pushPendingOpen() }
        }
        .onChange(of: ref.id) { navigator.prune(keeping: Set(navigator.stack.map(\.id) + [ref.id])) }
        .onChange(of: navigator.stack) {
            navigator.prune(keeping: Set(navigator.stack.map(\.id) + [ref.id]))
            // a failed accessory is tried again with the next screen (§ 2.1)
            if let accessory, case .failed = accessory.model.phase { Task { await accessory.model.reload() } }
        }
        .modifier(UIAccessoryInset(host: accessory))
        .modifier(UIModals(navigator: navigator, context: module.context))
    }
}

extension AdaptiveRootView {
    func pushPendingOpen() {
        guard let path = module.takePendingOpen() else { return }
        navigator.sheet = nil
        navigator.cover = nil
        navigator.stack = [UIScreenRef(path: path)]
    }
}

/// The sheets and full-screen covers a navigator presents: each with a stack of its own.
struct UIModals: ViewModifier {
    @Bindable var navigator: UINavigator
    let context: AdaptiveContext

    func body(content: Content) -> some View {
        content
            .sheet(item: $navigator.sheet) { ref in UIModal(ref: ref, parent: navigator, context: context) }
            .fullScreenCover(item: $navigator.cover) { ref in UIModal(ref: ref, parent: navigator, context: context) }
    }
}

struct UIModal: View {
    let ref: UIScreenRef
    let parent: UINavigator
    let context: AdaptiveContext
    @State private var navigator: UINavigator?
    /// what `replace` put in the first screen's place
    @State private var first: UIScreenRef?

    var body: some View {
        let ref = first ?? self.ref
        let nav = navigator ?? UINavigator(isModal: true, parent: parent)
        ModalStack(ref: ref, navigator: nav, context: context)
            .onAppear {
                if navigator == nil { navigator = nav }
                nav.replaceFirst = { first = $0 }
            }
            .onChange(of: ref.id) { nav.prune(keeping: Set(nav.stack.map(\.id) + [ref.id])) }
    }
}

private struct ModalStack: View {
    let ref: UIScreenRef
    @Bindable var navigator: UINavigator
    let context: AdaptiveContext
    var body: some View {
        NavigationStack(path: $navigator.stack) {
            UIScreenHost(ref: ref, navigator: navigator, context: context, isRoot: true)
                .id(ref.id)
                .navigationDestination(for: UIScreenRef.self) { r in UIScreenHost(ref: r, navigator: navigator, context: context, isRoot: false) }
        }
        .environment(\.uiInSheet, true)
        .modifier(UIModals(navigator: navigator, context: context))
        .tint(context.accent.room.text)
    }
}

/// One screen of a navigator, made once.
struct UIScreenHost: View {
    let ref: UIScreenRef
    let navigator: UINavigator
    let context: AdaptiveContext
    let isRoot: Bool

    var body: some View {
        UIScreenView(model: navigator.model(for: ref, context: context), isRoot: isRoot)
    }
}

/// A screen document on the screen: title, toolbar, search, body, toasts, the offline banner (§ 2).
struct UIScreenView: View {
    let model: UIScreenModel
    let isRoot: Bool
    @Environment(\.uiInSheet) private var inSheet
    @Environment(\.goHome) private var goHome
    /// The host's Notifications for this extension (its bell), not the extension's own screens'
    @Environment(\.moduleNotifications) private var notifications
    @State private var query = ""
    @State private var queryTask: Task<Void, Never>?
    /// revision 4: an ambient screen's dim, Close button and own light or dark (§ 2.3)
    @State private var ambientState: UIAmbientState
    @State private var tabTitles = UITabTitles()

    init(model: UIScreenModel, isRoot: Bool) {
        self.model = model
        self.isRoot = isRoot
        _ambientState = State(initialValue: UIAmbientState(app: model.context.appID))
    }

    var body: some View {
        let ctx = UICtx(screen: model, scope: model.scope)
        let doc = model.document
        let ambient = model.ambientSpec(doc)
        let title = ctx.text(doc?.title) ?? ""
        // a screen of tabs: its pages carry the large title (UITabTitle.swift)
        let tabbed = ambient == nil && doc?.largeTitle == true && doc?.body.type == "tabs"
        let large = ambient == nil && doc?.largeTitle == true && !tabbed
        content(ctx, doc, ambient: ambient)
            .modifier(UILargeTitle(title: large ? title : nil, subtitle: ctx.text(doc?.subtitle)))
            .environment(\.uiTabTitles, tabbed ? tabTitles : nil)
            .navigationTitle(title)
            .navigationSubtitle(large ? "" : ctx.text(doc?.subtitle) ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if ambient == nil { toolbar(ctx, doc) }
                if tabbed { ToolbarItem(placement: .principal) { UITabBarTitle(text: title, titles: tabTitles) } }
            }
            .modifier(UIScreenSearch(model: model, ctx: ctx, doc: ambient == nil ? doc : nil, query: $query, queryTask: $queryTask))
            .modifier(UIScreenOverlays(model: model))
            .modifier(UIDocShortcuts(model: model, ctx: ctx))
            .modifier(UIAmbientChrome(model: model, spec: ambient, state: ambientState, title: title, isRoot: isRoot))
            .modifier(UIScreenLifecycle(model: model))
            .modifier(UIAmbientAppearance(on: ambient != nil, state: ambientState))
            .tint(ctx.accentText)
    }

    @ViewBuilder func content(_ ctx: UICtx, _ doc: UIScreenDocument?, ambient: UIAmbient?) -> some View {
        Group {
            switch model.phase {
            case .loading:
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            case .failed(let why):
                Moment(.broken, title: t("ios.ui.cant_open", "Couldn't open this"), message: why, height: 200) {
                    Button(t("ios.ui.try_again", "Try again")) { Task { await model.reload() } }.buttonStyle(.room(.ink))
                }
            case .tooLarge:
                Moment(.broken, title: t("ios.ui.screen_too_large", "This screen is too large"))
            case .newer:
                UIPlaceholder().padding()
            case .ready:
                if let doc {
                    if let ambient {
                        UIAmbientBody(spec: ambient, state: ambientState) { UIScreenBody(doc: doc, ctx: ctx).environment(\.uiCtx, ctx) }
                    } else {
                        UIScreenBody(doc: doc, ctx: ctx).environment(\.uiCtx, ctx)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background { if ambient == nil { Palette.bg.ignoresSafeArea() } }
    }

    @ToolbarContentBuilder func toolbar(_ ctx: UICtx, _ doc: UIScreenDocument?) -> some ToolbarContent {
        if isRoot && !inSheet && goHome != nil {
            RoomTool(.topBarLeading) { OwnWingHubButton(ModuleID(rawValue: model.context.appID).mark) }
        }
        if isRoot && inSheet {
            ToolbarItem(placement: .topBarLeading) { Button(t("ios.ui.close", "Close")) { model.back() } }
        }
        if let doc { UIToolbarContent(items: doc.toolbar.map { JSON.map($0.raw) }, ctx: ctx, painted: !inSheet) }
        if isRoot && !inSheet && notifications != nil {
            RoomTool { ModuleNotificationsButton() }
        }
    }
}

/// The screen's search field: its text goes to `state.<bind>` 300 ms after the last key (§ 2).
struct UIScreenSearch: ViewModifier {
    let model: UIScreenModel
    let ctx: UICtx
    let doc: UIScreenDocument?
    @Binding var query: String
    @Binding var queryTask: Task<Void, Never>?

    func body(content: Content) -> some View {
        if let bind = doc?.searchBind {
            content
                .searchable(text: $query, prompt: ctx.text(doc?.searchPlaceholder) ?? t("ios.ui.search", "Search"))
                .onSubmit(of: .search) { ctx.fire(doc?.searchSubmit ?? []) }
                .onChange(of: query) { _, q in
                    queryTask?.cancel()
                    queryTask = Task {
                        try? await Task.sleep(for: .milliseconds(300))
                        if !Task.isCancelled { model.setState([(bind, .string(q))], animate: nil) }
                    }
                }
        } else {
            content
        }
    }
}

/// The offline banner, toasts and the question a `confirm` asks.
struct UIScreenOverlays: ViewModifier {
    let model: UIScreenModel

    func body(content: Content) -> some View {
        content
            .safeAreaInset(edge: .top, spacing: 0) { if model.isOffline && model.phase == .ready { OfflineBanner(since: model.offlineSince) } }
            .modifier(UIToastsAndQuestions(model: model))
    }
}

/// Toasts (with their one button) and the question a `confirm` asks.
struct UIToastsAndQuestions: ViewModifier {
    let model: UIScreenModel

    func body(content: Content) -> some View {
        content
            .overlay(alignment: .top) {
                if let toast = model.currentToast {
                    ToastView(toast: toast) { model.runToastAction(toast) }.transition(.move(edge: .top).combined(with: .opacity)).padding(.top, 8)
                }
            }
            .alert(model.pendingConfirmation?.title ?? "", isPresented: Binding(get: { model.pendingConfirmation != nil }, set: { _ in }), presenting: model.pendingConfirmation) { c in
                Button(c.confirm, role: c.destructive ? .destructive : nil) { model.pendingConfirmation = nil; c.answer(true) }
                Button(c.cancel, role: .cancel) { model.pendingConfirmation = nil; c.answer(false) }
            } message: { c in
                if let m = c.message { Text(verbatim: m) }
            }
    }
}

/// Loading, `env` (width, appearance, reduced motion), coming back to the screen.
struct UIScreenLifecycle: ViewModifier {
    let model: UIScreenModel
    @Environment(\.colorScheme) private var scheme
    @Environment(\.ownwingReducedMotion) private var reduced
    @Environment(\.accessibilityReduceMotion) private var systemReduced
    @Environment(\.scenePhase) private var phase
    @State private var seen = false

    func body(content: Content) -> some View {
        let reduce = reduced || systemReduced
        let dark = scheme == .dark
        content
            .onGeometryChange(for: UIBodySize.self) { UIBodySize.of($0) } action: { model.env.set(screen: $0) }
            .task {
                model.env.set(notifications: UINotifications.shared.status, colorScheme: dark ? "dark" : "light", reducedMotion: reduce)
                await model.load()
            }
            .task { await UINotifications.shared.refresh() }
            .onChange(of: UINotifications.shared.status) { _, s in model.env.set(notifications: s) }
            .onChange(of: dark) { model.env.set(colorScheme: dark ? "dark" : "light") }
            .onChange(of: reduce) { model.env.set(reducedMotion: reduce) }
            .onAppear {
                model.appear()
                if seen { model.comeBack() }
                seen = true
            }
            .onDisappear { model.disappear() }
            .onChange(of: phase) {
                if phase == .active && seen { model.comeBack() }
                // the person may have changed it in Settings while away (§ 8.3 `env.notifications`)
                if phase == .active { Task { await UINotifications.shared.refresh() } }
            }
            .accessibilityAction(.escape) { model.back() }
    }
}

/// The body: a `list`, `settings`, `form` or `scroll` as it is, anything else in a vertical scroll
/// unless it holds scrolling content of its own (§ 5.4).
struct UIScreenBody: View {
    let doc: UIScreenDocument
    let ctx: UICtx

    var body: some View {
        let nodes = ctx.resolve(doc.body)
        let selfScrolling = Self.scrolls(doc.body)
        Group {
            if nodes.count == 1, let n = nodes.first, ["empty", "progress"].contains(n.block.type) {
                UIBlockView(node: n).frame(maxWidth: .infinity, maxHeight: .infinity).environment(\.uiWholePage, true)
            } else if selfScrolling {
                VStack(spacing: 0) { ForEach(nodes) { UIBlockView(node: $0) } }
            } else {
                ScrollView {
                    VStack(spacing: 0) { ForEach(nodes) { UIBlockView(node: $0) } }
                        .frame(maxWidth: .infinity, alignment: .topLeading)
                }
                .environment(\.uiScrollAxes, [.vertical])
            }
        }
    }

    /// The block, or what it holds at the top, scrolls by itself.
    static func scrolls(_ b: UIBlock) -> Bool {
        if ["list", "settings", "form", "scroll", "tabs", "detail", "empty", "progress"].contains(b.type) { return true }
        if b.type == "repeat" { return b.block("template").map(scrolls) ?? false }
        if b.type == "if" { return [b.block("then"), b.block("else")].contains { $0.map(scrolls) ?? false } }
        if b.type == "switch" { return (b["cases"]?.map?.values ?? []).contains { UIBlock($0).map(scrolls) ?? false } }
        return b.children.contains(where: scrolls)
    }
}

struct OfflineBanner: View {
    let since: String?
    var body: some View {
        let when: String = {
            guard let since, case .instant(let ms)? = UIDate.parse(since) else { return "" }
            return Date(timeIntervalSince1970: Double(ms) / 1000).formatted(.dateTime.hour().minute().locale(I18n.locale))
        }()
        HStack(spacing: 6) {
            Image(systemName: "icloud.slash")
            Text(verbatim: when.isEmpty ? t("ios.ui.offline", "Offline") : t("ios.ui.offline_updated", "Offline · updated {time}", ["time": when]))
        }
        .font(.footnote.weight(.medium))
        .foregroundStyle(Brand.ink)
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Brand.goldSoft, in: Capsule())
        .frame(maxWidth: .infinity)
        .padding(.top, 14)
        .accessibilityElement(children: .combine)
    }
}

struct ToastView: View {
    let toast: UIToast
    /// the toast's button was tapped (revision 3: `action`, "Undo")
    var onAction: () -> Void = {}
    var body: some View {
        ToastBar(toast.message, symbol: toast.style == "success" ? "checkmark.circle.fill" : (toast.style == "error" ? "exclamationmark.triangle.fill" : nil)) {
            if let action = toast.action { Button(action.label, action: onAction).buttonStyle(ToastButtonStyle()) }
        }
        .padding(.horizontal, 16)
        .accessibilityElement(children: toast.action == nil ? .combine : .contain)
        .accessibilityAddTraits(.updatesFrequently)
    }
}

extension UIBodySize {
    /// A view's size: one that keeps to the safe area stops at the bars around it (§ 5.6). (A GeometryProxy's
    /// `safeAreaInsets` are its container's, already outside such a view: never take them off again.)
    static func of(_ p: GeometryProxy) -> UIBodySize {
        UIBodySize(width: Double(p.size.width), height: Double(p.size.height))
    }
}

/// A screen's large title, with its subtitle, on the wall.
private struct UILargeTitle: ViewModifier {
    let title: String?
    let subtitle: String?
    func body(content: Content) -> some View {
        if let title {
            content.roomTitle(title) { if let subtitle, !subtitle.isEmpty { Text(verbatim: subtitle).typeface(.label) } }
        } else { content }
    }
}
