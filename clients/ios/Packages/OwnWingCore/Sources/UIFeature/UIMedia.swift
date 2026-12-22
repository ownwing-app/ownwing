import SwiftUI
import Charts
import MapKit
import AVKit
import QuickLook
import OwnWingCore
import OwnWingUI
import UICore

// MARK: chart

/// `chart` (§ 4.3): Swift Charts. `data` is a list; `x`, `y`, `series` are expressions on `item`.
struct UIChartBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.colorScheme) private var scheme
    @Environment(\.layoutDirection) private var direction

    struct Point: Identifiable {
        let id: Int
        let x: JSON
        let y: Double
        let series: String
    }

    static let palette = ["accent", "blue", "orange", "green", "purple", "pink", "teal", "yellow", "indigo", "brown", "mint", "gray"]

    func points() -> [Point] {
        guard let items = ctx.prop(block, "data").list else { return [] }
        var out: [Point] = []
        for (i, item) in items.prefix(5000).enumerated() {
            let c = ctx.layered(["item": item, "index": .number(Double(i))])
            guard let y = c.eval(block["y"]).number else { continue }
            let s = block["series"] != nil ? Expr.str(c.eval(block["series"])) : ""
            // no `x`: the points go in order (a sparkline of plain numbers)
            out.append(Point(id: i, x: block["x"] != nil ? c.eval(block["x"]) : .number(Double(i)), y: y, series: s))
        }
        return out
    }

    static func date(_ j: JSON) -> Date {
        switch UIDate.parse(j) {
        case .date(let f), .local(let f): return Date(timeIntervalSince1970: Double(UIDate.fieldsToUtc(f)) / 1000)
        case .instant(let ms): return Date(timeIntervalSince1970: Double(ms) / 1000)
        case nil: return Date(timeIntervalSince1970: 0)
        }
    }

    /// A document's days are wall-clock days, held in UTC here: every use of them says so, or a phone west of
    /// Greenwich would write the day before under them.
    static let utc: Calendar = { var c = Calendar(identifier: .gregorian); c.timeZone = .gmt; return c }()

    /// The days of the axis when every point is a whole day (not a time), in order; nil otherwise.
    static func days(_ pts: [Point]) -> [Date]? {
        var out = Set<Date>()
        for p in pts {
            guard case .date? = UIDate.parse(p.x) else { return nil }
            out.insert(date(p.x))
        }
        return out.isEmpty ? nil : out.sorted()
    }

    /// At most five of them, evenly apart, the last one always there.
    static func labelled(_ days: [Date]) -> [Date] {
        let step = max(1, Int((Double(days.count) / 5).rounded(.up)))
        return stride(from: days.count - 1, through: 0, by: -step).map { days[$0] }.reversed()
    }

    var body: some View {
        let kind = ctx.text(block, "kind") ?? "line"
        if kind == "gauge" { UIGaugeBlock(block: block, ctx: ctx) } else { chart(kind) }
    }

    @ViewBuilder private func chart(_ kind: String) -> some View {
        let pts = points()
        let compact = ctx.bool(block, "compact", false)
        let xType = ctx.text(block, "xType") ?? "category"
        let height = CGFloat(ctx.number(block, "height") ?? (compact ? 40 : 220))
        let series = Array(NSOrderedSet(array: pts.map { $0.series.isEmpty ? "·" : $0.series })) as? [String] ?? []
        let categories = kind == "pie" || kind == "donut" ? (Array(NSOrderedSet(array: pts.map { Expr.str($0.x) })) as? [String] ?? []) : series
        let entries = (ctx.prop(block, "colors").list ?? []).filter { UIFill.problem($0) == nil }
        let resolver = UIFillResolver(accent: ctx.accent, scheme: scheme)
        let colors = categories.indices.map { i -> AnyShapeStyle in
            if !entries.isEmpty, let fill = UIFill.parse(entries[i % entries.count]) { return resolver.style(fill, width: 1, height: 1, rtl: direction == .rightToLeft) }
            return AnyShapeStyle(UIStyle.color(Self.palette[i % Self.palette.count], accent: ctx.accent) ?? ctx.accent)
        }
        let legend = ctx.bool(block, "legend", false) && !compact
        let inner = max(0, min(0.9, ctx.number(block, "innerRadius") ?? 0.6))
        let centerText = kind == "donut" ? ctx.text(block, "centerText") : nil
        Group {
            if kind == "donut" {
                Chart(pts) { p in
                    SectorMark(angle: .value("Value", p.y), innerRadius: .ratio(inner), angularInset: 1)
                        .cornerRadius(3)
                        .foregroundStyle(by: .value("Category", Expr.str(p.x)))
                }
                .chartForegroundStyleScale(domain: categories, range: colors)
                // clockwise from the top, counter-clockwise in right-to-left
                .scaleEffect(x: direction == .rightToLeft ? -1 : 1)
                .chartBackground { _ in
                    if let centerText, !centerText.isEmpty {
                        Text(verbatim: centerText).font(.headline).multilineTextAlignment(.center).lineLimit(2)
                            .frame(maxWidth: 120 * max(0.3, inner + 0.25))
                    }
                }
            } else if kind == "pie" {
                Chart(pts) { p in
                    SectorMark(angle: .value("Value", p.y), angularInset: 1)
                        .foregroundStyle(by: .value("Category", Expr.str(p.x)))
                }
                .chartForegroundStyleScale(domain: categories, range: colors)
            } else if xType == "date" {
                cartesian(pts, kind, categories, colors, days: Self.days(pts)) { Self.date($0.x) }
            } else if xType == "number" {
                cartesian(pts, kind, categories, colors) { $0.x.number ?? 0 }
            } else {
                cartesian(pts, kind, categories, colors) { Expr.str($0.x) }
            }
        }
        .chartLegend(legend ? .visible : .hidden)
        // compact (§ 4.12.4): no axes, gridlines, legend, labels or padding; the marks fill the block
        .uiIf(compact) { $0.chartXAxis(.hidden).chartYAxis(.hidden).chartPlotStyle { $0.padding(0) } }
        .frame(height: height)
    }

    @ViewBuilder func cartesian<X: Plottable>(_ pts: [Point], _ kind: String, _ categories: [String], _ colors: [AnyShapeStyle], days: [Date]? = nil, x: @escaping (Point) -> X) -> some View {
        let yOpts = ctx.prop(block, "yFormat").map ?? JSONMap()
        let locale = ctx.screen.env.snapshot.locale
        let stacking: MarkStackingMethod = ctx.bool(block, "stacked", false) ? .standard : .unstacked
        let lo = ctx.number(block, "yMin"), hi = ctx.number(block, "yMax")
        Chart(pts) { p in
            let s = p.series.isEmpty ? "·" : p.series
            switch kind {
            case "bar":
                if days != nil {
                    // a bar a day wide, less its gap
                    BarMark(x: .value("X", Self.date(p.x), unit: .day, calendar: Self.utc), y: .value("Value", p.y), width: .ratio(0.7), stacking: stacking)
                        .foregroundStyle(by: .value("Series", s))
                } else {
                    BarMark(x: .value("X", x(p)), y: .value("Value", p.y), stacking: stacking)
                        .foregroundStyle(by: .value("Series", s))
                }
            case "area":
                if let lo, stacking == .unstacked {
                    // from the axis' own bottom: from zero, the fill would run out of the chart under a raised `yMin`
                    AreaMark(x: .value("X", x(p)), yStart: .value("Value", lo), yEnd: .value("Value", max(lo, p.y)))
                        .foregroundStyle(by: .value("Series", s)).opacity(0.35)
                } else {
                    AreaMark(x: .value("X", x(p)), y: .value("Value", p.y), stacking: stacking)
                        .foregroundStyle(by: .value("Series", s)).opacity(0.35)
                }
                LineMark(x: .value("X", x(p)), y: .value("Value", p.y), series: .value("Series", s))
                    .foregroundStyle(by: .value("Series", s))
            default:
                LineMark(x: .value("X", x(p)), y: .value("Value", p.y), series: .value("Series", s))
                    .foregroundStyle(by: .value("Series", s))
                    .interpolationMethod(.catmullRom)
            }
        }
        .chartForegroundStyleScale(domain: categories.isEmpty ? ["·"] : categories, range: colors.isEmpty ? [AnyShapeStyle(ctx.accent)] : colors)
        .chartYAxis {
            AxisMarks { v in
                AxisGridLine()
                AxisValueLabel { if let d = v.as(Double.self) { Text(verbatim: UIFormatting.number(d, options: yOpts, locale: locale) ?? "") } }
            }
        }
        .uiIf(days != nil && !ctx.bool(block, "compact", false)) { chart in
            chart.chartXAxis {
                // under the middle of its bar, or the point itself
                AxisMarks(values: Self.labelled(days ?? []).map { kind == "bar" ? $0.addingTimeInterval(43_200) : $0 }) { v in
                    if kind != "bar" { AxisGridLine() }
                    // whole at the last day too, where it reaches under the values' column
                    AxisValueLabel(anchor: .top, collisionResolution: .disabled) {
                        if let d = v.as(Date.self) { Text(verbatim: d.formatted(Date.FormatStyle(locale: I18n.locale, timeZone: .gmt).day().month(.abbreviated))).fixedSize() }
                    }
                }
            }
        }
        .uiIf(lo != nil || hi != nil) { $0.chartYScale(domain: (lo ?? 0)...(hi ?? max(1, pts.map(\.y).max() ?? 1))) }
        // a sparkline shows the shape of the change, not its distance from zero
        .uiIf(lo == nil && hi == nil && ctx.bool(block, "compact", false) && kind != "bar") { $0.chartYScale(domain: .automatic(includesZero: false)) }
    }
}

