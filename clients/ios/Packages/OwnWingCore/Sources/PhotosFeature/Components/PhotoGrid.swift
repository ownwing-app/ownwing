import SwiftUI
#if canImport(UIKit)
import UIKit
#endif
import OwnWingCore
import OwnWingUI
import PhotosCore

/// The library grid: the web's layouts (GridLayout), drawn as absolutely positioned tiles of which
/// only the ones near the screen exist (the web's pooled tiles). Place it inside a ScrollView.
struct PhotoGrid: View {
    let items: [TimelineItem]
    @Binding var view: GridView
    var dayLabels: [Int64: String] = [:]
    @Binding var selection: Set<UInt32>
    @Binding var selecting: Bool
    var zoom: Namespace.ID
    /// the sections and their positions, for the library's fast-scroll label
    var onLayout: ((GridLayout) -> Void)? = nil
    var open: (Int) -> Void

    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var layout: GridLayout = .empty
    @State private var width: CGFloat = 0
    @State private var visible: CGRect = .zero
    @State private var pinch: CGFloat = 1

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.clear.frame(height: layout.height)
            // flat lists (search's Best matches) have no headings: their height is 0, and a heading
            // drawn anyway spilled up over whatever sits above the grid
            // the layout is rebuilt just after the items change (search results, filters): until it
            // matches them, draw nothing rather than read an index the new list doesn't have
            let ready = layout.boxes.count == items.count
            ForEach(ready && layout.header > 1 ? layout.sectionsVisible(in: visible).filter { $0.start < items.count } : [], id: \.self) { sec in
                Dateline(section: sec, layout: layout, items: items, place: layout.group == .day ? dayLabels[sec.key] : nil)
                    .frame(width: sec.w, height: layout.header, alignment: .bottomLeading)
                    .offset(x: sec.x, y: sec.y)
            }
            ForEach(ready ? layout.visible(in: visible) : [], id: \.self) { i in
                let box = layout.boxes[i]
                Group {
                    if layout.view == .list {
                        ListRow(item: items[i])
                    } else {
                        Tile(item: items[i], size: box.size, selected: selection.contains(items[i].id), selecting: selecting)
                            .modifier(ZoomSourceTile(id: items[i].id, namespace: zoom))
                    }
                }
                .frame(width: box.width, height: box.height)
                .contentShape(Rectangle())
                .onTapGesture { tap(i) }
                .onLongPressGesture(minimumDuration: 0.42) { longPress(i) }
                .offset(x: box.minX, y: box.minY)
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .padding(.horizontal, layout.view == .list ? 0 : 0)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { w in
            if abs(w - width) > 0.5 { width = w; relayout() }
        }
        .onGeometryChange(for: CGRect.self) { proxy in
            // the part of the grid inside the scroll view's visible area, plus a screen of margin
            let f = proxy.frame(in: .scrollView)
            let h = proxy.bounds(of: .scrollView)?.height ?? 900
            return CGRect(x: 0, y: -f.minY - h * 0.75, width: f.width, height: h * 3.5)
        } action: { r in
            if abs(r.minY - visible.minY) > 40 || visible == .zero { visible = r }
        }
        .onChange(of: items) { relayout() }
        .onChange(of: view) { relayout() }
        // a pinch that changes the size lands with a tap; picking photos ticks
        .ownwingSensory(.impact(weight: .light), trigger: view)
        .ownwingSensory(.selection, trigger: selection)
        .simultaneousGesture(MagnifyGesture().onChanged { v in pinch = v.magnification }.onEnded { _ in
            // the web's thresholds: above 1.35 zooms in, below 0.74 zooms out
            if pinch > 1.35, view.bigger != view { withAnimation(style.spring) { view = view.bigger } }
            else if pinch < 0.74, view.smaller != view { withAnimation(style.spring) { view = view.smaller } }
            pinch = 1
        })
    }

    func relayout() {
        guard width > 0 else { return }
        // the Mac: a window's layout (the web's desktop one) with Photos for Mac's 2 pt gutters
        layout = AppleDevice.isMac ? GridLayout.make(items: items, width: width, view: view, phone: false, gutter: 2) : GridLayout.make(items: items, width: width, view: view, phone: true)
        onLayout?(layout)
    }

