import SwiftUI
import MapKit
import OwnWingCore
import OwnWingUI
import PhotosCore

/// Places (pages/MapPage.tsx): every located photo on a map, gathered into photo pins with a
/// count; a tap zooms in, or opens the area's photos once the pin is small enough.
struct PlacesScreen: View {
    @Environment(PhotosModel.self) private var model
    @Environment(\.photos) private var style
    @State private var points: Loadable<[MapPoint]> = .idle
    @State private var position: MapCameraPosition = PlacesScreen.remembered ?? .automatic
    @State private var region: MKCoordinateRegion?
    @State private var clusters: [MapCluster] = []
    @State private var area: Area?
    /// the map has been framed on the photos (before that its camera is MapKit's default)
    @State private var framed = PlacesScreen.remembered != nil
    /// the camera the owner left the map at (the web keeps it in sessionStorage)
    @MainActor static var remembered: MapCameraPosition?

    struct Area: Identifiable, Hashable {
        let s: Double, n: Double, w: Double, e: Double
        let count: Int
        var id: String { "\(s),\(n),\(w),\(e)" }
    }

    var body: some View {
        // Pins get everything they draw passed in: MapKit hosts annotation views outside the
        // SwiftUI environment, so they must never read @Environment objects (that crashed).
        let headers = model.headers
        let accent = style.accent
        ZStack(alignment: .top) {
            Map(position: $position) {
                ForEach(clusters) { c in
                    Annotation("", coordinate: CLLocationCoordinate2D(latitude: c.lat, longitude: c.lon), anchor: .bottom) {
                        Button { tap(c) } label: {
                            Pin(url: model.thumb(c.cover.key, .small), headers: headers, count: c.count, accent: accent)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .mapStyle(.standard(pointsOfInterest: .excludingAll))
            .mapControls { MapCompass(); MapScaleView() }
            .onMapCameraChange(frequency: .onEnd) { ctx in
                guard framed else { return }
                region = ctx.region
                PlacesScreen.remembered = .region(ctx.region)
            }
            .ignoresSafeArea(edges: .bottom)

            if let n = points.value?.count {
                Text(n == 0 ? t("ios.photos.no_photos_with_place", "No photos with a place yet") : t("ios.photos.photos_with_place", "{photos} with a place", ["photos": PhotosFormat.count(n, "photo")]))
                    .typeface(.chip)
                    .foregroundStyle(Brand.ink)
                    .padding(.horizontal, 14).frame(height: 36)
                    .background(Brand.surface, in: Capsule())
                    .overlay(Capsule().strokeBorder(Brand.line, lineWidth: 1))
                    .padding(.top, 8)
            } else if let e = points.error {
                ErrorBanner(e) { Task { await load() } }.padding(16)
            } else {
                ProgressView().padding(.top, 20)
            }
        }
        .navigationTitle(t("ios.photos.places", "Places"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await load() }
        // re-cluster off the main thread once the map settles (and when the points arrive)
        .task(id: ClusterKey(region: region, count: points.value?.count ?? -1)) { await recluster() }
        .sheet(item: $area) { a in
            PhotosStack {
                PhotoListScreen(query: .bbox(s: a.s, n: a.n, w: a.w, e: a.e), title: t("ios.photos.this_area", "This area")) {
                    PageHead(t("ios.photos.this_area", "This area"), note: PhotosFormat.count(a.count, "photo"))
                }
                .toolbar { ToolbarItem(placement: .topBarTrailing) { Button(t("ios.photos.done", "Done")) { area = nil } } }
            }
            .environment(model)
            .photosActions()
            .photosViewerHost()
            .presentationDetents([.medium, .large])
            .presentationBackground(Palette.bg)
        }
    }

    struct ClusterKey: Equatable {
        let lat: Double, lon: Double, dLat: Double, dLon: Double, count: Int
        init(region: MKCoordinateRegion?, count: Int) {
            lat = region?.center.latitude ?? 0; lon = region?.center.longitude ?? 0
            dLat = region?.span.latitudeDelta ?? 170; dLon = region?.span.longitudeDelta ?? 360
            self.count = count
        }
    }

    func load() async {
        if points.value == nil { points.start() }
        do {
            let pts = try await model.api.mapPoints()
            points.finish(pts)
            // first visit: frame every located photo (not wherever the map would start)
            if !framed {
                if let fit = PlacesScreen.fit(pts) {
                    position = .region(fit)
                    region = fit
                }
                framed = true
            }
        } catch { points.fail(error) }
    }

    /// The smallest region holding every point, with a margin.
    static func fit(_ pts: [MapPoint]) -> MKCoordinateRegion? {
        guard let first = pts.first else { return nil }
        var s = first.lat, n = first.lat, w = first.lon, e = first.lon
        for p in pts { s = min(s, p.lat); n = max(n, p.lat); w = min(w, p.lon); e = max(e, p.lon) }
        let span = MKCoordinateSpan(latitudeDelta: min(170, max(0.02, (n - s) * 1.3)), longitudeDelta: min(360, max(0.02, (e - w) * 1.3)))
        return MKCoordinateRegion(center: CLLocationCoordinate2D(latitude: (s + n) / 2, longitude: (w + e) / 2), span: span)
    }

    func recluster() async {
        guard let pts = points.value else { return }
        let k = ClusterKey(region: region, count: pts.count)
        let result = await Task.detached(priority: .userInitiated) {
            MapCluster.compute(pts, centerLat: k.lat, centerLon: k.lon, spanLat: k.dLat, spanLon: k.dLon)
        }.value
        if !Task.isCancelled { clusters = result }
    }

    func tap(_ c: MapCluster) {
        let latSpan = c.n - c.s, lonSpan = c.e - c.w
        // small enough (or one place): show the photos; otherwise zoom to the pin's photos
        if c.count == 1 || (latSpan < 0.02 && lonSpan < 0.02) || (region.map { $0.span.latitudeDelta < 0.05 } ?? false) {
            let pad = 0.0005
            area = Area(s: c.s - pad, n: c.n + pad, w: c.w - pad, e: c.e + pad, count: c.count)
        } else {
            withAnimation(style.spring) {
                position = .region(MKCoordinateRegion(
                    center: CLLocationCoordinate2D(latitude: (c.s + c.n) / 2, longitude: (c.w + c.e) / 2),
                    span: MKCoordinateSpan(latitudeDelta: max(latSpan * 1.4, 0.01), longitudeDelta: max(lonSpan * 1.4, 0.01))))
            }
        }
    }

    /// A photo pin with its count. No environment reads (see above).
    struct Pin: View {
        let url: URL?
        let headers: [String: String]
        let count: Int
        let accent: PhotosAccent
        var body: some View {
            RemoteImage(url, headers: headers, maxPixel: 120, placeholder: Brand.well)
                .frame(width: 52, height: 52)
                .clipShape(RoundedRectangle(cornerRadius: Metrics.photoRadius))
                .padding(3)
                .background(.white, in: RoundedRectangle(cornerRadius: 13))
                .overlay(RoundedRectangle(cornerRadius: 13).strokeBorder(Brand.night, lineWidth: 2))
                .overlay(alignment: .topTrailing) {
                    if count > 1 {
                        Text(count >= 1000 ? "\(count / 1000)k" : PhotosFormat.number(count))
                            .font(.custom(Typeface.name, fixedSize: 12)).monospacedDigit()
                            .padding(.horizontal, 6).frame(minWidth: 22, minHeight: 22)
                            .foregroundStyle(accent.room.on)
                            .background(accent.room.paint, in: Capsule())
                            .offset(x: 8, y: -8)
                    }
                }
                .accessibilityLabel(PhotosFormat.count(count, "photo"))
        }
    }
}