// MARK: map

struct UIMapBlock: View {
    let block: UIBlock
    let ctx: UICtx

    struct Pin: Identifiable {
        let id: Int
        let item: JSON
        let lat: Double
        let lon: Double
        let title: String
        let color: Color
    }

    var body: some View {
        let pins: [Pin] = (ctx.prop(block, "pins").list ?? []).enumerated().compactMap { i, item in
            let c = ctx.layered(["item": item, "index": .number(Double(i))])
            guard let lat = c.eval(block["lat"]).number, let lon = c.eval(block["lon"]).number else { return nil }
            return Pin(id: i, item: item, lat: lat, lon: lon, title: c.text(block["title"]) ?? "", color: c.color(block["color"]) ?? ctx.accent)
        }
        let center = ctx.prop(block, "center")
        let zoom = ctx.number(block, "zoom") ?? 12
        let onPin = block.actions("onPin")
        let position: MapCameraPosition = {
            if let lat = center["lat"].number, let lon = center["lon"].number {
                let delta = 360 / pow(2, max(0, min(20, zoom)))
                return .region(MKCoordinateRegion(center: CLLocationCoordinate2D(latitude: lat, longitude: lon), span: MKCoordinateSpan(latitudeDelta: delta, longitudeDelta: delta)))
            }
            return .automatic
        }()
        Map(initialPosition: position) {
            ForEach(pins) { p in
                Annotation(p.title, coordinate: CLLocationCoordinate2D(latitude: p.lat, longitude: p.lon)) {
                    Button { ctx.fire(onPin, locals: ["event": .map(["item": p.item])]) } label: {
                        Image(systemName: "mappin.circle.fill").font(.title).foregroundStyle(.white, p.color)
                    }
                    .accessibilityLabel(p.title)
                }
            }
        }
        .frame(height: CGFloat(ctx.number(block, "height") ?? 240))
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
    }
}

