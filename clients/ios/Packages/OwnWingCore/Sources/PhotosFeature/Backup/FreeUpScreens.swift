#if os(iOS)
import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

// Free up space (Google Photos' "Free up space", answer/6128858): a floating button on Home,
// Library and Backup when photos on this iPhone are safe on the NAS, a row in Backup, and one
// sheet that says how many go and how much space comes back, shows them, and deletes them in one tap.

/// The floating "Free up 2.4 GB" button. Touch and hold to hide it until more is backed up.
struct FreeUpButton: View {
    @State private var freeUp = FreeUpSpace.shared
    @State private var backup = PhotosBackup.shared

    var body: some View {
        ZStack {
            if freeUp.showsButton {
                Button { freeUp.open() } label: {
                    Label(FreeUpText.button(freeUp.estimate.bytes), systemImage: FreeUpSpace.symbol)
                        .font(.system(size: Metrics.type(15.5), weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(PhotosTokens.primaryInk)
                        .padding(.horizontal, 22)
                        .frame(minHeight: 50)
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.tint(PhotosTokens.primary).interactive(), in: Capsule())
                .shadow(color: .black.opacity(0.18), radius: 14, y: 6)
                .contextMenu {
                    Button { freeUp.open() } label: { Label(t("ios.photos.free_up_space", "Free up space"), systemImage: FreeUpSpace.symbol) }
                    Button { freeUp.hideForNow() } label: { Label(t("ios.photos.hide_until_more_is_backed", "Hide until more is backed up"), systemImage: "eye.slash") }
                }
                .accessibilityIdentifier("freeup.button")
                .accessibilityHint(t("ios.photos.deletes_from_this_iphone_the", "Deletes from this iPhone the photos and videos already safe on your server."))
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.spring(response: 0.35, dampingFraction: 1), value: freeUp.showsButton)
        .task(id: backup.counts.done) { freeUp.refreshEstimate() }
    }
}

/// The Backup page's row: what can go, and how much space it frees.
struct FreeUpRow: View {
    @State private var freeUp = FreeUpSpace.shared
    var body: some View {
        let e = freeUp.estimate
        Button { freeUp.open() } label: {
            HStack(spacing: 12) {
                Image(systemName: FreeUpSpace.symbol)
                    .font(.system(size: Metrics.type(14), weight: .semibold))
                    .foregroundStyle(PhotosTokens.primaryInk)
                    .frame(width: 30, height: 30)
                    .background(PhotosTokens.primary, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                VStack(alignment: .leading, spacing: 2) {
                    Text(t("ios.photos.free_up_space", "Free up space")).foregroundStyle(PhotosTokens.ink)
                    Text(!freeUp.hasBackedUp ? t("ios.photos.freeup.back_up_first", "Back up this iPhone first") : e.isEmpty ? t("ios.photos.freeup.nothing_ready", "Nothing on this iPhone is ready to go yet") : t("ios.photos.freeup.items_and_size", "{items} · {size}", ["items": FreeUpText.items(photos: e.photos, videos: e.videos), "size": BackupText.bytes(e.bytes)]))
                        .font(.footnote).monospacedDigit().foregroundStyle(PhotosTokens.ink3)
                }
                Spacer(minLength: 6)
                Image(systemName: "chevron.forward").font(.system(size: Metrics.type(13), weight: .semibold)).foregroundStyle(PhotosTokens.ink3.opacity(0.7))
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("backup.freeup")
    }
}

/// Presents the sheet from Photos' root, a stable host (never from a list screen: tools/agent/trees/ios.md).
struct FreeUpHost: ViewModifier {
    @State private var freeUp = FreeUpSpace.shared
    func body(content: Content) -> some View {
        @Bindable var f = freeUp
        content.sheet(isPresented: $f.presenting, onDismiss: { freeUp.closed() }) { FreeUpSheet() }
    }
}

extension View {
    func photosFreeUpHost() -> some View { modifier(FreeUpHost()) }
}

/// What goes, what it frees, the photos themselves, what stays and why, and one big button.
struct FreeUpSheet: View {
    @State private var freeUp = FreeUpSpace.shared
    @Environment(\.photos) private var style

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    header
                    switch freeUp.phase {
                    case .idle, .checking: checking
                    case .ready, .deleting:
                        if !freeUp.plan.isEmpty { strip }
                        choices
                        kept
                        notes
                    case .finished: finished
                    case .failed(let why): failed(why)
                    case .notBackedUp: EmptyView()
                    }
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 24)
                .animation(.spring(response: 0.35, dampingFraction: 1), value: freeUp.phase)
            }
            .scrollIndicators(.hidden)
            .background(PhotosTokens.canvas)
            .safeAreaInset(edge: .bottom) { action }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { freeUp.presenting = false } label: { Image(systemName: "xmark") }
                        .accessibilityLabel(t("ios.photos.close", "Close"))
                }
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .presentationCornerRadius(PhotosTokens.rSheet)
        .ownwingSensory(.selection, trigger: freeUp.options)
    }

    // MARK: parts

    var header: some View {
        let p = freeUp.plan
        let (title, detail): (String, String) = {
            switch freeUp.phase {
            case .idle, .checking:
                return (t("ios.photos.free_up_space", "Free up space"), t("ios.photos.freeup.making_sure", "Making sure your server holds every photo and video before anything leaves this iPhone."))
            case .ready, .deleting:
                if p.isEmpty { return (t("ios.photos.freeup.nothing_to_free", "Nothing to free up yet"), t("ios.photos.freeup.only_once_confirmed", "Photos leave this iPhone only once your server confirms it holds every one of their files.")) }
                return (FreeUpText.button(p.bytes), t("ios.photos.freeup.safe_on_server", "{items} on this iPhone are safe on your server.", ["items": FreeUpText.items(photos: p.photos, videos: p.videos)]))
            case .finished(let n, let bytes):
                return (t("ios.photos.freeup.freed", "{size} freed", ["size": BackupText.bytes(bytes)]), t("ios.photos.freeup.moved_to_recently_deleted", "{n, plural, one {# item moved to Recently Deleted. Every one is still on your server.} other {# items moved to Recently Deleted. Every one is still on your server.}}", ["n": n]))
            case .failed:
                return (t("ios.photos.freeup.couldnt_check", "Couldn't check"), t("ios.photos.freeup.nothing_deleted", "Nothing was deleted."))
            case .notBackedUp:
                return (t("ios.photos.freeup.back_up_first", "Back up this iPhone first"), t("ios.photos.freeup.back_up_first_detail", "Free up space only removes photos your server confirms it holds, and this app hasn't backed up yet. Turn on backup and let it finish once; photos already on your server aren't sent again."))
            }
        }()
        return VStack(alignment: .leading, spacing: 10) {
            Image(systemName: icon)
                .font(.system(size: Metrics.type(26), weight: .semibold))
                .foregroundStyle(style.accent.ink)
                .frame(width: 56, height: 56)
                .background(style.accent.accent, in: Circle())
                .contentTransition(.symbolEffect(.replace))
            Text(title)
                .font(PhotosType.title).tracking(PhotosType.titleTracking)
                .foregroundStyle(PhotosTokens.ink)
                .monospacedDigit()
                .contentTransition(.numericText())
                .accessibilityIdentifier("freeup.title")
            Text(detail).font(PhotosType.body).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    var icon: String {
        switch freeUp.phase {
        case .finished: return "checkmark"
        case .failed: return "exclamationmark"
        case .notBackedUp: return "arrow.up.circle"
        default: return FreeUpSpace.symbol
        }
    }

    var checking: some View {
        let (done, total): (Int, Int) = { if case .checking(let d, let t) = freeUp.phase { return (d, t) } else { return (0, 1) } }()
        return PhotosCard(padding: 18) {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Text(t("ios.photos.checking_with_your_server", "Checking with your server")).font(.system(size: Metrics.type(16), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                    Spacer()
                    Text(t("ios.photos.n_of_m", "{n} of {total}", ["n": done, "total": total])).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
                }
                ProgressView(value: Double(done), total: Double(max(total, 1))).tint(PhotosTokens.up)
                Text(t("ios.photos.each_file_is_read_on", "Each file is read on this iPhone and matched, byte for byte, with what your server holds right now."))
                    .font(.footnote).foregroundStyle(PhotosTokens.ink3).fixedSize(horizontal: false, vertical: true)
            }
        }
        .accessibilityIdentifier("freeup.checking")
    }

    var strip: some View {
        let keys = Array(freeUp.plan.keys.prefix(24))
        let more = freeUp.plan.count - keys.count
        return ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 4) {
                ForEach(keys, id: \.self) { FreeUpThumb(key: $0) }
                if more > 0 {
                    Text("+\(BackupText.count(more))")
                        .font(.system(size: Metrics.type(14), weight: .semibold)).monospacedDigit()
                        .foregroundStyle(PhotosTokens.ink2)
                        .padding(.horizontal, 14)
                        .frame(height: 76)
                        .background(PhotosTokens.surface, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
            }
            .padding(.horizontal, 20)
        }
        .padding(.horizontal, -20)
        .accessibilityLabel(t("ios.photos.freeup.to_remove", "{n} photos and videos to remove", ["n": freeUp.plan.count]))
    }

    var choices: some View {
        @Bindable var f = freeUp
        return PhotosCard(padding: 0) {
            VStack(spacing: 0) {
                HStack {
                    Label(t("ios.photos.keep_recent_photos", "Keep recent photos"), systemImage: "calendar").foregroundStyle(PhotosTokens.ink)
                    Spacer()
                    Picker(t("ios.photos.keep_recent_photos", "Keep recent photos"), selection: $f.options.keepDays) {
                        ForEach(FreeUpOptions.dayChoices, id: \.self) { Text(FreeUpText.keepDays($0)).tag($0) }
                    }
                    .pickerStyle(.menu)
                    .labelsHidden()
                    .tint(PhotosTokens.ink2)
                    .accessibilityIdentifier("freeup.keepDays")
                }
                .padding(.horizontal, 16).frame(minHeight: 52)
                Divider().padding(.leading, 52)
                Toggle(isOn: $f.options.keepFavorites) { Label(t("ios.photos.keep_favorites", "Keep favorites"), systemImage: "heart").foregroundStyle(PhotosTokens.ink) }
                    .padding(.horizontal, 16).frame(minHeight: 52)
                    .accessibilityIdentifier("freeup.keepFavorites")
            }
            .font(.system(size: Metrics.type(16)))
        }
    }

    @ViewBuilder var kept: some View {
        let rows = FreeUpReason.allCases.compactMap { r in freeUp.plan.kept[r].map { (r, $0) } }
        if !rows.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                Text(t("ios.photos.staying_on_this_iphone", "Staying on this iPhone")).font(PhotosType.label).foregroundStyle(PhotosTokens.ink3).textCase(.uppercase).padding(.leading, 4)
                PhotosCard(padding: 16) {
                    VStack(alignment: .leading, spacing: 10) {
                        ForEach(rows, id: \.0) { r, n in
                            HStack(spacing: 12) {
                                Image(systemName: symbol(r)).frame(width: 22).foregroundStyle(PhotosTokens.ink3)
                                Text(FreeUpText.reason(r, n)).font(.system(size: Metrics.type(15))).foregroundStyle(PhotosTokens.ink2).monospacedDigit()
                            }
                        }
                    }
                }
            }
        }
    }

    func symbol(_ r: FreeUpReason) -> String {
        switch r {
        case .notBackedUp: return "arrow.up.circle"
        case .deletedInPhotos: return "trash.slash"
        case .recent: return "calendar"
        case .favorite: return "heart"
        case .notOnPhone: return "icloud"
        case .notConfirmed: return "questionmark.circle"
        case .livePartial: return "livephoto"
        }
    }

    var notes: some View {
        VStack(alignment: .leading, spacing: 12) {
            note("checkmark.shield", t("ios.photos.only_photos_your_server_confirms", "Only photos your server confirms it holds, file for file, right now. A Live Photo goes only with its video."))
            note("trash", t("ios.photos.ios_asks_you_to_confirm", "iOS asks you to confirm. Deleted items stay in Recently Deleted on this iPhone for 30 days."))
            note("icloud", t("ios.photos.if_icloud_photos_is_on", "If iCloud Photos is on, they're also removed from iCloud and your other devices."))
            note("externaldrive", t("ios.photos.your_server_keeps_every_one", "Your server keeps every one: deleting here never deletes from OwnWing Photos."))
        }
        .padding(.horizontal, 4)
    }

    func note(_ symbol: String, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: symbol).frame(width: 22).foregroundStyle(PhotosTokens.ink3)
            Text(text).font(.footnote).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }

    var finished: some View {
        VStack(alignment: .leading, spacing: 12) {
            note("arrow.uturn.backward", t("ios.photos.changed_your_mind_photos_recently", "Changed your mind? Photos › Recently Deleted puts them back for 30 days."))
            note("externaldrive", t("ios.photos.in_ownwing_photos_they_re", "In OwnWing Photos they're right where they were."))
        }
        .padding(.horizontal, 4)
    }

    func failed(_ why: String) -> some View {
        PhotosCard(padding: 18) {
            Text(why).font(PhotosType.body).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }

    // MARK: the big button

    @ViewBuilder var action: some View {
        VStack(spacing: 0) {
            switch freeUp.phase {
            case .idle, .checking:
                Button {} label: { Text(t("ios.photos.checking", "Checking…")).frame(maxWidth: .infinity) }
                    .buttonStyle(.photosPrimary).disabled(true)
            case .ready, .deleting:
                if freeUp.plan.isEmpty {
                    Button { freeUp.presenting = false } label: { Text(t("ios.photos.done", "Done")).frame(maxWidth: .infinity) }.buttonStyle(.photosSecondary)
                } else {
                    Button { freeUp.delete() } label: {
                        HStack(spacing: 8) {
                            if freeUp.phase == .deleting { ProgressView().tint(PhotosTokens.primaryInk) } else { Image(systemName: "trash") }
                            Text(freeUp.phase == .deleting ? t("ios.photos.freeup.checking_once_more", "Checking once more…") : FreeUpText.confirm(freeUp.plan)).monospacedDigit()
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(PhotosButtonStyle(kind: .primary))
                    .disabled(freeUp.phase == .deleting)
                    .accessibilityIdentifier("freeup.confirm")
                }
            case .finished:
                Button { freeUp.presenting = false } label: { Text(t("ios.photos.done", "Done")).frame(maxWidth: .infinity) }
                    .buttonStyle(.photosPrimary).accessibilityIdentifier("freeup.done")
            case .failed:
                Button { freeUp.check() } label: { Text(t("ios.photos.try_again", "Try again")).frame(maxWidth: .infinity) }.buttonStyle(.photosPrimary)
            case .notBackedUp:
                Button { freeUp.presenting = false } label: { Text(t("ios.photos.done", "Done")).frame(maxWidth: .infinity) }.buttonStyle(.photosPrimary)
            }
        }
        .controlSize(.large)
        .frame(minHeight: 54)
        .padding(.horizontal, 20)
        .padding(.top, 10)
        .padding(.bottom, 8)
        // the notes scroll away under the button instead of showing through it
        .background {
            PhotosTokens.canvas
                .ignoresSafeArea(edges: .bottom)
                .overlay(alignment: .top) {
                    LinearGradient(colors: [PhotosTokens.canvas.opacity(0), PhotosTokens.canvas], startPoint: .top, endPoint: .bottom)
                        .frame(height: 28)
                        .offset(y: -28)
                        .allowsHitTesting(false)
                }
        }
    }
}

/// One photo in the strip.
struct FreeUpThumb: View {
    let key: String
    @State private var image: UIImage?
    var body: some View {
        Color.clear
            .frame(width: 76, height: 76)
            .overlay { if let image { Image(uiImage: image).resizable().scaledToFill() } else { PhotosTokens.tileEmpty } }
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .task { image = await PhotosBackup.shared.thumbnail(key, side: 76) }
    }
}
#endif
