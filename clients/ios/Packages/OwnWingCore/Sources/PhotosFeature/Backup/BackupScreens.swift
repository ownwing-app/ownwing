#if os(iOS)
import SwiftUI
import Photos
import PhotosUI
import OwnWingCore
import OwnWingUI
import PhotosCore

// Photos › Backup (docs/decisions/0006-phone-backup.md). Drawn from iCloud Photos (one switch, a
// calm status line, pause for a while), Google Photos (the ring around the avatar, per-photo
// badges, videos on mobile data apart) and the classic camera-upload apps (everything vs only new,
// a visible destination, photos and videos apart).

/// The Backup page: status first, then what, when and where, then what needs a look.
struct BackupScreen: View {
    @State private var backup = PhotosBackup.shared
    @State private var onboarding = false
    @State private var confirmForget = false
    @State private var renaming = false
    @State private var showDeleted = false
    @State private var newName = ""
    @Environment(\.photos) private var style

    var body: some View {
        let s = backup.settings
        Form {
            // failing: what's wrong and its fix on top (off needs none here: the status and the switch say it)
            if let alert = backup.alert, alert.fix != .turnOn {
                Section { BackupAlertCard(alert: alert, backup: backup, opensBackup: false).listRowInsets(EdgeInsets()).listRowBackground(Color.clear) }
            }
            Section { BackupStatusCard(backup: backup).listRowInsets(EdgeInsets()).listRowBackground(Color.clear) }

            // what is going on, at the top: free up space, what is on the phone, what needs a look
            if s.enabled || backup.counts.done > 0 {
                Section {
                    FreeUpRow()
                    NavigationLink {
                        BackupLocalScreen(backup: backup)
                    } label: {
                        HStack {
                            Label(t("ios.photos.on_this_iphone", "On this iPhone"), systemImage: "iphone")
                            Spacer()
                            Text(t("ios.photos.n_backed_up", "{n} backed up", ["n": backup.counts.done])).font(.footnote).monospacedDigit().foregroundStyle(PhotosTokens.ink3)
                        }
                    }
                    .accessibilityIdentifier("backup.local")
                    NavigationLink {
                        BackupIssuesScreen(backup: backup)
                    } label: {
                        HStack {
                            Label(t("ios.photos.needs_a_look", "Needs a look"), systemImage: "exclamationmark.triangle")
                            Spacer()
                            if !backup.issues.isEmpty {
                                Text("\(backup.issues.count)").monospacedDigit().foregroundStyle(PhotosTokens.danger)
                            }
                        }
                    }
                    .accessibilityIdentifier("backup.issues")
                    if backup.counts.gone > 0 {
                        Button { showDeleted = true } label: {
                            HStack {
                                Label(t("ios.photos.deleted_in_ownwing_photos", "Deleted in OwnWing Photos"), systemImage: "trash.slash").foregroundStyle(PhotosTokens.ink)
                                Spacer()
                                Text("\(BackupText.count(backup.counts.gone))").monospacedDigit().foregroundStyle(PhotosTokens.ink3)
                                Image(systemName: "chevron.forward").font(.system(size: Metrics.type(13), weight: .semibold)).foregroundStyle(PhotosTokens.ink3.opacity(0.7))
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("backup.deleted")
                    }
                } header: { Text(t("ios.photos.activity", "Activity")) } footer: {
                    Text(t("ios.photos.free_up_space_deletes_from", "Free up space deletes from this iPhone the photos and videos your server confirms it holds. Your server keeps every one."))
                }
            }

            Section {
                Toggle(t("ios.photos.back_up_this_iphone", "Back up this iPhone"), isOn: Binding(get: { s.enabled }, set: { on in
                    if on && !s.onboarded { onboarding = true } else { backup.update { $0.enabled = on } }
                }))
                .accessibilityIdentifier("backup.enabled")
            } footer: {
                Text(t("ios.photos.new_photos_and_videos_go", "New photos and videos go to your server by themselves, even when OwnWing Photos is closed. Backup only adds: deleting a photo on this iPhone never deletes it from your server."))
            }

            if s.enabled {
                Section {
                    Toggle(t("ios.photos.photos", "Photos"), isOn: bind(\.photos))
                    Toggle(t("ios.photos.videos", "Videos"), isOn: bind(\.videos))
                    NavigationLink {
                        BackupAlbumsScreen(backup: backup)
                    } label: {
                        LabeledContent(t("ios.photos.albums", "Albums"), value: s.albums.isEmpty ? t("ios.photos.all_photos", "All photos") : t("ios.photos.n_chosen", "{n} chosen", ["n": s.albums.count]))
                    }
                    .accessibilityIdentifier("backup.albums")
                    Picker(t("ios.photos.start_from", "Start from"), selection: Binding(get: { s.startDate == nil ? 0 : 1 }, set: { v in
                        backup.update { $0.startDate = v == 0 ? nil : ($0.startDate ?? Calendar.current.startOfDay(for: Date())) }
                    })) {
                        Text(t("ios.photos.everything", "Everything")).tag(0)
                        Text(t("ios.photos.a_date", "A date")).tag(1)
                    }
                    if let d = s.startDate {
                        DatePicker(t("ios.photos.photos_taken_from", "Photos taken from"), selection: Binding(get: { d }, set: { v in backup.update { $0.startDate = Calendar.current.startOfDay(for: v) } }), in: ...Date(), displayedComponents: .date)
                    }
                    Picker(t("ios.photos.edited_photos", "Edited photos"), selection: bind(\.edits)) {
                        Text(t("ios.photos.edited_version", "Edited version")).tag(BackupSettings.Edits.edited)
                        Text(t("ios.photos.original", "Original")).tag(BackupSettings.Edits.original)
                    }
                } header: { Text(t("ios.photos.what", "What")) } footer: {
                    Text(s.edits == .edited
                         ? t("ios.photos.edits_note_edited", "What you see in Photos, with your edits. ProRAW photos keep their DNG too. Live Photos keep their motion.")
                         : t("ios.photos.edits_note_original", "The photo as it was taken, without your edits. Live Photos keep their motion."))
                }

                Section {
                    Toggle(t("ios.photos.use_mobile_data", "Use mobile data"), isOn: bind(\.cellular)).accessibilityIdentifier("backup.cellular")
                    if s.cellular {
                        Toggle(t("ios.photos.videos_on_mobile_data", "Videos on mobile data"), isOn: bind(\.cellularVideos)).accessibilityIdentifier("backup.cellularVideos")
                    }
                    Toggle(t("ios.photos.back_up_in_low_power", "Back up in Low Power Mode"), isOn: bind(\.lowPower))
                    Toggle(t("ios.photos.only_while_charging", "Only while charging"), isOn: bind(\.chargingOnly)).accessibilityIdentifier("backup.charging")
                } header: { Text(t("ios.photos.when", "When")) } footer: {
                    Text(t("ios.photos.low_data_mode_always_pauses", "Low Data Mode always pauses backup. Your server must be reachable from this iPhone."))
                }

                Section {
                    LabeledContent(t("ios.photos.saved_to", "Saved to"), value: t("ios.photos.saved_to_path", "Photos › {folder} › {device}", ["folder": backup.destination, "device": backup.device?.name ?? t("ios.photos.this_iphone", "this iPhone")]))
                    Button(t("ios.photos.rename_this_iphone", "Rename this iPhone")) { newName = backup.device?.name ?? ""; renaming = true }
                        .disabled(backup.device == nil)
                } header: { Text(t("ios.photos.where", "Where")) } footer: {
                    Text(backup.sorterMode == "active" || backup.sorterMode == nil
                         ? t("ios.photos.sorter_files_each", "Then the sorter files each one into Camera, Screenshots or the other folders by date, as it does for every upload.")
                         : t("ios.photos.sorter_not_filing", "The sorter is not filing uploads now, so they wait in Camera Uploads. Turn it on in Settings › Sorter."))
                }

                Section {
                    LabeledContent(t("ios.photos.photo_access", "Photo access"), value: backup.access == .limited ? t("ios.photos.selected_photos", "Selected photos") : backup.access == .full ? t("ios.photos.all_photos", "All photos") : t("ios.photos.not_allowed", "Not allowed"))
                    if backup.access == .limited {
                        Button(t("ios.photos.choose_more_photos", "Choose more photos")) { presentLimitedPicker() }
                    }
                    if backup.access == .denied || backup.access == .limited {
                        Button(t("ios.photos.allow_all_photos_in_settings", "Allow all photos in Settings")) { if let u = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(u) } }
                    }
                    if backup.access == .notAsked {
                        Button(t("ios.photos.allow_access", "Allow access")) { Task { await backup.requestAccess() } }
                    }
                } header: { Text(t("ios.photos.photo_access", "Photo access")) } footer: {
                    Text(t("ios.photos.with_selected_photos_only_ownwing", "With selected photos only, OwnWing Photos backs up just those."))
                }

                Section {
                    Button(t("ios.photos.check_everything_again", "Check everything again")) { backup.recheck(); Haptics.tap() }
                    Button(t("ios.photos.forget_this_iphone_on_ownwing", "Forget this iPhone on OwnWing Photos"), role: .destructive) { confirmForget = true }
                } header: { Text(t("ios.photos.advanced", "Advanced")) } footer: {
                    Text(t("ios.photos.checking_again_asks_your_server", "Checking again asks your server about every photo; nothing it already has is sent twice. Forgetting stops unfinished uploads and turns backup off; what is on your server stays."))
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(PhotosTokens.canvas)
        .contentMargins(.bottom, FreeUpSpace.shared.showsButton ? 76 : 0, for: .scrollContent)
        .overlay(alignment: .bottom) { FreeUpButton().padding(.bottom, 10) }
        .navigationTitle(t("ios.photos.backup", "Backup"))
        .navigationBarTitleDisplayMode(.large)
        .ownwingSensory(.selection, trigger: s)
        .sheet(isPresented: $onboarding) { BackupOnboarding(backup: backup) }
        .confirmationDialog(t("ios.photos.forget_this_iphone_on_ownwing_2", "Forget this iPhone on OwnWing Photos?"), isPresented: $confirmForget, titleVisibility: .visible) {
            Button(t("ios.photos.forget", "Forget"), role: .destructive) { Task { await backup.forgetDevice() } }
        } message: { Text(t("ios.photos.unfinished_uploads_stop_and_backup", "Unfinished uploads stop and backup turns off. Photos already on your server stay where they are.")) }
        .alert(t("ios.photos.rename_this_iphone", "Rename this iPhone"), isPresented: $renaming) {
            TextField(t("ios.photos.name", "Name"), text: $newName)
            Button(t("ios.photos.rename", "Rename")) { Task { await backup.rename(newName) } }
            Button(t("ios.photos.cancel", "Cancel"), role: .cancel) {}
        } message: { Text(t("ios.photos.its_folder_in_camera_uploads", "Its folder in Camera Uploads takes the new name for the next photos.")) }
        .onAppear { backup.kick() }
        .task {
            #if DEBUG
            if ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"]?.hasSuffix("/backup-deleted") == true { showDeleted = true }
            #endif
            await backup.refreshGone(force: true)
        }
        .sheet(isPresented: $showDeleted) { DeletedInPhotosSheet(backup: backup) }
    }

    func bind<T>(_ kp: WritableKeyPath<BackupSettings, T>) -> Binding<T> {
        Binding(get: { backup.settings[keyPath: kp] }, set: { v in backup.update { $0[keyPath: kp] = v } })
    }

    func presentLimitedPicker() {
        guard let root = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow?.rootViewController }).first else { return }
        PHPhotoLibraryLimited.present(from: root)
    }
}

enum PHPhotoLibraryLimited {
    @MainActor static func present(from vc: UIViewController) {
        var top = vc
        while let p = top.presentedViewController { top = p }
        PHPhotoLibrary.shared().presentLimitedLibraryPicker(from: top)
    }
}

/// The card at the top: the ring, where things stand, what is going up now, pause or resume.
struct BackupStatusCard: View {
    let backup: PhotosBackup
    @Environment(\.photos) private var style
    @State private var thumb: UIImage?

    var body: some View {
        let status = BackupText.status(backup.counts, gate: backup.gate, running: backup.running, lastBackup: backup.lastBackup)
        let paused: Bool = { if case .paused = backup.gate { return true } else { return false } }()
        PhotosCard(padding: 18) {
            VStack(alignment: .leading, spacing: 16) {
                HStack(spacing: 16) {
                    ZStack {
                        Ring(backup.counts.fraction, tint: backup.counts.failed > 0 ? PhotosTokens.danger : (backup.gate.canRun ? PhotosTokens.up : PhotosTokens.ink3), lineWidth: 6)
                        Image(systemName: icon).font(.system(size: Metrics.type(20), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                            .symbolEffect(.pulse, isActive: backup.running)
                    }
                    .frame(width: 58, height: 58)
                    .animation(.spring(response: 0.35, dampingFraction: 1), value: backup.counts.fraction)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(status.title).font(.system(size: Metrics.type(18), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                            .accessibilityIdentifier("backup.status")
                        Text(status.detail).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer(minLength: 0)
                }
                if backup.running, let name = backup.currentName {
                    HStack(spacing: 10) {
                        Group {
                            if let thumb { Image(uiImage: thumb).resizable().scaledToFill() } else { PhotosTokens.tileEmpty }
                        }
                        .frame(width: 34, height: 34).clipShape(RoundedRectangle(cornerRadius: PhotosTokens.rTile, style: .continuous))
                        VStack(alignment: .leading, spacing: 2) {
                            Text(name).font(.system(size: Metrics.type(14), weight: .medium)).lineLimit(1)
                            Text(t("ios.photos.going_up_now", "Going up now")).font(.system(size: Metrics.type(12))).foregroundStyle(PhotosTokens.ink3)
                        }
                        Spacer()
                        ProgressView().controlSize(.small)
                    }
                    .task(id: backup.currentKey) { if let k = backup.currentKey { thumb = await backup.thumbnail(k, side: 34) } }
                }
                if backup.settings.enabled {
                    HStack(spacing: 10) {
                        Button { backup.backUpNow() } label: { Label(t("ios.photos.back_up_now", "Back up now"), systemImage: "arrow.up.circle") }
                            .buttonStyle(.photos(.primary, compact: true))
                            // only when photos are waiting (Needs a look retries its own)
                            .disabled(!backup.counts.hasWork)
                            .accessibilityIdentifier("backup.now")
                        if paused {
                            Button { backup.resume() } label: { Label(t("ios.photos.resume", "Resume"), systemImage: "play.fill") }
                                .buttonStyle(.photos(.secondary, compact: true))
                                .accessibilityIdentifier("backup.resume")
                        } else {
                            Menu {
                                Button(t("ios.photos.for_an_hour", "For an hour")) { backup.pause(.hour) }
                                Button(t("ios.photos.until_tomorrow", "Until tomorrow")) { backup.pause(.tomorrow) }
                                Button(t("ios.photos.until_i_resume", "Until I resume")) { backup.pause(.untilResumed) }
                            } label: { Label(t("ios.photos.pause", "Pause"), systemImage: "pause.fill") }
                                .menuStyle(.button)
                                .buttonStyle(.photos(.secondary, compact: true))
                                .accessibilityIdentifier("backup.pause")
                        }
                    }
                }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .contain)
    }

    var icon: String {
        switch backup.gate {
        case .go: return backup.counts.pending > 0 ? "arrow.up" : "checkmark"
        case .off: return "icloud.slash"
        case .paused, .pausedInPhotos: return "pause"
        case .waitingForWiFi: return "wifi"
        case .lowPowerMode: return "battery.25"
        case .waitingForPower: return "bolt"
        case .noAccess, .signedOut, .noLibrary: return "lock"
        case .serverFull: return "externaldrive.badge.exclamationmark"
        default: return "network.slash"
        }
    }
}

/// First run: what backup does, everything or only new photos, then the permission prompt.
struct BackupOnboarding: View {
    let backup: PhotosBackup
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    Image(systemName: "photo.badge.arrow.down.fill").font(.system(size: Metrics.type(44), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                    Text(t("ios.photos.back_up_this_iphone_to", "Back up this iPhone to OwnWing Photos")).font(PhotosType.title).tracking(PhotosType.titleTracking)
                    VStack(alignment: .leading, spacing: 14) {
                        point("externaldrive", t("ios.photos.your_photos_and_videos_go", "Your photos and videos go to your own server, full quality, as they are in Photos."))
                        point("moon.zzz", t("ios.photos.it_keeps_going_when_ownwing", "It keeps going when OwnWing Photos is closed, and waits for Wi-Fi unless you allow mobile data."))
                        point("arrow.uturn.backward", t("ios.photos.it_only_adds_deleting_a", "It only adds. Deleting a photo here never deletes it from your server."))
                        point("checkmark.seal", t("ios.photos.photos_already_on_your_server", "Photos already on your server, from Files or another phone, are recognised and not sent again."))
                    }
                    VStack(spacing: 10) {
                        Button { Task { await backup.turnOn(everything: true); dismiss() } } label: { Text(t("ios.photos.back_up_everything", "Back up everything")).frame(maxWidth: .infinity) }
                            .buttonStyle(.photosPrimary)
                            .accessibilityIdentifier("backup.onboard.everything")
                        Button { Task { await backup.turnOn(everything: false); dismiss() } } label: { Text(t("ios.photos.only_new_photos_from_today", "Only new photos from today")).frame(maxWidth: .infinity) }
                            .buttonStyle(.photosSecondary)
                        Button(t("ios.photos.not_now", "Not now")) { dismiss() }.buttonStyle(.photosGhost)
                    }
                    .padding(.top, 6)
                }
                .padding(24)
            }
            .background(PhotosTokens.canvas)
        }
        .presentationDetents([.large])
    }

    func point(_ symbol: String, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Image(systemName: symbol).frame(width: 26).foregroundStyle(PhotosTokens.ink2)
            Text(text).font(PhotosType.body).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// Which albums to back up (none chosen: the whole library).
struct BackupAlbumsScreen: View {
    let backup: PhotosBackup
    var body: some View {
        List {
            Section {
                Button {
                    backup.update { $0.albums = [] }
                } label: {
                    HStack { Text(t("ios.photos.all_photos", "All photos")).foregroundStyle(PhotosTokens.ink); Spacer(); if backup.settings.albums.isEmpty { Image(systemName: "checkmark") } }
                }
            }
            Section {
                ForEach(backup.albums) { a in
                    Button {
                        backup.update { s in
                            if let i = s.albums.firstIndex(of: a.id) { s.albums.remove(at: i) } else { s.albums.append(a.id) }
                        }
                    } label: {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(a.title).foregroundStyle(PhotosTokens.ink)
                                Text(PhotosFormat.count(a.count, "item")).font(.footnote).foregroundStyle(PhotosTokens.ink3)
                            }
                            Spacer()
                            if backup.settings.albums.contains(a.id) { Image(systemName: "checkmark") }
                        }
                    }
                    .accessibilityIdentifier("backup.album.\(a.title)")
                }
            } footer: { Text(t("ios.photos.only_photos_in_the_chosen", "Only photos in the chosen albums are backed up.")) }
        }
        .scrollContentBackground(.hidden)
        .background(PhotosTokens.canvas)
        .navigationTitle(t("ios.photos.albums", "Albums"))
        .ownwingSensory(.selection, trigger: backup.settings.albums)
        .task { backup.loadAlbums() }
    }
}

/// Photos that did not go through, grouped by what went wrong, each with the ways to fix it.
struct BackupIssuesScreen: View {
    let backup: PhotosBackup
    var body: some View {
        let groups: [(BackupIssueKind, [BackupIssue])] = BackupIssueKind.allCases.compactMap { k in
            let l = backup.issues.filter { $0.kind == k }
            return l.isEmpty ? nil : (k, l)
        }
        List {
            if backup.issues.isEmpty {
                PhotosEmpty(text: t("ios.photos.nothing_needs_a_look_every", "Nothing needs a look. Every photo went through or is on its way."), symbol: "checkmark.circle")
                    .listRowBackground(Color.clear)
            } else {
                Text(t("ios.photos.issues_intro", "{n, plural, one {# photo didn't go through. Tap Fix to choose what to do.} other {# photos didn't go through, grouped by what happened. Tap Fix on one, or fix a whole group below it.}}", ["n": backup.issues.count]))
                    .font(PhotosType.body).foregroundStyle(PhotosTokens.ink2)
                    .listRowBackground(Color.clear)
                    .listRowInsets(EdgeInsets(top: 4, leading: 4, bottom: 4, trailing: 4))
            }
            ForEach(groups, id: \.0) { kind, list in
                Section {
                    ForEach(list) { BackupIssueRow(backup: backup, issue: $0) }
                } header: {
                    HStack {
                        Label(kind.title, systemImage: BackupIssueRow.symbol(kind))
                        Spacer()
                        Text("\(list.count)").monospacedDigit()
                    }
                } footer: {
                    VStack(alignment: .leading, spacing: 10) {
                        Text(kind.advice)
                        if let first = kind.fixes(backup.settings).first, list.count > 1 || !first.perPhoto {
                            Button { Task { await backup.fix(first, list) } } label: { Label(first.allLabel, systemImage: first.symbol) }
                                .buttonStyle(.photos(.secondary, compact: true))
                                .accessibilityIdentifier("backup.fixAll.\(kind.rawValue)")
                        }
                    }
                    .padding(.top, 2)
                }
            }
            if !backup.skippedByYou.isEmpty {
                Section {
                    ForEach(backup.skippedByYou) { i in
                        HStack(spacing: 12) {
                            BackupThumb(backup: backup, key: i.id)
                            Text(i.name).font(.system(size: Metrics.type(15), weight: .medium)).lineLimit(1)
                            Spacer()
                            Button(t("ios.photos.back_up", "Back up")) { backup.backUpAgain(i) }.buttonStyle(.borderless)
                        }
                    }
                } header: { Text(t("ios.photos.skipped_by_you", "Skipped by you")) } footer: {
                    Text(t("ios.photos.these_stay_out_of_the", "These stay out of the backup until you bring them back."))
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(PhotosTokens.canvas)
        .navigationTitle(t("ios.photos.needs_a_look", "Needs a look"))
        .navigationBarTitleDisplayMode(.inline)
        .animation(.spring(response: 0.35, dampingFraction: 1), value: backup.issues)
        .toolbar {
            if !backup.issues.isEmpty {
                ToolbarItem(placement: .topBarTrailing) { Button(t("ios.photos.retry_all", "Retry all")) { backup.retryAll() }.accessibilityIdentifier("backup.retryAll") }
            }
        }
    }
}

/// One photo that did not go through: what it is, what the NAS or the phone said, and a Fix menu.
struct BackupIssueRow: View {
    let backup: PhotosBackup
    let issue: BackupIssue
    var body: some View {
        let fixes = issue.kind.fixes(backup.settings)
        HStack(alignment: .top, spacing: 12) {
            BackupThumb(backup: backup, key: issue.id)
            VStack(alignment: .leading, spacing: 3) {
                Text(issue.name).font(.system(size: Metrics.type(15), weight: .medium)).lineLimit(1)
                Text(issue.reason).font(.footnote).foregroundStyle(PhotosTokens.ink2).lineLimit(2)
                if issue.nextTry > Date() && issue.kind != .gone {
                    Text(t("ios.photos.tries_again", "Tries again {when}", ["when": issue.nextTry.formatted(.relative(presentation: .named).locale(I18n.locale))])).font(.caption).foregroundStyle(PhotosTokens.ink3)
                }
            }
            Spacer(minLength: 6)
            Menu {
                ForEach(fixes, id: \.self) { f in
                    Button(role: f == .skip || f == .remove ? .destructive : nil) { Task { await backup.fix(f, [issue]) } } label: { Label(f.label, systemImage: f.symbol) }
                }
            } label: {
                Text(t("ios.photos.fix", "Fix")).font(.system(size: Metrics.type(14), weight: .semibold))
                    .padding(.horizontal, 14).frame(minHeight: 32)
                    .foregroundStyle(PhotosTokens.ink)
                    .background(PhotosTokens.surface2, in: Capsule())
            }
            .accessibilityIdentifier("backup.fix.\(issue.id)")
        }
        .padding(.vertical, 2)
        .swipeActions(edge: .trailing) {
            if let f = fixes.first(where: { $0 == .skip || $0 == .remove }) {
                Button(role: .destructive) { Task { await backup.fix(f, [issue]) } } label: { Label(f == .remove ? t("ios.photos.remove", "Remove") : t("ios.photos.skip", "Skip"), systemImage: f.symbol) }
            }
        }
        .swipeActions(edge: .leading) {
            if fixes.contains(.retry) {
                Button { Task { await backup.fix(.retry, [issue]) } } label: { Label(t("ios.photos.retry", "Retry"), systemImage: "arrow.clockwise") }.tint(PhotosTokens.up)
            }
        }
    }

    static func symbol(_ k: BackupIssueKind) -> String {
        switch k {
        case .iCloud: return "icloud.and.arrow.down"
        case .gone: return "iphone.slash"
        case .damaged: return "bandage"
        case .unsupported: return "doc.badge.ellipsis"
        case .tooBig: return "externaldrive.badge.exclamationmark"
        case .full: return "externaldrive.badge.xmark"
        case .paused: return "pause.circle"
        case .busy: return "wifi.exclamationmark"
        case .other: return "questionmark.circle"
        }
    }
}

/// A small thumbnail of a photo on this iPhone.
struct BackupThumb: View {
    let backup: PhotosBackup
    let key: String
    @State private var image: UIImage?
    var body: some View {
        Color.clear
            .frame(width: 44, height: 44)
            .overlay { if let image { Image(uiImage: image).resizable().scaledToFill() } else { PhotosTokens.tileEmpty } }
            .clipShape(RoundedRectangle(cornerRadius: PhotosTokens.rTile, style: .continuous))
            .task { image = await backup.thumbnail(key, side: 44) }
    }
}

/// The newest photos on this iPhone with a badge each: backed up, on its way, needs a look.
struct BackupLocalScreen: View {
    let backup: PhotosBackup
    @State private var items: [(key: String, state: BackupItemState?, gone: Bool)] = []
    private let columns = [GridItem(.adaptive(minimum: 88), spacing: 2)]
    var body: some View {
        ScrollView {
            LazyVGrid(columns: columns, spacing: 2) {
                ForEach(items, id: \.key) { it in
                    LocalTile(backup: backup, key: it.key, state: it.state, gone: it.gone)
                }
            }
            .padding(.horizontal, 2)
            Text(t("ios.photos.newest_n", "The newest {n} photos and videos on this iPhone.", ["n": items.count])).font(.footnote).foregroundStyle(PhotosTokens.ink3).padding()
        }
        .background(PhotosTokens.shell)
        .navigationTitle(t("ios.photos.on_this_iphone", "On this iPhone"))
        .task { items = backup.recent(limit: 300) }
    }
}

struct LocalTile: View {
    let backup: PhotosBackup
    let key: String
    let state: BackupItemState?
    /// Backed up, then deleted in Photos.
    var gone = false
    @State private var image: UIImage?
    var body: some View {
        Color.clear
            .aspectRatio(1, contentMode: .fit)
            .overlay {
                if let image { Image(uiImage: image).resizable().scaledToFill() } else { PhotosTokens.tileEmpty }
            }
            .clipped()
            .overlay(alignment: .bottomTrailing) {
                if let b = badge {
                    Image(systemName: b.0).font(.system(size: Metrics.type(11), weight: .bold)).foregroundStyle(.white)
                        .padding(4).background(b.1, in: Circle()).padding(4)
                }
            }
            .task { image = await backup.thumbnail(key, side: 88) }
            .accessibilityLabel(label)
    }
    var badge: (String, Color)? {
        if gone && state == .done { return ("trash", Color.gray) }
        switch state {
        case .done: return ("checkmark", PhotosTokens.up)
        case .uploading, .verifying: return ("arrow.up", Color.blue)
        case .failed: return ("exclamationmark", PhotosTokens.danger)
        case .queued: return ("clock", Color.gray)
        case .skipped, nil: return nil
        }
    }
    var label: String {
        if gone && state == .done { return t("ios.photos.deleted_in_ownwing_photos", "Deleted in OwnWing Photos") }
        switch state {
        case .done: return t("ios.photos.backed_up", "Backed up")
        case .uploading, .verifying: return t("ios.photos.going_up", "Going up")
        case .failed: return t("ios.photos.needs_a_look", "Needs a look")
        case .queued: return t("ios.photos.waiting", "Waiting")
        case .skipped, nil: return t("ios.photos.not_backed_up", "Not backed up")
        }
    }
}

/// Deleted in Photos: on this iPhone, backed up once, then deleted in Photos (its trash, or for good).
/// Back up again, or delete from the iPhone too.
struct DeletedInPhotosSheet: View {
    let backup: PhotosBackup
    @Environment(\.dismiss) private var dismiss
    @Environment(\.photos) private var style
    @State private var busy = false
    private let columns = [GridItem(.adaptive(minimum: 76), spacing: 4)]

    var body: some View {
        let list = backup.deletedInPhotos
        let trash = list.filter(\.inTrash).count
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    VStack(alignment: .leading, spacing: 10) {
                        Image(systemName: "trash.slash")
                            .font(.system(size: Metrics.type(24), weight: .semibold))
                            .foregroundStyle(style.accent.ink)
                            .frame(width: 56, height: 56)
                            .background(style.accent.accent, in: Circle())
                        Text(t("ios.photos.deleted_in_ownwing_photos", "Deleted in OwnWing Photos")).font(PhotosType.title).tracking(PhotosType.titleTracking).foregroundStyle(PhotosTokens.ink)
                        Text(t("ios.photos.these_are_on_your_iphone", "These are on your iPhone but no longer in OwnWing Photos: in the OwnWing Photos trash, or deleted. Free up space leaves them alone."))
                            .font(PhotosType.body).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true)
                        Text(summary(total: list.count, trash: trash)).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3)
                    }
                    LazyVGrid(columns: columns, spacing: 4) {
                        ForEach(list.prefix(60)) { p in
                            FreeUpThumb(key: p.id)
                                .overlay(alignment: .bottomLeading) {
                                    Text(p.inTrash ? t("ios.photos.in_trash", "In trash") : t("ios.photos.deleted", "Deleted"))
                                        .font(.system(size: Metrics.type(10), weight: .semibold))
                                        .foregroundStyle(.white)
                                        .padding(.horizontal, 6).padding(.vertical, 2)
                                        .background(.black.opacity(0.55), in: Capsule())
                                        .padding(5)
                                }
                                .accessibilityLabel(p.inTrash ? t("ios.photos.name_in_trash", "{name}, in the OwnWing Photos trash", ["name": p.name]) : t("ios.photos.name_deleted", "{name}, deleted in OwnWing Photos", ["name": p.name]))
                        }
                    }
                    if list.count > 60 {
                        Text(t("ios.photos.and_n_more", "and {n} more", ["n": list.count - 60])).font(.footnote).foregroundStyle(PhotosTokens.ink3)
                    }
                    VStack(alignment: .leading, spacing: 12) {
                        note("arrow.uturn.backward", trash > 0
                             ? t("ios.photos.backup_again_trash", "Back up again puts what is in the OwnWing Photos trash back in its folder and sends the others to your server once more.")
                             : t("ios.photos.backup_again", "Back up again sends them to your server once more."))
                        note("trash", t("ios.photos.delete_from_iphone_too_ios", "Delete from iPhone too: iOS asks you to confirm, and they stay in Recently Deleted on this iPhone for 30 days."))
                    }
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 24)
            }
            .scrollIndicators(.hidden)
            .background(PhotosTokens.canvas)
            .safeAreaInset(edge: .bottom) {
                VStack(spacing: 10) {
                    Button {
                        busy = true
                        Task { await backup.backUpAgain(list); busy = false; dismiss() }
                    } label: { Label(t("ios.photos.back_up_again", "Back up again"), systemImage: "arrow.up.circle").frame(maxWidth: .infinity) }
                        .buttonStyle(.photosPrimary)
                        .accessibilityIdentifier("deleted.backup")
                    Button(role: .destructive) {
                        busy = true
                        Task { let ok = await backup.deleteFromPhone(list); busy = false; if ok { dismiss() } }
                    } label: { Label(t("ios.photos.delete_from_iphone_too", "Delete from iPhone too"), systemImage: "trash").frame(maxWidth: .infinity) }
                        .buttonStyle(.photosDanger)
                        .accessibilityIdentifier("deleted.delete")
                }
                .disabled(busy || list.isEmpty)
                .padding(.horizontal, 20)
                .padding(.top, 10)
                .padding(.bottom, 8)
                .background { PhotosTokens.canvas.ignoresSafeArea(edges: .bottom) }
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { dismiss() } label: { Image(systemName: "xmark") }.accessibilityLabel(t("ios.photos.close", "Close"))
                }
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .presentationCornerRadius(PhotosTokens.rSheet)
    }

    func summary(total: Int, trash: Int) -> String {
        let deleted = total - trash
        var parts: [String] = []
        if trash > 0 { parts.append(t("ios.photos.n_in_trash", "{n} in the OwnWing Photos trash", ["n": trash])) }
        if deleted > 0 { parts.append(t("ios.photos.n_deleted", "{n} deleted", ["n": deleted])) }
        return parts.joined(separator: " · ")
    }

    func note(_ symbol: String, _ text: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: symbol).frame(width: 22).foregroundStyle(PhotosTokens.ink3)
            Text(text).font(.footnote).foregroundStyle(PhotosTokens.ink2).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// The ring around the account button (as Google Photos does): how much is safe while backup
/// works, a dot when something needs a look.
struct BackupAvatarRing: View {
    @State private var backup = PhotosBackup.shared
    var body: some View {
        let busy = backup.settings.enabled && backup.counts.pending > 0
        ZStack {
            if busy {
                Ring(backup.counts.fraction, tint: backup.gate.canRun ? PhotosTokens.up : PhotosTokens.ink3, lineWidth: 2.5)
                    .frame(width: 39, height: 39)
            }
        }
        .overlay(alignment: .topTrailing) {
            if backup.settings.enabled && !backup.issues.isEmpty {
                Circle().fill(PhotosTokens.danger).frame(width: 9, height: 9).overlay(Circle().stroke(PhotosTokens.shell, lineWidth: 1.5)).offset(x: 2, y: -2)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// A floating glass pill on Photos' Home while backup is going, paused or has something to show;
/// an invitation once when backup was never turned on.
struct BackupHomePill: View {
    @State private var backup = PhotosBackup.shared
    var body: some View {
        let s = backup.settings
        if let alert = backup.alert {
            // off, or on but going nowhere: red, with what's wrong and the fix
            BackupAlertCard(alert: alert, backup: backup)
        } else if s.enabled && (backup.counts.pending > 0 || !backup.issues.isEmpty || !backup.gate.canRun) {
            let st = BackupText.status(backup.counts, gate: backup.gate, running: backup.running, lastBackup: backup.lastBackup)
            pill(icon: backup.issues.isEmpty ? "arrow.up.circle" : "exclamationmark.circle", title: st.title, detail: st.detail)
        }
    }

    func pill(icon: String, title: String, detail: String) -> some View {
        NavigationLink(value: PhotosRoute.backup) {
            HStack(spacing: 12) {
                Image(systemName: icon).font(.system(size: Metrics.type(18), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).font(.system(size: Metrics.type(15), weight: .semibold)).foregroundStyle(PhotosTokens.ink)
                    Text(detail).font(.system(size: Metrics.type(12.5))).foregroundStyle(PhotosTokens.ink2)
                }
                Spacer(minLength: 6)
                Image(systemName: "chevron.forward").font(.system(size: Metrics.type(12), weight: .semibold)).foregroundStyle(PhotosTokens.ink3)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .glassEffect(.regular.interactive(), in: Capsule())
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 16)
        .accessibilityIdentifier("backup.pill")
    }
}

/// Backup is off, or on but not getting anywhere (BackupAlert): a red card saying what's wrong, and
/// the one button that fixes it. On Photos' Home (tapping it opens Backup) and atop the Backup page.
/// Android draws the same card in its own look.
struct BackupAlertCard: View {
    let alert: BackupAlert
    let backup: PhotosBackup
    /// On Home the card opens the Backup page; on the page itself it doesn't.
    var opensBackup = true
    @State private var onboarding = false
    @State private var working = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if opensBackup {
                NavigationLink(value: PhotosRoute.backup) { head(chevron: true) }.buttonStyle(.plain)
            } else {
                head(chevron: false)
            }
            if let label = fixLabel {
                Button { Task { await fix() } } label: {
                    Text(label).frame(maxWidth: .infinity)
                }
                .buttonStyle(.photos(.alarm))
                .disabled(working)
                .accessibilityIdentifier("backup.alert.fix")
            }
        }
        .padding(16)
        .background(PhotosTokens.dangerSoft, in: RoundedRectangle(cornerRadius: PhotosTokens.rCard, style: .continuous))
        // Home's 16 pt edge; in the Backup page's list the row is already inset
        .padding(.horizontal, opensBackup ? 16 : 0)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("backup.alert")
        .sheet(isPresented: $onboarding) { BackupOnboarding(backup: backup) }
    }

    func head(chevron: Bool) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: alert.fix == .turnOn ? "icloud.slash.fill" : "exclamationmark.icloud.fill")
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(PhotosTokens.danger)
                .frame(width: 26)
            VStack(alignment: .leading, spacing: 2) {
                Text(alert.title).font(.system(size: 16, weight: .semibold)).foregroundStyle(PhotosTokens.danger)
                Text(alert.detail).font(.system(size: 13.5)).foregroundStyle(PhotosTokens.ink2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            if chevron {
                Image(systemName: "chevron.forward").font(.system(size: 12, weight: .semibold)).foregroundStyle(PhotosTokens.ink3)
                    .padding(.top, 4)
            }
        }
        .contentShape(Rectangle())
    }

    var fixLabel: String? {
        switch alert.fix {
        case .turnOn: return t("ios.photos.alert.turn_on", "Turn on backup")
        case .signIn: return t("ios.photos.alert.sign_in", "Sign in again")
        case .allowAccess: return t("ios.photos.allow_access", "Allow access")
        case .retry: return t("ios.photos.alert.retry", "Try again")
        case .open: return nil
        }
    }

    func fix() async {
        working = true
        defer { working = false }
        switch alert.fix {
        case .turnOn:
            // the first time: what backup does and from when, then iOS's photo permission
            if backup.settings.onboarded { await backup.turnBackOn() } else { onboarding = true }
        case .signIn: await backup.signInAgain()
        case .allowAccess:
            if backup.access == .notAsked { await backup.requestAccess() }
            else if let u = URL(string: UIApplication.openSettingsURLString) { await UIApplication.shared.open(u) }
        case .retry: backup.retryNow()
        case .open: break
        }
    }
}

/// The Backup line at the top of Photos' Settings and in More.
struct BackupSettingsRow: View {
    @State private var backup = PhotosBackup.shared
    var body: some View {
        let st = BackupText.status(backup.counts, gate: backup.gate, running: backup.running, lastBackup: backup.lastBackup)
        // the ring stands where a Settings row's chip would
        SettingLabel(t("ios.photos.backup", "Backup"), subtitle: st.title) {
            ZStack {
                Ring(backup.counts.fraction, tint: backup.gate.canRun ? PhotosTokens.up : PhotosTokens.ink3, lineWidth: 3)
                Image(systemName: "arrow.up").font(.system(size: Metrics.type(11), weight: .bold))
            }
            .frame(width: 29, height: 29)
        }
    }
}
#endif
