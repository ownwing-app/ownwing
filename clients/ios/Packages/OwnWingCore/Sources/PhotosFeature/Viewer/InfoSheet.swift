import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The details (viewer/Caption.tsx), written like an agency caption: dateline, what happens, the
/// camera, the file. Every line that maps to the file opens its sheet.
struct InfoSheet: View {
    let id: UInt32
    let asset: Asset?
    var reload: () async -> Void
    var go: (PhotosRoute) -> Void
    @Environment(PhotosModel.self) private var model
    @Environment(PhotosActions.self) private var actions
    @Environment(\.photos) private var style
    @State private var allText = false

    var body: some View {
        ScrollView {
            if let a = asset {
                VStack(alignment: .leading, spacing: 4) {
                    line("calendar", edit: { actions.open(.date([a.id])) }) {
                        Text(a.taken_at.map { PhotosFormat.fullCaptionDate($0, tz: a.tz_offset) } ?? t("ios.photos.no_date", "No date")).font(.system(size: Metrics.type(16), weight: .semibold))
                        Text(Self.source(a.taken_src)).small()
                    }
                    Button { actions.open(.caption([a.id])) } label: {
                        HStack {
                            Text((a.description?.isEmpty == false ? a.description : nil) ?? t("ios.photos.add_a_caption", "Add a caption"))
                                .font(.system(size: Metrics.type(16)))
                                .foregroundStyle(a.description?.isEmpty == false ? PhotosTokens.ink : PhotosTokens.ink3)
                                .multilineTextAlignment(.leading)
                            Spacer()
                            Image(systemName: "pencil").font(.caption).foregroundStyle(PhotosTokens.ink3)
                        }
                        .padding(.vertical, 10)
                    }
                    .buttonStyle(.plain)
                    Divider()
                    line("mappin.and.ellipse", edit: { actions.open(.place([a.id])) }) {
                        if let p = a.place {
                            Text([p.name, p.name_ar].compactMap { $0 }.joined(separator: " · ")).font(.system(size: Metrics.type(15.5), weight: .semibold))
                            Text([p.admin1?.components(separatedBy: " / ").first, p.country?.components(separatedBy: " / ").first].compactMap { $0 }.joined(separator: ", ")).small()
                        } else if a.lat == nil {
                            Text(t("ios.photos.add_a_place", "Add a place")).font(.system(size: Metrics.type(15.5), weight: .semibold)).foregroundStyle(PhotosTokens.ink3)
                        }
                        if let lat = a.lat, let lon = a.lon { Text(String(format: "%.5f, %.5f", lat, lon)).small().monospacedDigit() }
                    }
                    if a.camera != nil || a.exif != nil {
                        line("camera", edit: nil) {
                            Text(a.camera ?? t("ios.photos.unknown_camera", "Unknown camera")).font(.system(size: Metrics.type(15.5), weight: .semibold))
                            if let e = a.exif { Text(e).small().monospacedDigit() }
                            if let l = a.lens { Text(l).small() }
                        }
                    }
                    line("doc", edit: { actions.open(.rename(a.id)) }) {
                        Text(a.fileName ?? "").font(.system(size: Metrics.type(15.5), weight: .semibold)).lineLimit(2)
                        Text(Self.fileLine(a)).small().monospacedDigit()
                    }
                    line("folder", edit: { actions.open(.move([a.id])) }) {
                        Text(a.folder?.isEmpty == false ? a.folder! : t("ios.photos.photos", "Photos")).font(.system(size: Metrics.type(15.5), weight: .semibold))
                        Text(t("ios.photos.folder_in_your_library", "Folder in your library")).small()
                    }
                    if let b = a.backup {
                        line("icloud.and.arrow.up", edit: nil) {
                            Text(t("ios.photos.backed_up_from", "Backed up from {device}", ["device": b.device])).font(.system(size: Metrics.type(15.5), weight: .semibold))
                            Text(Date(timeIntervalSince1970: TimeInterval(b.at)).formatted(date: .abbreviated, time: .shortened)).small()
                        }
                    }
                    if let faces = a.faces, !faces.isEmpty {
                        HStack(alignment: .top, spacing: 14) {
                            Image(systemName: "person.crop.circle").frame(width: 24).foregroundStyle(PhotosTokens.ink2)
                            ScrollView(.horizontal, showsIndicators: false) {
                                HStack(spacing: 12) {
                                    ForEach(faces) { f in
                                        Button {
                                            if let pid = f.person_id { go(.person(Person(id: pid, name: f.name, hidden: nil, count: nil, face: f.id))) }
                                        } label: {
                                            VStack(spacing: 4) {
                                                RemoteImage(model.face(f.id), headers: model.headers, maxPixel: 160, placeholder: PhotosTokens.tileEmpty)
                                                    .frame(width: 52, height: 52).clipShape(Circle())
                                                Text(f.name ?? (f.person_id != nil ? t("ios.photos.unnamed", "Unnamed") : t("ios.photos.unknown", "Unknown"))).font(.system(size: Metrics.type(11.5))).lineLimit(1).frame(width: 60)
                                            }
                                        }
                                        .buttonStyle(.plain)
                                        .disabled(f.person_id == nil)
                                    }
                                }
                            }
                        }
                        .padding(.vertical, 10)
                        Divider()
                    }
                    line("rectangle.stack", edit: { actions.open(.album([a.id])) }) {
                        Text((a.albums ?? []).isEmpty ? t("ios.photos.add_to_an_album", "Add to an album") : (a.albums ?? []).map(\.name).joined(separator: ", ")).font(.system(size: Metrics.type(15.5), weight: .semibold))
                    }
                    if let c = a.caption, !c.isEmpty {
                        line("wand.and.stars", edit: nil) {
                            Text(t("ios.photos.what_photos_sees", "What Photos sees")).small()
                            Text(c).font(.system(size: Metrics.type(15)))
                        }
                    }
                    if let t = a.text, !t.isEmpty { photoText(t) }
                    Button { Task { await model.setPrivate([a.id], !a.isPrivate); await reload() } } label: {
                        lineBody(a.isPrivate ? "lock.fill" : "lock.open") {
                            Text(a.isPrivate ? t("ios.photos.private", "Private") : t("ios.photos.mark_private", "Mark private")).font(.system(size: Metrics.type(15.5), weight: .semibold))
                            Text(a.isPrivate ? t("ios.photos.private_off_home", "{reason}Off Home, Memories and share links. Tap to undo.", ["reason": a.private_reason.map { $0.prefix(1).uppercased() + $0.dropFirst() + ". " } ?? ""]) : t("ios.photos.keep_it_off_home", "Keep it off Home, Memories and share links")).small()
                        }
                    }
                    .buttonStyle(.plain)
                    if let raw = a.raw_id {
                        Button { Task { await actions.shareFiles([raw], model: model) } } label: {
                            lineBody("camera.aperture") {
                                Text(t("ios.photos.raw_file_kept_with_it", "RAW file kept with it")).font(.system(size: Metrics.type(15.5), weight: .semibold))
                                Text(t("ios.photos.download_the_dng", "Download the DNG")).small()
                            }
                        }
                        .buttonStyle(.plain)
                    }
                    if a.isLive {
                        Text(t("ios.photos.live_photo_hold_live_to", "Live Photo: hold LIVE to play. Its motion file travels with it.")).small().padding(.vertical, 10)
                    }
                }
                .padding(.horizontal, 20).padding(.top, 20).padding(.bottom, 40)
            } else {
                ProgressView().padding(40)
            }
        }
    }

