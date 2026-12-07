import Foundation
import OwnWingCore
import CoreGraphics
import PhotosCore

/// The library layouts, a line-for-line port of apps/photos/web/src/grid/layout.ts (keep them in
/// step): stories (a dateline per day, a lead photo when the day has 5+), justified grids, square
/// grids, a list, and flat (search by relevance). Pure; computed off the main thread.
public enum GridView: String, CaseIterable, Identifiable, Sendable {
    case stories
    case gridS = "grid-s", gridM = "grid-m", gridL = "grid-l"
    case squaresS = "squares-s", squaresM = "squares-m", squaresL = "squares-l"
    case list, flat
    public var id: String { rawValue }

    /// The switcher's four families (the web's view bar).
    public enum Family: String, CaseIterable, Identifiable, Sendable {
        case stories, grid, squares, list
        public var id: String { rawValue }
        public var label: String {
            switch self {
            case .stories: return t("ios.photos.view.stories", "Stories")
            case .grid: return t("ios.photos.view.grid", "Grid")
            case .squares: return t("ios.photos.view.squares", "Squares")
            case .list: return t("ios.photos.view.list", "List")
            }
        }
        public var symbol: String {
            switch self {
            case .stories: return "rectangle.grid.1x2"
            case .grid: return "square.grid.3x2"
            case .squares: return "square.grid.3x3"
            case .list: return "list.bullet"
            }
        }
        public var note: String {
            switch self {
            case .stories: return t("ios.photos.layout.stories", "Each day led by its best photo")
            case .grid: return t("ios.photos.layout.grid", "Every photo in rows, at its own shape")
            case .squares: return t("ios.photos.layout.squares", "Even squares, cropped to fill")
            case .list: return t("ios.photos.layout.list", "Names, dates, places and folders")
            }
        }
    }

    public var family: Family {
        switch self {
        case .stories, .flat: return .stories
        case .gridS, .gridM, .gridL: return .grid
        case .squaresS, .squaresM, .squaresL: return .squares
        case .list: return .list
        }
    }

    /// Pinch in: bigger tiles; pinch out: smaller (the web's thresholds live in the gesture).
    public var bigger: GridView {
        switch self {
        case .stories: return .gridL
        case .gridS: return .gridM
        case .gridM: return .gridL
        case .squaresS: return .squaresM
        case .squaresM: return .squaresL
        default: return self
        }
    }

    public var smaller: GridView {
        switch self {
        case .stories: return .gridM
        case .gridL: return .gridM
        case .gridM: return .gridS
        case .squaresL: return .squaresM
        case .squaresM: return .squaresS
        default: return self
        }
    }
}

public struct GridSection: Sendable, Hashable {
    public var start: Int
    public var end: Int
    public var y: CGFloat
    public var x: CGFloat
    public var w: CGFloat
    public var packed: Bool
    /// day number (taken / 86400), month number (year * 12 + month), or -1 for "No date"
    public var key: Int64
    public var lead: Int
    public var count: Int { end - start }
}

public struct GridLayout: Sendable {
    public var width: CGFloat
    public var view: GridView
    public var group: Group
    public var height: CGFloat
    public var header: CGFloat
    public var boxes: [CGRect]
    public var sections: [GridSection]

    public enum Group: Sendable { case day, month, none }

    public static let empty = GridLayout(width: 0, view: .stories, group: .day, height: 0, header: 0, boxes: [], sections: [])

    struct Spec {
        enum Kind { case justified, squares, list }
        var kind: Kind
        var group: Group
        var rowH: CGFloat
        var target: CGFloat
        var header: CGFloat
        var lead: Bool
        var pack: Bool
        var small: Bool
    }

    static func spec(_ view: GridView, phone p: Bool) -> Spec {
        switch view {
        case .stories: return Spec(kind: .justified, group: .day, rowH: p ? 148 : 236, target: 0, header: p ? 52 : 64, lead: true, pack: true, small: false)
        case .gridL: return Spec(kind: .justified, group: .day, rowH: p ? 190 : 320, target: 0, header: p ? 52 : 64, lead: false, pack: true, small: false)
        case .gridM: return Spec(kind: .justified, group: .day, rowH: p ? 104 : 168, target: 0, header: p ? 44 : 52, lead: false, pack: true, small: false)
        case .gridS: return Spec(kind: .justified, group: .month, rowH: p ? 62 : 92, target: 0, header: p ? 38 : 44, lead: false, pack: false, small: true)
        case .squaresL: return Spec(kind: .squares, group: .day, rowH: 0, target: p ? 180 : 300, header: p ? 52 : 60, lead: false, pack: false, small: false)
        case .squaresM: return Spec(kind: .squares, group: .day, rowH: 0, target: p ? 120 : 190, header: p ? 44 : 52, lead: false, pack: false, small: false)
        case .squaresS: return Spec(kind: .squares, group: .month, rowH: 0, target: p ? 74 : 110, header: p ? 38 : 44, lead: false, pack: false, small: true)
        case .list: return Spec(kind: .list, group: .month, rowH: p ? 68 : 64, target: 0, header: p ? 48 : 56, lead: false, pack: false, small: false)
        case .flat: return Spec(kind: .justified, group: .none, rowH: p ? 104 : 168, target: 0, header: 0, lead: false, pack: false, small: false)
        }
    }

