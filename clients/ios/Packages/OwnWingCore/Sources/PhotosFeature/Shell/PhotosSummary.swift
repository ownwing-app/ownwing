import SwiftUI
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Photos' card on the Home hub: today's memory full bleed, in Photos' own look (its yellow, its
/// mark), and the library at a glance.
public struct PhotosHubCard: View {
    let model: PhotosModel
    public init(model: PhotosModel) { self.model = model }
    @AppStorage(PhotosPrefs.accentKey) private var accentRaw = PhotosAccent.yellow.rawValue

    public var body: some View {
        let accent = PhotosAccent(rawValue: accentRaw) ?? .yellow
        let memory = model.memories.value?.featured?.first
        ZStack(alignment: .bottomLeading) {
            Group {
                if let key = memory?.covers?.first?.key {
                    RemoteImage(model.thumb(key, .large), headers: model.headers, maxPixel: 1200,
                                placeholder: memory?.covers?.first?.color.map { Color(hex: $0) } ?? accent.soft)
                } else {
                    LinearGradient(colors: [accent.accent, accent.accent2], startPoint: .topLeading, endPoint: .bottomTrailing)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            LinearGradient(stops: [.init(color: .black.opacity(0.35), location: 0), .init(color: .clear, location: 0.35),
                                   .init(color: .clear, location: 0.5), .init(color: .black.opacity(0.62), location: 1)],
                           startPoint: .top, endPoint: .bottom)
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 8) {
                    AppMark(.photos, size: 30)
                    Text(t("ios.photos.photos", "Photos")).font(.system(size: 17, weight: .semibold))
                    Spacer()
                    if let n = model.status?.photos {
                        Text(PhotosFormat.count(n, "photo")).font(.system(size: 13, weight: .medium)).monospacedDigit()
                            .padding(.horizontal, 10).frame(height: 26).background(.black.opacity(0.25), in: Capsule())
                    }
                }
                Spacer(minLength: 20)
                if let m = memory {
                    Text(m.kindLabel).font(.system(size: 12, weight: .semibold)).textCase(nil).opacity(0.85)
                    Text(m.title).font(.system(size: 26, weight: .bold)).tracking(-0.6).lineLimit(2)
                    Text([m.place, m.count.map { PhotosFormat.count($0, "photo") }].compactMap { $0 }.joined(separator: " · "))
                        .font(.system(size: 13, weight: .medium)).opacity(0.85).padding(.top, 2)
                } else if model.memories.error != nil {
                    Text(t("ios.photos.your_photos", "Your photos")).font(.system(size: 26, weight: .bold)).tracking(-0.6)
                    Text(t("ios.photos.photos_isn_t_answering_right", "Photos isn't answering right now.")).font(.system(size: 13, weight: .medium)).opacity(0.85)
                } else {
                    Text(t("ios.photos.your_photos", "Your photos")).font(.system(size: 26, weight: .bold)).tracking(-0.6)
                    Text(t("ios.photos.memories_people_and_places", "Memories, people and places")).font(.system(size: 13, weight: .medium)).opacity(0.85)
                }
            }
            .foregroundStyle(.white)
            .padding(18)
        }
        .frame(height: 280)
        .clipShape(RoundedRectangle(cornerRadius: 28, style: .continuous))
        .contentShape(RoundedRectangle(cornerRadius: 28, style: .continuous))
        .task {
            if model.memories.value == nil { await model.loadMemories() }
            if model.status == nil { await model.refreshStatus() }
        }
    }
}

extension Memory {
    /// "On this day", "Trip", … for the hub's small line above the title.
    var kindLabel: String {
        switch kind {
        case "on_this_day": t("ios.photos.kind.on_this_day", "On this day")
        case "trip": t("ios.photos.kind.trip", "Trip")
        case "person": t("ios.photos.kind.people", "People")
        case "year": t("ios.photos.kind.year", "A year ago")
        case "day": t("ios.photos.kind.day", "A day to remember")
        default: t("ios.photos.kind.memory", "Memory")
        }
    }
}
