// Places: every photo with a location on a self-hosted map (Protomaps tiles on the NAS; viewing the
// map sends nothing to the internet). The base map is grey so the photos are the only colour; pins
// are the photos themselves, clustered with a count. Tapping one slides the photos taken there up
// in a sheet over the map; a tap on the map above it, the close button or Escape lowers it again.
import { useCallback, useEffect, useRef, useState } from "react";
import * as maplibregl from "maplibre-gl";
import type { LayerSpecification, GeoJSONSource, MapSourceDataEvent } from "maplibre-gl";

type Pt = { coordinates: number[] };
import "maplibre-gl/dist/maplibre-gl.css";
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url";

maplibregl.setWorkerUrl(workerUrl);
import { Protocol } from "pmtiles";
import { layers, namedFlavor } from "@protomaps/basemaps";
import { api, thumbUrl } from "../api";
import { navigate } from "../router";
import { useStuck } from "../shell";
import { num } from "../format";
import { t, tr } from "../i18n";
import { X } from "../icons";
import { gsap, reduced } from "../motion";
import { PhotoList } from "./PhotoList";

export interface Area { s: string; n: string; w: string; e: string; title: string; key: string }

type Point = [number, number, number, string, number]; // id, lat, lon, thumb key, taken

let protocolAdded = false;
const VIEW_KEY = "photos-map-view";

function style(dark: boolean): maplibregl.StyleSpecification {
  const flavor = namedFlavor(dark ? "black" : "grayscale");
  // map labels come in the languages the basemap carries; the page's language when it is one of them
  const lang = tr().lang.startsWith("fr") ? "fr" : tr().lang.startsWith("ar") ? "ar" : "en";
  // world tiles (zoom 0-7) everywhere, detailed tiles (to 15) where the photos are; world labels stop
  // at 7 so the two never print the same name twice
  const world = layers("world", flavor, { lang }).map((l) => (l.type === "symbol" ? { ...l, maxzoom: 7 } : l) as LayerSpecification);
  const local = layers("local", flavor, { lang }).filter((l) => l.type !== "background").map((l) => ({ ...l, id: `local-${l.id}`, minzoom: 7 }) as LayerSpecification);
  return {
    version: 8,
    glyphs: `${location.origin}/map/assets/fonts/{fontstack}/{range}.pbf`,
    sprite: `${location.origin}/map/assets/sprites/${dark ? "black" : "grayscale"}`,
    sources: {
      world: { type: "vector", url: `pmtiles://${location.origin}/map/world.pmtiles`, attribution: "© OpenStreetMap · Protomaps" },
      local: { type: "vector", url: `pmtiles://${location.origin}/map/local.pmtiles` },
    },
    layers: [...world, ...local],
  };
}