    func tap(_ i: Int) {
        guard items.indices.contains(i) else { return }
        if selecting { toggle(items[i].id) } else { open(i) }
    }

    func longPress(_ i: Int) {
        guard !selecting, items.indices.contains(i) else { return }
        Haptics.impact(.light)
        withAnimation(style.spring) {
            selecting = true
            selection.insert(items[i].id)
        }
    }

    func toggle(_ id: UInt32) {
        Haptics.selection()
        withAnimation(style.spring) {
            if selection.contains(id) { selection.remove(id) } else { selection.insert(id) }
        }
    }
}

/// "Montréal, Wednesday 18 November · 3 items" (the web's dateline: place, date, count).
struct Dateline: View {
    let section: GridSection
    let layout: GridLayout
    let items: [TimelineItem]
    let place: String?

    var body: some View {
        let takenAt = items[section.start].taken
        let when: String = layout.group == .month ? PhotosFormat.monthLine(takenAt) : section.packed && section.w < 300 ? PhotosFormat.datelineShort(takenAt) : PhotosFormat.dateline(takenAt)
        let title = section.key == -1 ? t("ios.photos.no_date", "No date") : place.map { t("ios.photos.place_and_date", "{place}, {when}", ["place": $0, "when": when]) } ?? when
        VStack(alignment: .leading, spacing: 1) {
            Text(title).font(layout.group == .month ? .system(size: Metrics.type(15), weight: .semibold) : PhotosType.dateline).tracking(-0.2).foregroundStyle(PhotosTokens.ink).lineLimit(1)
            Text(section.key == -1 ? t("ios.photos.undated_section", "{photos} with no date in the file · set one from a photo's details", ["photos": PhotosFormat.count(section.count, "photo")]) : PhotosFormat.count(section.count, "item"))
                .font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
        }
        .padding(.leading, layout.view == .list ? Metrics.gutter : (AppleDevice.isMac ? Metrics.gutter - 2 : 2))
        .padding(.bottom, AppleDevice.isMac ? 6 : 8)
    }
}

/// One photo: its average colour first, then the thumbnail sized to the tile, plus its badges.
struct Tile: View {
    let item: TimelineItem
    let size: CGSize
    var selected = false
    var selecting = false
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @Environment(\.displayScale) private var scale

    var thumbSize: PhotosAPI.ThumbSize {
        let px = max(size.width, size.height) * scale
        return px <= 150 ? .small : px <= 400 ? .medium : .large
    }

    var body: some View {
        ZStack {
            RemoteImage(item.hasThumb ? model.thumb(item.keyHex, thumbSize) : nil, headers: model.headers, maxPixel: max(size.width, size.height) * scale, placeholder: Color(hex: item.color))
            badges
        }
        // a photo of another shape fills the tile and never spills out of it
        .frame(width: size.width, height: size.height)
        .clipShape(RoundedRectangle(cornerRadius: PhotosTokens.rTile, style: .continuous))
        .scaleEffect(selecting ? (selected ? 0.84 : 0.94) : 1)
        .background {
            if selected { RoundedRectangle(cornerRadius: PhotosTokens.rTile, style: .continuous).fill(style.accent.accent.opacity(0.32)) }
        }
        .overlay(alignment: .topTrailing) {
            if selecting {
                ZStack {
                    Circle().fill(selected ? style.accent.accent : Color.black.opacity(0.25)).frame(width: 22, height: 22)
                    Circle().strokeBorder(.white, lineWidth: selected ? 0 : 1.5).frame(width: 22, height: 22)
                    if selected { Image(systemName: "checkmark").font(.system(size: Metrics.type(11), weight: .heavy)).foregroundStyle(style.accent.ink) }
                }
                .padding(6)
                .transition(.scale.combined(with: .opacity))
            }
        }
        .accessibilityElement()
        .accessibilityLabel(accessibilityText)
        .accessibilityAddTraits(selected ? [.isImage, .isSelected] : .isImage)
    }

