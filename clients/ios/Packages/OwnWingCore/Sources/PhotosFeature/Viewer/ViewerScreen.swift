import SwiftUI
import AVKit
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The viewer (viewer/Viewer.tsx): the darkroom, swipe between photos, pinch and double-tap to
/// zoom, swipe down to close; the file name on top, the caption below, and every action.
struct ViewerScreen: View {
    let items: [TimelineItem]
    let start: Int
    /// What closing does instead of going back to the list (a photo Home opened: back to Home).
    var close: (() -> Void)? = nil
    @Environment(PhotosModel.self) private var model
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        ViewerContent(items: items, start: start, close: { if let close { close() } else { dismiss() } })
            .photosActions()
            .photosViewerHost()
            .interactiveDismissDisabled()
    }
}

private struct ViewerContent: View {
    @Environment(PhotosModel.self) private var model
    @Environment(PhotosActions.self) private var actions
    @Environment(\.photos) private var style
    @State private var list: [TimelineItem]
    @State private var current: UInt32
    @State private var chrome = true
    @State private var zoomed = false
    @State private var asset: Asset?
    @State private var info = false
    @State private var editing = false
    @State private var liveText = false
    @State private var pull: CGFloat = 0
    @State private var holdingLive = false
    @State private var path: [PhotosRoute] = []
    let close: () -> Void

    init(items: [TimelineItem], start: Int, close: @escaping () -> Void) {
        _list = State(initialValue: items)
        _current = State(initialValue: items.indices.contains(start) ? items[start].id : (items.first?.id ?? 0))
        self.close = close
    }