export default function MapPage({ area }: { area: Area | null }) {
  const host = useRef<HTMLDivElement>(null);
  const shell = useRef<HTMLDivElement>(null);
  const [count, setCount] = useState<number | null>(null);

  useEffect(() => {
    if (!protocolAdded) {
      const p = new Protocol();
      maplibregl.addProtocol("pmtiles", p.tile);
      protocolAdded = true;
    }
    const dark = document.documentElement.dataset.theme === "dark" || (!document.documentElement.dataset.theme && matchMedia("(prefers-color-scheme: dark)").matches);
    let saved: { c: [number, number]; z: number } | null = null;
    try {
      saved = JSON.parse(sessionStorage.getItem(VIEW_KEY) ?? "null");
    } catch {
      /* ignore */
    }
    const map = new maplibregl.Map({
      container: host.current!,
      style: style(dark),
      center: saved?.c ?? [-73.58, 45.5],
      zoom: saved?.z ?? 2,
      attributionControl: { compact: true },
      dragRotate: false,
      pitchWithRotate: false,
    });
    map.touchZoomRotate.disableRotation();
    map.addControl(new maplibregl.NavigationControl({ showCompass: false }), "bottom-right");
    const markers = new Map<string, maplibregl.Marker>();
    let points: Point[] = [];
    const keyOf = new Map<number, string>();

    map.on("load", async () => {
      points = await api.get<Point[]>("/api/map");
      setCount(points.length);
      points.forEach((p) => keyOf.set(p[0], p[3]));
      map.addSource("photos", {
        type: "geojson",
        data: { type: "FeatureCollection", features: points.map((p) => ({ type: "Feature", properties: { id: p[0], t: p[4] }, geometry: { type: "Point", coordinates: [p[2], p[1]] } })) },
        cluster: true,
        clusterRadius: 56,
        clusterMaxZoom: 17,
        clusterProperties: { top: ["max", ["get", "t"]], topid: ["max", ["get", "id"]] },
      });
      // an invisible layer so the source is rendered and queryable
      map.addLayer({ id: "photos-hit", type: "circle", source: "photos", paint: { "circle-radius": 1, "circle-opacity": 0 } });
      if (!saved && points.length) {
        const b = new maplibregl.LngLatBounds();
        points.forEach((p) => b.extend([p[2], p[1]]));
        map.fitBounds(b, { padding: 60, maxZoom: 11, duration: 0 });
      }
      refresh();
    });

    const open = (lngs: number[], lats: number[], n: number) => {
      const pad = 0.0005;
      const s = Math.min(...lats) - pad, nn = Math.max(...lats) + pad, w = Math.min(...lngs) - pad, e = Math.max(...lngs) + pad;
      const title = t("photos.map.photos_here", "{count, plural, one {# photo here} other {# photos here}}", { count: n });
      // remembered in the entry, so closing the sheet steps back to the map instead of adding a page
      navigate(`/places/area?s=${s}&n=${nn}&w=${w}&e=${e}&title=${encodeURIComponent(title)}`, { state: { placeSheet: true } });
    };

    const refresh = () => {
      if (!map.getSource("photos")) return;
      const seen = new Set<string>();
      const feats = map.querySourceFeatures("photos");
      for (const f of feats) {
        const props = f.properties as Record<string, number>;
        const cluster = !!props.cluster;
        const key = cluster ? `c${props.cluster_id}` : `p${props.id}`;
        if (seen.has(key)) continue;
        seen.add(key);
        if (markers.has(key)) continue;
        const coords = (f.geometry as unknown as Pt).coordinates as [number, number];
        // MapLibre places the marker with a transform on this element, so the hover lift and the
        // photo live on an inner face: scaling the marker itself would scale its position too
        const el = document.createElement("button");
        el.className = "map-pin";
        const face = document.createElement("span");
        face.className = "pin-face";
        const thumb = keyOf.get(cluster ? props.topid : props.id);
        if (thumb) face.style.backgroundImage = `url(${thumbUrl(thumb, "s")})`;
        el.appendChild(face);
        if (cluster) {
          const b = document.createElement("span");
          b.className = "pin-count";
          b.textContent = num.format(props.point_count);
          face.appendChild(b);
        }
        el.setAttribute("aria-label", cluster ? t("photos.map.pin_photos", "{count, plural, one {# photo} other {# photos}}", { count: props.point_count }) : t("photos.map.pin_photo", "A photo"));
        el.addEventListener("click", async (ev) => {
          ev.stopPropagation();
          if (cluster) {
            const src = map.getSource("photos") as GeoJSONSource;
            const leaves = await src.getClusterLeaves(props.cluster_id, 10000, 0);
            const lngs = leaves.map((l) => (l.geometry as unknown as Pt).coordinates[0]);
            const lats = leaves.map((l) => (l.geometry as unknown as Pt).coordinates[1]);
            const zoom = await src.getClusterExpansionZoom(props.cluster_id);
            if (zoom <= 15 && map.getZoom() < zoom) map.easeTo({ center: coords, zoom });
            else open(lngs, lats, leaves.length);
          } else open([coords[0]], [coords[1]], 1);
        });
        markers.set(key, new maplibregl.Marker({ element: el }).setLngLat(coords).addTo(map));
      }
      markers.forEach((m, k) => {
        if (!seen.has(k)) {
          m.remove();
          markers.delete(k);
        }
      });
    };
    map.on("moveend", () => {
      refresh();
      const c = map.getCenter();
      sessionStorage.setItem(VIEW_KEY, JSON.stringify({ c: [c.lng, c.lat], z: map.getZoom() }));
    });
    map.on("sourcedata", (e: MapSourceDataEvent) => {
      if (e.sourceId === "photos" && e.isSourceLoaded) refresh();
    });
    return () => map.remove();
  }, []);

  return (
    <div className={`places${area ? " has-sheet" : ""}`} ref={shell}>
      <div className="map-page">
        <div className="map-host" ref={host} />
        {count !== null && <div className="map-count">{t("photos.map.count", "{count, plural, one {# photo with a place} other {# photos with a place}}", { count })}</div>}
        {area && <MapScrim />}
      </div>
      {area && <PlaceSheet key={area.key} area={area} />}
    </div>
  );
}

const closeSheet = () => {
  if ((history.state as { placeSheet?: boolean } | null)?.placeSheet) history.back();
  else navigate("/places", { replace: true });
};
// the sheet registers how it leaves, so the scrim and Escape share its animation
let leave: (() => void) | null = null;

/** The map behind the sheet: dimmed, and a tap anywhere on it lowers the sheet. */
function MapScrim() {
  return <button type="button" className="map-scrim" aria-label={t("photos.map.back", "Back to the map")} onClick={() => leave?.()} />;
}

/** The photos of one place, in a sheet that rises from the bottom over the map. */
function PlaceSheet({ area }: { area: Area }) {
  const ref = useRef<HTMLDivElement>(null);
  const head = useStuck<HTMLDivElement>();
  const going = useRef(false);
  const close = useCallback(() => {
    if (going.current) return;
    going.current = true;
    const el = ref.current;
    if (!el || reduced()) return closeSheet();
    gsap.to(el, { y: innerHeight, duration: 0.34, ease: "power2.in", onComplete: closeSheet });
    gsap.to(".map-scrim", { opacity: 0, duration: 0.3 });
  }, []);
  useEffect(() => {
    leave = close;
    const on = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector(".viewer, .sheet, .menu-pop, .confirm")) return;
      close();
    };
    window.addEventListener("keydown", on);
    return () => {
      window.removeEventListener("keydown", on);
      if (leave === close) leave = null;
    };
  }, [close]);
  return (
    // the grid places its tiles from where it sits on the page; while the sheet slides up it sits lower,
    // so it measures again once the sheet has arrived
    <section className="place-sheet" ref={ref} aria-label={area.title} onAnimationEnd={() => window.dispatchEvent(new Event("resize"))}>
      <span className="ps-grab" aria-hidden />
      <PhotoList
        query={`view=bbox&s=${area.s}&n=${area.n}&w=${area.w}&e=${area.e}`}
        head={
          <>
            <div className="ps-head" ref={head}>
              <h1 dir="auto">{area.title}</h1>
              <button type="button" className="icon-btn ps-close" onClick={close} aria-label={t("photos.map.close", "Close and go back to the map")} title={t("photos.map.back_esc", "Back to the map (Esc)")}><X size={20} /></button>
            </div>
            <p className="ps-note">{t("photos.map.note", "Taken within this spot on the map.")}</p>
          </>
        }
      />
    </section>
  );
}