    func line<C: View>(_ symbol: String, edit: (() -> Void)?, @ViewBuilder _ content: () -> C) -> some View {
        Group {
            if let edit {
                Button(action: edit) {
                    HStack { lineBody(symbol, content); Image(systemName: "pencil").font(.caption).foregroundStyle(PhotosTokens.ink3) }
                }
                .buttonStyle(.plain)
            } else {
                lineBody(symbol, content)
            }
        }
    }

    func lineBody<C: View>(_ symbol: String, @ViewBuilder _ content: () -> C) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 14) {
                Image(systemName: symbol).font(.system(size: Metrics.type(17))).frame(width: 24).foregroundStyle(PhotosTokens.ink2).padding(.top, 1)
                VStack(alignment: .leading, spacing: 2) { content() }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 11)
            .contentShape(Rectangle())
            Divider()
        }
    }

    func photoText(_ text: String) -> some View {
        let lines = text.components(separatedBy: "\n")
        let long = lines.count > 6
        return lineBody("textformat") {
            Text(t("ios.photos.text_in_this_photo", "Text in this photo")).small()
            Text((allText || !long ? lines : Array(lines.prefix(6))).joined(separator: "\n")).font(.system(size: Metrics.type(14.5))).textSelection(.enabled)
            HStack(spacing: 14) {
                if long { Button(allText ? t("ios.photos.less", "Less") : t("ios.photos.all_lines", "All {n} lines", ["n": lines.count])) { withAnimation(style.spring) { allText.toggle() } } }
                Button { Pasteboard.copy(text); model.toaster.show(t("ios.photos.text_copied", "Text copied")) } label: { Label(t("ios.photos.copy", "Copy"), systemImage: "doc.on.doc") }
            }
            .font(.system(size: Metrics.type(13.5), weight: .semibold))
            .foregroundStyle(style.accent.text)
            .padding(.top, 4)
        }
    }

    static func source(_ s: String?) -> String {
        switch s {
        case "exif": return t("ios.photos.date.exif", "Date from the camera")
        case "quicktime": return t("ios.photos.date.quicktime", "Date from the video")
        case "filename": return t("ios.photos.date.filename", "Date from the file name")
        case "createdate": return t("ios.photos.date.createdate", "Date from the file")
        case "folder": return t("ios.photos.date.folder", "Date from the folder")
        case "mtime": return t("ios.photos.date.mtime", "Date from the file date (no date inside)")
        default: return ""
        }
    }

    static func fileLine(_ a: Asset) -> String {
        let name = a.fileName ?? ""
        let ext = name.contains(".") ? (name.split(separator: ".").last.map { $0.uppercased() } ?? "") : ""
        var parts: [String] = []
        if !ext.isEmpty { parts.append(ext) }
        if let w = a.width, let h = a.height {
            parts.append(String(format: "%.1f MP", Double(w * h) / 1e6))
            parts.append("\(w) × \(h)")
        }
        if let s = a.mainFile?.size { parts.append(PhotosFormat.bytes(s)) }
        if let d = a.duration_ms { parts.append(String(format: "%.1f s", Double(d) / 1000)) }
        return parts.joined(separator: " · ")
    }
}

extension Text {
    func small() -> some View { font(.system(size: Metrics.type(13))).foregroundStyle(PhotosTokens.ink3) }
}