    var item: TimelineItem? { list.first { $0.id == current } }
    var body: some View {
        NavigationStack(path: $path) {
            ZStack {
                PhotosTokens.Dark.bg.opacity(1 - Double(pull) * 0.9).ignoresSafeArea()
                PhotoPager(items: list, current: $current, zoomed: $zoomed, pull: $pull, model: model,
                           currentKey: asset?.key, liveText: liveText,
                           chromeInsets: chrome ? (top: 110, bottom: 150) : (top: 0, bottom: 0),
                           onTap: { withAnimation(style.reducedMotion ? nil : .easeOut(duration: 0.2)) { chrome.toggle() } },
                           onClose: close)
                    .ignoresSafeArea()
                if holdingLive, let live = asset?.live_video_id {
                    LiveMotionLayer(videoID: live).ignoresSafeArea().allowsHitTesting(false).transition(.opacity)
                }
                if chrome && pull == 0 {
                    VStack(spacing: 0) {
                        topBar
                        if item?.isLive == true, asset?.live_video_id != nil { liveBadge }
                        Spacer()
                        caption
                        bottomBar
                    }
                    .transition(.opacity)
                }
            }
            .toolbar(.hidden, for: .navigationBar)
            .statusBarHidden(!chrome)
            .environment(\.colorScheme, .dark)
            .photosDestinations()
        }
        .photosFolderJumps($path)
        .task(id: current) { await loadAsset() }
        #if DEBUG
        .task {
            let r = ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] ?? ""
            try? await Task.sleep(for: .seconds(1.5))
            if r.hasSuffix("/viewer-info") { info = true }
            if r.hasSuffix("/viewer-edit") { editing = true }
        }
        #endif
        #if os(macOS)
        .inspector(isPresented: $info) {
            InfoSheet(id: current, asset: asset, reload: { await loadAsset() }) { route in
                info = false
                path.append(route)
            }
            .photosActions()
            .environment(\.colorScheme, .dark)
            // the darkroom's panel: the viewer's own dark, whatever the window's appearance
            .background(PhotosTokens.Dark.bg2.ignoresSafeArea())
            .inspectorColumnWidth(min: 260, ideal: 300, max: 380)
        }
        #else
        .sheet(isPresented: $info) {
            InfoSheet(id: current, asset: asset, reload: { await loadAsset() }) { route in
                info = false
                path.append(route)
            }
            .photosActions()
            .presentationDetents([.medium, .large])
            .presentationBackground(.regularMaterial)
        }
        #endif
        .fullScreenCover(isPresented: $editing, onDismiss: { Task { await loadAsset() } }) {
            if let item { EditorScreen(item: item, asset: asset) }
        }
        .onChange(of: model.generation) { Task { await loadAsset() } }
    }

    func loadAsset() async {
        let id = current
        let a = try? await model.api.asset(id)
        if id == current { asset = a; liveText = false }
    }

    // MARK: chrome

    var name: String { asset?.fileName ?? model.brief[current]?.name ?? "" }

    /// the chrome's round buttons: the iPhone's 44, a Mac toolbar button's 30
    var chromeSide: CGFloat { AppleDevice.isMac ? 30 : 44 }

    var topBar: some View {
        HStack(spacing: 10) {
            Button(action: close) { Image(systemName: "chevron.down").font(.system(size: Metrics.type(17), weight: .semibold)).frame(width: chromeSide, height: chromeSide) }
                .glassEffect(.regular.interactive(), in: Circle())
                .accessibilityLabel(t("ios.photos.back_to_the_library", "Back to the library"))
            VStack(spacing: 1) {
                Text(name).font(.system(size: Metrics.type(14), weight: .semibold)).lineLimit(1)
                if let it = item, !it.isUndated {
                    Text("\(PhotosFormat.datelineShort(it.taken)) · \(PhotosFormat.clock(it.taken))").font(.system(size: Metrics.type(11.5))).foregroundStyle(PhotosTokens.Dark.ink2)
                }
            }
            .frame(maxWidth: .infinity)
            Menu { moreMenu } label: { Image(systemName: "ellipsis").font(.system(size: Metrics.type(17), weight: .semibold)).frame(width: chromeSide, height: chromeSide) }
                .glassEffect(.regular.interactive(), in: Circle())
                .accessibilityLabel(t("ios.photos.more_actions", "More actions"))
        }
        .foregroundStyle(PhotosTokens.Dark.ink)
        .padding(.horizontal, 12)
        .padding(.top, 4)
    }

    var liveBadge: some View {
        Label(t("ios.photos.live", "LIVE"), systemImage: "livephoto")
            .font(.system(size: Metrics.type(12), weight: .bold))
            .padding(.horizontal, 10).frame(height: 30)
            .glassEffect(.regular.interactive(), in: Capsule())
            .foregroundStyle(.white)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, 16).padding(.top, 10)
            .onLongPressGesture(minimumDuration: 0.12, maximumDistance: 40, perform: {}, onPressingChanged: { down in
                withAnimation(.easeOut(duration: 0.15)) { holdingLive = down }
            })
            .accessibilityLabel(t("ios.photos.hold_to_play_the_live", "Hold to play the Live Photo"))
            .ownwingSensory(.impact(weight: .light), trigger: holdingLive)
    }

    @ViewBuilder var caption: some View {
        if let it = item {
            VStack(alignment: .leading, spacing: 3) {
                if it.isUndated {
                    Text(t("ios.photos.no_date", "No date")).font(.system(size: Metrics.type(17), weight: .semibold))
                } else {
                    Text(PhotosFormat.dateline(it.taken)).font(.system(size: Metrics.type(17), weight: .semibold))
                }
                let place = asset?.place?.label
                if let place { Label(place, systemImage: "mappin").font(.system(size: Metrics.type(13.5))).foregroundStyle(PhotosTokens.Dark.ink2) }
                if let d = asset?.description, !d.isEmpty { Text(d).font(.system(size: Metrics.type(14.5))).lineLimit(3) }
            }
            .foregroundStyle(PhotosTokens.Dark.ink)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 20).padding(.bottom, 10)
            .shadow(color: .black.opacity(0.5), radius: 8)
            .allowsHitTesting(false)
        }
    }

    var bottomBar: some View {
        HStack(spacing: 0) {
            barButton("square.and.arrow.up", t("ios.photos.share_2", "Share")) { Task { await actions.shareFiles([current], model: model) } }
            let fav = asset?.favorite ?? item?.isFavorite ?? false
            barButton(fav ? "heart.fill" : "heart", fav ? t("ios.photos.remove_from_favorites", "Remove from favorites") : t("ios.photos.add_to_favorites", "Add to favorites")) {
                Task { await model.favorite([current], !fav); await loadAsset() }
            }
            .foregroundStyle(fav ? Color(oklch: 0.66, 0.2, 18) : PhotosTokens.Dark.ink)
            .ownwingSensory(.impact(weight: .light), trigger: fav)
            barButton("info.circle", t("ios.photos.details", "Details")) { info = true }
            #if os(iOS)
            if asset?.lines == true || liveText {
                barButton(liveText ? "text.viewfinder" : "text.viewfinder", liveText ? t("ios.photos.done_with_text", "Done with the text") : t("ios.photos.select_text", "Select text in this photo")) { liveText.toggle() }
                    .foregroundStyle(liveText ? style.accent.accent : PhotosTokens.Dark.ink)
            }
            #endif
            if item?.isVideo == false { barButton("slider.horizontal.3", t("ios.photos.edit", "Edit")) { editing = true } }
            if item?.isTrashed == true || asset?.isTrashed == true {
                barButton("arrow.uturn.backward", t("ios.photos.restore", "Restore")) { Task { await model.restore([current]); removeCurrent() } }
            } else {
                barButton("trash", t("ios.photos.move_to_trash", "Move to trash")) { actions.trash([current]) { removeCurrent() } }
            }
        }
        .foregroundStyle(PhotosTokens.Dark.ink)
        .frame(height: AppleDevice.isMac ? 36 : 54)
        .glassEffect(.regular.interactive(), in: Capsule())
        // the Mac: a compact bar centred under the photo, as Photos for Mac's toolbar holds these
        .frame(maxWidth: AppleDevice.isMac ? 380 : .infinity)
        .padding(.horizontal, 16).padding(.bottom, AppleDevice.isMac ? 14 : 6)
    }

    func barButton(_ symbol: String, _ label: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: symbol).font(.system(size: Metrics.type(19), weight: .medium)).frame(maxWidth: .infinity, minHeight: AppleDevice.isMac ? 32 : 50) }
            .buttonStyle(.plain)
            .accessibilityLabel(label)
    }

    @ViewBuilder var moreMenu: some View {
        let id = current
        Section {
            Button { actions.open(.share(ids: [id], albumID: nil, title: "")) } label: { Label(t("ios.photos.share_link", "Share link"), systemImage: "link") }
            Button { Task { await actions.saveToPhotos([id], model: model) } } label: { Label(t("ios.photos.save_to_photos", "Save to Photos"), systemImage: "photo.badge.plus") }
            Button { Task { await actions.shareFiles([id], model: model) } } label: { Label(t("ios.photos.send_the_original", "Send the original"), systemImage: "square.and.arrow.up") }
            if let raw = asset?.raw_id { Button { Task { await actions.shareFiles([raw], model: model) } } label: { Label(t("ios.photos.download_the_dng", "Download the DNG"), systemImage: "camera.aperture") } }
        }
        Section {
            if let folder = asset?.folder {
                Button { path.append(.folder(folder)) } label: { Label(t("ios.photos.show_in_folder", "Show in folder"), systemImage: "folder") }
            }
            Button { path.append(.moreLike(id)) } label: { Label(t("ios.photos.more_like_this", "More like this"), systemImage: "square.on.square") }
            Button { actions.open(.album([id])) } label: { Label(t("ios.photos.add_to_an_album", "Add to an album"), systemImage: "rectangle.stack.badge.plus") }
        }
        Section {
            if item?.isVideo == false {
                Button { editing = true } label: { Label(t("ios.photos.edit", "Edit"), systemImage: "slider.horizontal.3") }
                Button { Task { await model.rotate(id); await loadAsset() } } label: { Label(t("ios.photos.rotate", "Rotate"), systemImage: "rotate.left") }
            }
            Button { actions.open(.rename(id)) } label: { Label(t("ios.photos.rename", "Rename"), systemImage: "pencil") }
            Button { actions.open(.move([id])) } label: { Label(t("ios.photos.move_to_a_folder", "Move to a folder"), systemImage: "folder.badge.plus") }
            Button { actions.open(.date([id])) } label: { Label(t("ios.photos.date_and_time", "Date and time"), systemImage: "calendar") }
            Button { actions.open(.place([id])) } label: { Label(t("ios.photos.place", "Place"), systemImage: "mappin.and.ellipse") }
        }
        Section {
            let archived = asset?.archived ?? item?.isArchived ?? false
            Button { Task { await model.archive([id], !archived); if !archived { removeCurrent() } } } label: { Label(archived ? t("ios.photos.back_to_library", "Back to the library") : t("ios.photos.archive", "Archive"), systemImage: "archivebox") }
            let priv = asset?.isPrivate ?? item?.isPrivate ?? false
            Button { Task { await model.setPrivate([id], !priv); await loadAsset() } } label: { Label(priv ? t("ios.photos.not_private", "Not private") : t("ios.photos.mark_private", "Mark private"), systemImage: priv ? "lock.open" : "lock") }
            Button(role: .destructive) { actions.trash([id]) { removeCurrent() } } label: { Label(t("ios.photos.move_to_trash", "Move to trash"), systemImage: "trash") }
        }
    }

    /// After trash, restore or archive: the next photo (or the previous), or close at the end.
    func removeCurrent() {
        guard let i = list.firstIndex(where: { $0.id == current }) else { return }
        var l = list
        l.remove(at: i)
        if l.isEmpty { close(); return }
        withAnimation(style.spring) {
            list = l
            current = l[min(i, l.count - 1)].id
        }
    }
}