// MARK: media

struct UIMediaBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @State private var origin: URL?
    @State private var headers: [String: String] = [:]
    @State private var preview: URL?

    var body: some View {
        let kind = ctx.text(block, "kind") ?? "image"
        let url = UIImageBlock.resolve(ctx.text(block, "src"), origin: origin)
        let same = url.flatMap { u in origin.map { $0.host == u.host } } ?? false
        Group {
            switch kind {
            case "video", "audio":
                if let url {
                    let asset = AVURLAsset(url: url, options: same ? ["AVURLAssetHTTPHeaderFieldsKey": headers] : nil)
                    VideoPlayer(player: AVPlayer(playerItem: AVPlayerItem(asset: asset)))
                        .frame(height: kind == "audio" ? 64 : 240)
                        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                }
            case "file":
                Button { Task { preview = await download(url) } } label: {
                    Label(ctx.text(block, "title") ?? t("ios.ui.open_file", "Open file"), systemImage: "doc")
                }
                .quickLookPreview($preview)
            default:
                RemoteImage(url, headers: same ? headers : [:], maxPixel: 1600, contentMode: .fit, placeholder: Color(.tertiarySystemFill))
                    .accessibilityLabel(ctx.text(block, "alt") ?? "")
            }
        }
        .task {
            origin = await ctx.screen.context.transport.origin()
            headers = await ctx.screen.context.transport.imageHeaders()
        }
    }

    func download(_ url: URL?) async -> URL? {
        guard let url, let origin, url.host == origin.host else { return url }
        var req = URLRequest(url: url)
        for (k, v) in headers { req.setValue(v, forHTTPHeaderField: k) }
        guard let (data, _) = try? await URLSession.shared.data(for: req) else { return nil }
        let f = FileManager.default.temporaryDirectory.appendingPathComponent(url.lastPathComponent.isEmpty ? "file" : url.lastPathComponent)
        try? data.write(to: f)
        return f
    }
}


