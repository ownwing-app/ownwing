import SwiftUI
import OwnWingCore
import OwnWingUI
import UICore

/// The extension's accessory (packages/contracts/ui/README.md § 2.1, revision 3): a one-line screen document drawn on every screen of
/// the extension. One instance, held in the extension's navigation container (`AdaptiveRootView`), not in each screen, so
/// its state, sources and timers live on through pushes and pops. It goes with the container.
@MainActor @Observable
final class UIAccessoryHost {
    let model: UIScreenModel
    /// the tab views on screen that draw it (`.tabViewBottomAccessory`): while any is, the floating capsule stays away
    var tabViews = 0
    /// ambient screens on top (revision 4, § 2.3): while any is, the accessory isn't drawn
    var ambientScreens = 0
    static let maxHeight: CGFloat = 52

    init(path: String, context: AdaptiveContext, navigator: UINavigator) {
        model = UIScreenModel(path: path, context: context, navigator: navigator, isAccessory: true)
        // after every successful `http` other than GET on any screen of the extension, its sources refresh (§ 2.1)
        context.mutationHandler = { [weak self] in
            guard let self else { return }
            Task { await self.model.refresh(nil) }
        }
    }

    /// What it draws: nothing when its `body`'s `if` is falsy, a `repeat` gives no items, or the document failed.
    func nodes() -> [UINode] {
        guard model.phase == .ready, let doc = model.document else { return [] }
        return UICtx(screen: model, scope: model.scope).resolve(doc.body)
    }

    func stop() {
        model.stop()
        model.context.mutationHandler = nil
    }
}

private struct UIAccessoryKey: EnvironmentKey { static let defaultValue: UIAccessoryHost? = nil }
extension EnvironmentValues {
    var uiAccessory: UIAccessoryHost? {
        get { self[UIAccessoryKey.self] }
        set { self[UIAccessoryKey.self] = newValue }
    }
}

/// The accessory's body, one line at most 52 points tall (taller is clipped), one accessibility element.
struct UIAccessoryContent: View {
    let host: UIAccessoryHost
    /// the floating capsule: its own material; in a tab view the system draws the bar
    var capsule = false

    var body: some View {
        let nodes = host.nodes()
        if !nodes.isEmpty {
            let ctx = UICtx(screen: host.model, scope: host.model.scope)
            HStack(spacing: 0) {
                ForEach(nodes) { UIBlockView(node: $0) }
            }
            .environment(\.uiCtx, ctx)
            .tint(ctx.accent)
            #if os(macOS)
            // the Mac: a bar along the window's bottom edge, 8 inside, the system's bar material and a hairline on top
            // (brand.md § 11: no floating bars over content), in a tab view and out of one alike
            .padding(.horizontal, 8)
            .frame(maxWidth: .infinity, maxHeight: UIAccessoryHost.maxHeight)
            .clipped()
            .padding(.vertical, 8)
            .background(.bar)
            .overlay(alignment: .top) { Divider() }
            .accessibilityElement(children: .contain)
            #else
            // the pill's own inset (`sm`, 8), the same on the web and Android; the document spaces its parts
            .padding(.horizontal, 8)
            .frame(maxWidth: .infinity, minHeight: capsule ? 44 : nil, maxHeight: UIAccessoryHost.maxHeight)
            .clipped()
            .uiIf(capsule) {
                $0.background(.regularMaterial, in: Capsule())
                    .overlay(Capsule().strokeBorder(Color(.separator).opacity(0.5), lineWidth: 0.5))
                    .shadow(color: .black.opacity(0.12), radius: 10, y: 2)
                    .padding(.horizontal, 16)
                    .padding(.bottom, 8)
            }
            .accessibilityElement(children: .contain)
            #endif
        }
    }
}

/// Over the whole container: the capsule above the home indicator, unless a tab view on screen draws it as its bottom accessory.
struct UIAccessoryInset: ViewModifier {
    let host: UIAccessoryHost?

    func body(content: Content) -> some View {
        content
            .environment(\.uiAccessory, host)
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if let host, host.tabViews == 0, host.ambientScreens == 0 { UIAccessoryContent(host: host, capsule: true) }
            }
            .background {
                if let host {
                    // the document loads and its clock and sources run whether or not it draws anything
                    Color.clear.modifier(UIScreenLifecycle(model: host.model))
                }
            }
            .overlay { if let host { Color.clear.modifier(UIToastsAndQuestions(model: host.model)) } }
    }
}

/// A tab view's own place for it: iOS 26's bottom accessory, enabled only while the accessory draws something.
struct UITabAccessory: ViewModifier {
    let host: UIAccessoryHost?

    func body(content: Content) -> some View {
        if let host {
            let visible = !host.nodes().isEmpty && host.ambientScreens == 0
            Group {
                #if os(macOS)
                // the Mac's tab view has no bottom accessory: the same bar along the window's bottom edge
                content.safeAreaInset(edge: .bottom, spacing: 0) { if visible { UIAccessoryContent(host: host) } }
                #else
                if #available(iOS 26.1, *) {
                    content.tabViewBottomAccessory(isEnabled: visible) { UIAccessoryContent(host: host) }
                } else {
                    content.tabViewBottomAccessory { UIAccessoryContent(host: host) }
                }
                #endif
            }
            .onAppear { host.tabViews += 1 }
            .onDisappear { host.tabViews -= 1 }
        } else {
            content
        }
    }
}