/// Plays a video once the server has a playable copy (202 → "Preparing…", asked again every 2.5 s).
struct VideoPage: View {
    let id: UInt32
    let poster: URL?
    @Environment(PhotosModel.self) private var model
    @State private var player: AVPlayer?
    @State private var preparing = false
    @State private var failed = false

    var body: some View {
        ZStack {
            if let player {
                VideoPlayer(player: player).onDisappear { player.pause() }
            } else {
                RemoteImage(poster, headers: model.headers, maxPixel: 2000, contentMode: .fit, placeholder: .clear)
                VStack(spacing: 10) {
                    ProgressView().tint(.white)
                    if preparing { Text(t("ios.photos.preparing_the_video", "Preparing the video…")).font(.footnote).foregroundStyle(.white.opacity(0.8)) }
                    if failed { Text(t("ios.photos.this_video_could_not_be", "This video could not be played.")).font(.footnote).foregroundStyle(.white.opacity(0.8)) }
                }
            }
        }
        .task(id: id) {
            for _ in 0..<60 {
                guard let ready = try? await model.api.prepareVideo(id) else { failed = true; return }
                if ready { break }
                preparing = true
                try? await Task.sleep(for: .seconds(2.5))
                if Task.isCancelled { return }
            }
            guard let url = model.video(id) else { return }
            let asset = AVURLAsset(url: url, options: ["AVURLAssetHTTPHeaderFieldsKey": model.headers])
            let p = AVPlayer(playerItem: AVPlayerItem(asset: asset))
            player = p
            p.play()
        }
    }
}