// MARK: gauge (§ 4.12.4)

/// `chart` of `kind: "gauge"`: one value on an arc of 180° (half, open at the bottom), 270° (open at the bottom) or 360° (a ring
/// starting at the top), a track in `surface2`, round caps, the fill in `color`.
struct UIGaugeBlock: View {
    let block: UIBlock
    let ctx: UICtx
    @Environment(\.colorScheme) private var scheme
    @Environment(\.layoutDirection) private var direction

    /// An arc from `start` sweeping `sweep` degrees clockwise on screen (0° is 3 o'clock, angles grow clockwise).
    struct Arc: Shape {
        var start: Double
        var sweep: Double
        /// how far the stroke's middle sits inside the frame: half the line width
        var inset: CGFloat = 0
        func path(in rect: CGRect) -> Path {
            var p = Path()
            let r = min(rect.width, rect.height) / 2 - inset
            // SwiftUI's `clockwise` is the y-up sense: false draws clockwise on screen
            p.addArc(center: CGPoint(x: rect.midX, y: rect.midY), radius: r, startAngle: .degrees(start), endAngle: .degrees(start + sweep), clockwise: false)
            return p
        }
    }

    var body: some View {
        let min = ctx.number(block, "min") ?? 0, max = ctx.number(block, "max") ?? 1
        let raw = ctx.number(block, "value") ?? min
        let span = Swift.max(max - min, .leastNonzeroMagnitude)
        let fraction = Swift.min(1, Swift.max(0, (raw - min) / span))
        let arc = [180.0, 270, 360].contains(ctx.number(block, "arc") ?? 180) ? (ctx.number(block, "arc") ?? 180) : 180
        let diameter = CGFloat(ctx.number(block, "height") ?? 160)
        let lineWidth = CGFloat(ctx.number(block, "lineWidth") ?? Double(diameter) * 0.12)
        let start = 270 - arc / 2
        let locale = ctx.screen.env.snapshot.locale
        let valueText = ctx.text(block, "centerText") ?? UIFormatting.number(Swift.min(Swift.max(raw, min), max), options: ctx.prop(block, "yFormat").map ?? JSONMap(), locale: locale) ?? ""
        let label = ctx.text(block, "label")
        let resolver = UIFillResolver(accent: ctx.accent, scheme: scheme)
        let fillValue = block["color"] != nil ? ctx.fill(block["color"]) : nil
        let style = resolver.style(fillValue ?? .color("accent"), width: Double(diameter), height: Double(diameter), rtl: direction == .rightToLeft)
        let stroke = StrokeStyle(lineWidth: lineWidth, lineCap: .round)
        // the frame is the arc's bounding box: half the diameter and the cap for 180°, about 0.85 of it for 270°, all of it for a ring
        let box: CGFloat = arc == 180 ? diameter / 2 + lineWidth / 2 : (arc == 270 ? diameter * 0.854 + lineWidth / 2 : diameter)
        let valueFont = Font.system(size: diameter * 0.2, weight: .semibold)
        VStack(spacing: 4) {
            ZStack {
                ZStack {
                    Arc(start: start, sweep: arc, inset: lineWidth / 2).stroke(Color(.tertiarySystemFill), style: stroke)
                    Arc(start: start, sweep: arc, inset: lineWidth / 2).trim(from: 0, to: fraction).stroke(style, style: stroke)
                }
                .frame(width: diameter, height: diameter)
                .scaleEffect(x: direction == .rightToLeft ? -1 : 1)
                .frame(width: diameter, height: box, alignment: .top)
                VStack(spacing: 2) {
                    Text(verbatim: valueText).font(valueFont).monospacedDigit().lineLimit(1).minimumScaleFactor(0.5)
                    if let label, arc != 180 { Text(verbatim: label).font(.footnote).foregroundStyle(.secondary).lineLimit(1) }
                }
                .padding(.horizontal, lineWidth + 4)
                .frame(width: diameter, height: box, alignment: arc == 180 ? .bottom : .center)
            }
            .frame(width: diameter, height: box)
            // a half gauge's label goes under its baseline
            if let label, arc == 180 { Text(verbatim: label).font(.footnote).foregroundStyle(.secondary).lineLimit(1) }
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ctx.prop(block, "a11y")["label"].string ?? label ?? "")
        .accessibilityValue(valueText)
    }
}
