import SwiftUI
import OwnWingUI
import PhotosCore
import OwnWingCore

/// The folder's path above its title, like the web's `FolderPath` (App.tsx): Photos › 2024 › Trips
/// › Paris. Every parent goes straight to that folder; the open folder is shown, not a link. A long
/// path scrolls sideways and opens scrolled to its end, so the open folder is in view (the web
/// folds the middle into a menu instead; on a phone every part stays one tap away).
struct FolderBreadcrumb: View {
    let path: String
    @Environment(\.photos) private var style
    @Environment(\.photosGoToFolder) private var goTo
    @ScaledMetric(relativeTo: .subheadline) private var maxPart: CGFloat = 168

    var body: some View {
        let segments = FolderPath(path).segments
        ScrollView(.horizontal) {
            HStack(spacing: 0) {
                ForEach(Array(segments.enumerated()), id: \.element.id) { i, s in
                    if i > 0 {
                        Image(systemName: "chevron.forward")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(PhotosTokens.ink3)
                            .accessibilityHidden(true)
                    }
                    if s.isCurrent { here(s) } else { link(s) }
                }
            }
            // the crumbs carry 6 pt of their own, so the text lines up with the title at 16
            .padding(.horizontal, 10)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        .defaultScrollAnchor(.trailing, for: .initialOffset)
        .font(.subheadline.weight(.medium))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(t("ios.photos.folder_path", "Folder path"))
    }

    @ViewBuilder func link(_ s: FolderPath.Segment) -> some View {
        let label = HStack(spacing: 5) {
            if s.path.isEmpty { Image(systemName: "folder") }
            Text(s.name).lineLimit(1).truncationMode(.middle)
        }
        .frame(maxWidth: maxPart)
        Group {
            if let goTo {
                Button { goTo(s.path) } label: { label }
            } else {
                NavigationLink(value: PhotosRoute.folder(s.path)) { label }
            }
        }
        .buttonStyle(CrumbStyle())
        .accessibilityLabel(t("ios.photos.go_to_folder", "Go to folder {name}", ["name": s.name]))
        .help(s.path.isEmpty ? t("ios.photos.library", "Library") : s.name)
    }

    func here(_ s: FolderPath.Segment) -> some View {
        HStack(spacing: 5) {
            Image(systemName: "folder.fill").foregroundStyle(style.accent.text)
            Text(s.name).lineLimit(1)
        }
        .fontWeight(.semibold)
        .foregroundStyle(PhotosTokens.ink)
        .padding(.horizontal, 6)
        .frame(minHeight: 36)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(t("ios.photos.current_folder", "{name}, current folder", ["name": s.name]))
    }
}

/// A crumb: quiet ink, a soft well and a small press while held (the web's `.fp-part`).
private struct CrumbStyle: ButtonStyle {
    @Environment(\.photos) private var style
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(configuration.isPressed ? PhotosTokens.ink : PhotosTokens.ink2)
            .padding(.horizontal, 6)
            .frame(minHeight: 36)
            .background(configuration.isPressed ? PhotosTokens.surface2 : .clear, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .contentShape(Rectangle().inset(by: -4))
            .scaleEffect(configuration.isPressed ? 0.96 : 1)
            .animation(style.spring, value: configuration.isPressed)
    }
}

// MARK: going to a folder in this stack

private struct GoToFolderKey: EnvironmentKey {
    static let defaultValue: (@MainActor (String) -> Void)? = nil
}

extension EnvironmentValues {
    /// Set by each Photos navigation stack: lands on a folder, back down the stack when it is there
    /// (`FolderJump`). Nil outside a stack that set it; crumbs then push.
    var photosGoToFolder: (@MainActor (String) -> Void)? {
        get { self[GoToFolderKey.self] }
        set { self[GoToFolderKey.self] = newValue }
    }
}

extension PhotosRoute {
    /// A folder by its path, named like the web: the last part, or "Folders" at the root.
    static func folder(_ path: String) -> PhotosRoute {
        let p = FolderPath(path)
        return .folder(path: p.path, name: p.path.isEmpty ? t("ios.photos.folders", "Folders") : p.name)
    }

    var folderPath: String? {
        if case .folder(let p, _) = self { return p }
        return nil
    }
}

extension View {
    /// Lets the folder crumbs inside this stack go back to a folder already in `path`, or put it
    /// in place of the folders on top (FolderJump).
    func photosFolderJumps(_ path: Binding<[PhotosRoute]>) -> some View {
        environment(\.photosGoToFolder) { target in
            let stack = path.wrappedValue
            let plan = FolderJump.plan(stack: stack.map(\.folderPath), to: target)
            var next = Array(stack.prefix(plan.keep))
            if plan.push { next.append(.folder(target)) }
            if next != stack { path.wrappedValue = next }
        }
    }
}

/// A navigation stack for Photos' tabs and covers: its own path, so folder crumbs can jump in it and
/// the toolbar's search and the account menu's Backup and Settings can push onto it.
struct PhotosStack<Content: View>: View {
    @State private var path: [PhotosRoute] = []
    let content: Content
    init(@ViewBuilder content: () -> Content) { self.content = content() }
    var body: some View {
        NavigationStack(path: $path) { content.photosDestinations() }
            .reportsModuleDepth(path.count)
            .photosFolderJumps($path)
            .photosPushes($path)
    }
}