    @ViewBuilder var badges: some View {
        let shadow = Color.black.opacity(0.45)
        ZStack {
            if item.isVideo {
                Text(PhotosFormat.duration(Int(item.duration)))
                    .font(.system(size: Metrics.type(11), weight: .semibold)).monospacedDigit()
                    .foregroundStyle(.white).shadow(color: shadow, radius: 2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing).padding(5)
            } else if item.isPrivate {
                Image(systemName: "lock.fill").font(.system(size: Metrics.type(10), weight: .bold)).foregroundStyle(.white).shadow(color: shadow, radius: 2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing).padding(5)
            }
            if item.isVideo || item.isLive {
                Image(systemName: item.isVideo ? "play.fill" : "livephoto").font(.system(size: Metrics.type(10), weight: .bold)).foregroundStyle(.white).shadow(color: shadow, radius: 2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading).padding(5)
            }
            if item.isFavorite {
                Image(systemName: "heart.fill").font(.system(size: Metrics.type(10), weight: .bold)).foregroundStyle(.white).shadow(color: shadow, radius: 2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading).padding(5)
            }
            if item.hasRaw {
                Text(t("ios.photos.raw", "RAW")).font(.system(size: Metrics.type(9), weight: .heavy)).foregroundStyle(.white)
                    .padding(.horizontal, 4).padding(.vertical, 1).background(.black.opacity(0.45), in: RoundedRectangle(cornerRadius: 3))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing).padding(5)
            }
        }
    }

    var accessibilityText: String {
        var parts = [item.isVideo ? t("ios.photos.video", "Video") : item.isLive ? t("ios.photos.live_photo", "Live photo") : t("ios.photos.photo", "Photo")]
        if !item.isUndated { parts.append(PhotosFormat.dateline(item.taken)) }
        if item.isFavorite { parts.append(t("ios.photos.favourite", "favourite")) }
        return parts.joined(separator: ", ")
    }
}

/// The List view's row: thumbnail, date and kind (names and folders come with /api/assets/brief).
struct ListRow: View {
    let item: TimelineItem
    @Environment(PhotosModel.self) private var model
    var body: some View {
        HStack(spacing: 12) {
            RemoteImage(model.thumb(item.keyHex, .small), headers: model.headers, maxPixel: 150, placeholder: Color(hex: item.color))
                .frame(width: AppleDevice.isMac ? 40 : 52, height: AppleDevice.isMac ? 40 : 52)
                .clipShape(RoundedRectangle(cornerRadius: AppleDevice.isMac ? 5 : 8, style: .continuous))
            VStack(alignment: .leading, spacing: AppleDevice.isMac ? 1 : 3) {
                Text(model.brief[item.id]?.name ?? (item.isUndated ? t("ios.photos.no_date", "No date") : PhotosFormat.datelineShort(item.taken)))
                    .font(AppleDevice.isMac ? .body : .system(size: 15, weight: .medium)).foregroundStyle(PhotosTokens.ink).lineLimit(1)
                Text(detail).font(PhotosType.meta).foregroundStyle(PhotosTokens.ink3).lineLimit(1)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, Metrics.gutter)
        .task(id: item.id) { await model.loadBrief(item.id) }
    }

    var detail: String {
        let size = "\(item.width) × \(item.height)"
        let kind = item.isVideo ? t("ios.photos.kind_video", "Video · {duration}", ["duration": PhotosFormat.duration(Int(item.duration))]) : item.isLive ? t("ios.photos.kind_live", "Live photo · {size}", ["size": size]) : t("ios.photos.kind_photo", "Photo · {size}", ["size": size])
        let when = item.isUndated ? nil : "\(PhotosFormat.datelineShort(item.taken)) · \(PhotosFormat.clock(item.taken))"
        return [when, kind].compactMap { $0 }.joined(separator: " · ")
    }
}

/// A tile the viewer zooms out of and back into.
struct ZoomSourceTile: ViewModifier {
    let id: UInt32
    let namespace: Namespace.ID
    func body(content: Content) -> some View { content.matchedTransitionSource(id: id, in: namespace) }
}
