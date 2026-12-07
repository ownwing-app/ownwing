import SwiftUI
import OwnWingCore


/// One app in the launcher: a native module, or (`url` set) an app OwnWing lists that this
/// iPhone has no module for, which opens in Safari.
public struct OwnWingAppEntry: Identifiable, Sendable {
    public let id: String
    public let title: String
    public let subtitle: String
    public let mark: AppMark.Kind
    public let url: URL?
    /// OwnWing's own app (the launcher's "OwnWing apps" group), not an extension ("More apps")
    public let core: Bool
    public init(id: String, title: String, subtitle: String, mark: AppMark.Kind, url: URL? = nil, core: Bool = true) {
        self.id = id; self.title = title; self.subtitle = subtitle; self.mark = mark; self.url = url; self.core = core
    }
}

/// Every app, and how to open one (nil: the OwnWing hub). Set at the root, read by the launcher.
public struct OwnWingApps: Sendable {
    public let entries: [OwnWingAppEntry]
    public let current: String?
    let open: @MainActor @Sendable (String?) -> Void
    /// shows the launcher (set by whoever presents it: the module's root)
    public var show: (@MainActor @Sendable () -> Void)?
    public init(entries: [OwnWingAppEntry], current: String?, open: @escaping @MainActor @Sendable (String?) -> Void, show: (@MainActor @Sendable () -> Void)? = nil) {
        self.entries = entries; self.current = current; self.open = open; self.show = show
    }
    @MainActor public func callAsFunction(_ id: String?) { open(id) }
}

private struct OwnWingAppsKey: EnvironmentKey { static let defaultValue: OwnWingApps? = nil }
public extension EnvironmentValues {
    var ownwingApps: OwnWingApps? {
        get { self[OwnWingAppsKey.self] }
        set { self[OwnWingAppsKey.self] = newValue }
    }
}

/// The launcher: OwnWing and every app, a tap away ("All apps" in an app's menu).
public struct AppLauncher: View {
    let apps: OwnWingApps
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    @State private var shown = false
    public init(apps: OwnWingApps) { self.apps = apps }

    var ownwingApps: [OwnWingAppEntry] { apps.entries.filter(\.core) }
    var moreApps: [OwnWingAppEntry] { apps.entries.filter { !$0.core } }

    /// Tall enough for every app: the title row, then each group's heading and its tiles, four to a
    /// row (OwnWing is the first tile of the first group).
    var height: CGFloat {
        func rows(_ n: Int) -> CGFloat { CGFloat((n + 3) / 4) }
        func group(_ n: Int) -> CGFloat { 18 + 18 + rows(n) * 86 + (rows(n) - 1) * 18 }
        var h: CGFloat = 28 + 32 + 18 + 16 + group(ownwingApps.count + 1)
        if !moreApps.isEmpty { h += 18 + 18 + group(moreApps.count) }
        return h
    }

    /// a tile's mark: 62 on the iPhone, 48 in a Mac sheet
    static let tile: CGFloat = AppleDevice.isMac ? 48 : 62

    private let columns = [GridItem(.flexible(), spacing: 14), GridItem(.flexible(), spacing: 14), GridItem(.flexible(), spacing: 14), GridItem(.flexible())]

    func head(_ text: String) -> some View {
        Text(text).font(.footnote.weight(.semibold)).foregroundStyle(Palette.label2).frame(height: 18, alignment: .leading)
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack {
                Text(t("ios.ui.your_apps", "Your apps")).font(.system(size: Metrics.type(22), weight: .bold)).tracking(-0.4)
                Spacer()
                Button { dismiss() } label: {
                    Image(systemName: "xmark").font(.system(size: Metrics.type(14), weight: .semibold)).frame(width: 32, height: 32)
                }
                .buttonStyle(.plain)
                .background(.thinMaterial, in: Circle())
                .accessibilityLabel(t("ios.ui.close", "Close"))
                #if os(macOS)
                .keyboardShortcut(.cancelAction)
                #endif
            }
            head(t("ios.ui.ownwing_apps", "OwnWing apps"))
            LazyVGrid(columns: columns, spacing: 18) {
                tile(id: nil, title: t("ios.ui.ownwing", "OwnWing"), mark: .home, index: 0)
                ForEach(Array(ownwingApps.enumerated()), id: \.element.id) { i, e in
                    tile(id: e.id, title: e.title, mark: e.mark, url: e.url, index: i + 1)
                }
            }
            if !moreApps.isEmpty {
                head(t("ios.ui.more_apps", "More apps")).padding(.top, 18)
                LazyVGrid(columns: columns, spacing: 18) {
                    ForEach(Array(moreApps.enumerated()), id: \.element.id) { i, e in
                        tile(id: e.id, title: e.title, mark: e.mark, url: e.url, index: ownwingApps.count + i + 1)
                    }
                }
            }
        }
        .padding(.horizontal, 20)
        .padding(.top, 28)
        .padding(.bottom, 20)
        .frame(maxHeight: .infinity, alignment: .top)
        #if os(macOS)
        // a Mac sheet: its content's height, 460 wide; Escape closes it
        .frame(width: 460)
        .fixedSize(horizontal: false, vertical: true)
        #else
        .presentationDetents([.height(height)])
        .presentationCornerRadius(32)
        #endif
        .onAppear { shown = true }
    }

    /// `url`: an app without a native module, opened in Safari (a small arrow on its tile says so).
    func tile(id: String?, title: String, mark: AppMark.Kind, url: URL? = nil, index: Int) -> some View {
        let current = url == nil && apps.current == id
        return Button {
            Haptics.impact(.medium)
            if let url {
                openURL(url)
            } else if !current {
                // picked first, then the sheet goes; its presenter opens the pick once it has gone
                apps(id)
            }
            dismiss()
        } label: {
            VStack(spacing: 8) {
                AppMark(mark, size: Self.tile)
                    .overlay(RoundedRectangle(cornerRadius: Self.tile * 28 / 120, style: .continuous).strokeBorder(Palette.accent.opacity(current ? 1 : 0), lineWidth: 2).padding(-4))
                    .overlay(alignment: .bottomTrailing) {
                        if url != nil {
                            Image(systemName: "arrow.up.forward")
                                .font(.system(size: Metrics.type(9), weight: .bold))
                                .foregroundStyle(Palette.label2)
                                .frame(width: 20, height: 20)
                                .background(Palette.card, in: Circle())
                                .shadow(color: .black.opacity(0.15), radius: 2, y: 1)
                                .offset(x: 5, y: 5)
                        }
                    }
                Text(title).font(.system(size: Metrics.type(13), weight: current ? .semibold : .medium)).foregroundStyle(.primary).lineLimit(1)
            }
            .scaleEffect(shown ? 1 : 0.6)
            .opacity(shown ? 1 : 0)
            .animation(.spring(response: 0.45, dampingFraction: 0.75).delay(Double(index) * 0.05), value: shown)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(current ? t("ios.ui.open_now", "{app}, open now", ["app": title]) : url != nil ? t("ios.ui.open_in_safari", "Open {app} in Safari", ["app": title]) : t("ios.ui.open_app", "Open {app}", ["app": title]))
    }
}