/// The Live motion over its photo while LIVE is held (sound off), like the web's hold-to-play.
private struct LiveMotionLayer: View {
    let videoID: UInt32
    @Environment(PhotosModel.self) private var model
    @State private var player: AVPlayer?
    var body: some View {
        ZStack { if let player { VideoPlayerLayer(player: player) } }
            .onAppear {
                guard let url = model.video(videoID) else { return }
                let p = AVPlayer(playerItem: AVPlayerItem(asset: AVURLAsset(url: url, options: ["AVURLAssetHTTPHeaderFieldsKey": model.headers])))
                p.isMuted = true
                player = p
                p.play()
            }
            .onDisappear { player?.pause() }
    }
}

/// An AVPlayerLayer without controls (the Live motion over its photo).
#if os(iOS)
private struct VideoPlayerLayer: UIViewRepresentable {
    let player: AVPlayer
    final class PlayerView: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }
        var playerLayer: AVPlayerLayer { layer as! AVPlayerLayer }
    }
    func makeUIView(context: Context) -> PlayerView {
        let v = PlayerView()
        v.playerLayer.videoGravity = .resizeAspect
        v.playerLayer.player = player
        return v
    }
    func updateUIView(_ v: PlayerView, context: Context) { v.playerLayer.player = player }
}
#else
private struct VideoPlayerLayer: NSViewRepresentable {
    let player: AVPlayer
    final class PlayerView: NSView {
        let playerLayer = AVPlayerLayer()
        override init(frame: NSRect) {
            super.init(frame: frame)
            wantsLayer = true
            layer?.addSublayer(playerLayer)
        }
        required init?(coder: NSCoder) { fatalError("not used") }
        override func layout() { super.layout(); playerLayer.frame = bounds }
    }
    func makeNSView(context: Context) -> PlayerView {
        let v = PlayerView()
        v.playerLayer.videoGravity = .resizeAspect
        v.playerLayer.player = player
        return v
    }
    func updateNSView(_ v: PlayerView, context: Context) { v.playerLayer.player = player }
}
#endif