    public static func dayOf(_ t: Int64) -> Int64 { t >= 0 ? t / 86400 : (t - 86399) / 86400 }

    public static func monthOf(_ t: Int64) -> Int64 {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        let c = cal.dateComponents([.year, .month], from: Date(timeIntervalSince1970: TimeInterval(t)))
        return Int64(c.year ?? 1970) * 12 + Int64((c.month ?? 1) - 1)
    }

    /// `gutter`: the space between tiles when a window wants its own (Photos for Mac's 2 pt); else the web's.
    public static func make(items: [TimelineItem], width W: CGFloat, view: GridView, phone: Bool = true, gutter: CGFloat? = nil) -> GridLayout {
        let n = items.count
        let sp = spec(view, phone: phone)
        let gap: CGFloat = sp.kind == .list ? 0 : gutter ?? (phone ? 3 : 5)
        let rowH = sp.rowH, header = sp.header
        var boxes = [CGRect](repeating: .zero, count: n)
        var sections: [GridSection] = []
        func ratio(_ i: Int) -> CGFloat {
            let it = items[i]
            let r = it.height > 0 ? CGFloat(it.width) / CGFloat(it.height) : 1
            return min(3, max(0.5, r))
        }
        // photos with no date at all form one "No date" group at the end
        func undated(_ i: Int) -> Bool { items[i].flags & 64 != 0 }
        func groupKey(_ i: Int) -> Int64 {
            switch sp.group {
            case .none: return 0
            case .month: return undated(i) ? -1 : monthOf(items[i].taken)
            case .day: return undated(i) ? -1 : dayOf(items[i].taken)
            }
        }
        let groupGap: CGFloat = sp.small ? 6 : 14

        if sp.kind != .justified {
            var y: CGFloat = 0
            var i = 0
            let cols = sp.kind == .list ? 1 : max(phone ? 2 : 3, Int(((W + gap) / (sp.target + gap)).rounded()))
            let size = sp.kind == .list ? 0 : (W - CGFloat(cols - 1) * gap) / CGFloat(cols)
            while i < n {
                let key = groupKey(i)
                var end = i + 1
                while end < n && groupKey(end) == key { end += 1 }
                sections.append(GridSection(start: i, end: end, y: y, x: 0, w: W, packed: false, key: key, lead: -1))
                y += header
                for k in i..<end {
                    let c = (k - i) % cols, r = (k - i) / cols
                    boxes[k] = sp.kind == .list
                        ? CGRect(x: 0, y: y + CGFloat(r) * rowH, width: W, height: rowH)
                        : CGRect(x: CGFloat(c) * (size + gap), y: y + CGFloat(r) * (size + gap), width: size, height: size)
                }
                let rowsCount = CGFloat((end - i + cols - 1) / cols)
                y += sp.kind == .list ? rowsCount * rowH : rowsCount * (size + gap) - gap
                y += sp.kind == .list ? 18 : groupGap + 8
                i = end
            }
            return GridLayout(width: W, view: view, group: sp.group, height: ceil(y), header: header, boxes: boxes, sections: sections)
        }

        // justified rows inside [x0, x0 + avail] from y; returns (new y, items placed)
        func rows(_ list: [Int], _ x0: CGFloat, _ avail: CGFloat, _ y0: CGFloat, _ maxRows: Int, _ stretchLast: Bool, _ maxScale: CGFloat = 1.9) -> (CGFloat, Int) {
            var y = y0, i = 0, made = 0
            while i < list.count && made < maxRows {
                var sum: CGFloat = 0
                var j = i
                while j < list.count {
                    sum += ratio(list[j])
                    j += 1
                    if sum * rowH + CGFloat(j - i - 1) * gap >= avail { break }
                }
                let count = j - i
                let full = sum * rowH + CGFloat(count - 1) * gap >= avail
                var h = full || stretchLast ? (avail - CGFloat(count - 1) * gap) / sum : rowH
                h = min(h, rowH * maxScale)
                var x = x0
                for k in i..<j {
                    let it = list[k]
                    let w = k == j - 1 && (full || (stretchLast && h < rowH * maxScale)) ? x0 + avail - x : ratio(it) * h
                    boxes[it] = CGRect(x: x, y: y, width: w, height: h)
                    x += w + gap
                }
                y += h + gap
                i = j
                made += 1
            }
            return (y, i)
        }

        let dayGap: CGFloat = phone ? 14 : 22
        let minHead: CGFloat = phone ? 104 : 150
        var band: (y: CGFloat, x: CGFloat)? = nil
        var y: CGFloat = 0
        func closeBand() {
            if let b = band {
                y = b.y + header + rowH + gap + groupGap
                band = nil
            }
        }
        func natural(_ from: Int, _ to: Int) -> CGFloat {
            var s: CGFloat = 0
            for k in from..<to { s += ratio(k) }
            return s * rowH + CGFloat(to - from - 1) * gap
        }

        var i = 0
        while i < n {
            let key = groupKey(i)
            var end = i + 1
            while end < n && groupKey(end) == key { end += 1 }
            let count = end - i
            let nat = sp.pack ? natural(i, end) : .infinity
            if key != -1 && nat <= W * 0.6 && !(sp.lead && count >= 5) {
                let gw = max(nat, minHead)
                if let b = band, b.x + gw > W { closeBand() }
                if band == nil { band = (y, 0) }
                let b = band!
                sections.append(GridSection(start: i, end: end, y: b.y, x: b.x, w: gw, packed: true, key: key, lead: -1))
                var x = b.x
                for k in i..<end {
                    let w = ratio(k) * rowH
                    boxes[k] = CGRect(x: x, y: b.y + header, width: w, height: rowH)
                    x += w + gap
                }
                band = (b.y, b.x + gw + dayGap)
                i = end
                continue
            }
            closeBand()
            var sec = GridSection(start: i, end: end, y: y, x: 0, w: W, packed: false, key: key, lead: -1)
            y += header
            if sp.lead && count >= 5 && W >= 300 && key != -1 {
                // the lead: the day's first favourite real photo, else its first real photo
                var lead = -1
                for k in i..<end where lead < 0 && items[k].flags & 4 != 0 && items[k].flags2 == 0 { lead = k }
                for k in i..<end where lead < 0 && items[k].flags2 == 0 && items[k].flags & 1 == 0 { lead = k }
                if lead < 0 { lead = i }
                let rest = (i..<end).filter { $0 != lead }
                sec.lead = lead
                if phone {
                    // phones: the lead runs full width above the day's justified run
                    let lh = min(W / max(ratio(lead), 0.8), rowH * 2.4)
                    boxes[lead] = CGRect(x: 0, y: y, width: W, height: lh)
                    (y, _) = rows(rest, 0, W, y + lh + gap, .max, false)
                } else {
                    let leadH0 = rowH * 2 + gap
                    var sum: CGFloat = 0
                    for k in rest { sum += ratio(k) }
                    let fill = (sum * rowH) / 2 + gap * max(0, CGFloat(rest.count) / 2 - 1)
                    let nat = max(ratio(lead), 0.75) * leadH0
                    let leadW = min(max(W - gap - fill, nat, W * 0.3), W * 0.6)
                    let sideX = leadW + gap
                    let y0 = y
                    let (ySide, placed) = rows(rest, sideX, W - sideX, y0, 2, true, 1.25)
                    boxes[lead] = CGRect(x: 0, y: y0, width: leadW, height: max(ySide - gap - y0, rowH))
                    (y, _) = rows(Array(rest[placed...]), 0, W, max(ySide, y0 + rowH + gap), .max, false)
                }
            } else {
                (y, _) = rows(Array(i..<end), 0, W, y, .max, false)
            }
            y += groupGap
            sections.append(sec)
            i = end
        }
        closeBand()
        return GridLayout(width: W, view: view, group: sp.group, height: ceil(y), header: header, boxes: boxes, sections: sections.sorted { ($0.y, $0.x) < ($1.y, $1.x) })
    }

    /// Indices whose box intersects `rect` (boxes are laid out top to bottom, bands side by side).
    public func visible(in rect: CGRect) -> [Int] {
        guard !boxes.isEmpty else { return [] }
        // first box whose bottom is below the top edge (boxes' y never decreases by more than a band)
        var lo = 0, hi = boxes.count
        while lo < hi {
            let mid = (lo + hi) / 2
            if boxes[mid].maxY < rect.minY - rowSlack { lo = mid + 1 } else { hi = mid }
        }
        var out: [Int] = []
        var k = lo
        while k < boxes.count, boxes[k].minY <= rect.maxY + rowSlack {
            if boxes[k].intersects(rect) { out.append(k) }
            k += 1
        }
        return out
    }

    /// Lead photos and packed bands put earlier items lower than later ones within one section.
    private var rowSlack: CGFloat { 600 }

    public func sectionsVisible(in rect: CGRect) -> [GridSection] {
        sections.filter { $0.y + header >= rect.minY - 200 && $0.y <= rect.maxY }
    }
}
