// The `map` block (packages/contracts/ui/README.md § 4.3): MapLibre GL on the install's basemap when the app
// gives one (`mapStyle`); without a basemap, a plain plate that places the pins by latitude and
// longitude, with the same pins as a list (screen readers and keyboards use that list either way).
import { useEffect, useRef } from "react";
import { str, type Json } from "@ownwing/sdk/ui";
import { color } from "../runtime/style.ts";
import { ev, isMap } from "../runtime/values.ts";
import { Frame, useRun } from "./frame.tsx";
import type { BlockProps } from "./block.tsx";
import { useApp, useEval } from "./context.tsx";
import { Icon } from "./icons.tsx";

interface Pin {
  item: Json;
  lat: number;
  lon: number;
  title: string;
  color: string;
}

export default function MapBlock({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const { mapStyle } = useApp();
  const host = useRef<HTMLDivElement>(null);
  const list = x.val(block.pins);
  const pins: Pin[] = (Array.isArray(list) ? list : []).flatMap((item, index) => {
    const sc = { ...x.scope, item, index };
    const lat = ev(block.lat, sc, x.env);
    const lon = ev(block.lon, sc, x.env);
    if (typeof lat !== "number" || typeof lon !== "number") return [];
    return [{ item, lat, lon, title: str(ev(block.title, sc, x.env)), color: color(ev(block.color, sc, x.env)) ?? "var(--accent)" }];
  });
  const center = isMap(block.center as Json) ? (block.center as { lat: number; lon: number }) : pins[0] ? { lat: pins[0].lat, lon: pins[0].lon } : { lat: 0, lon: 0 };
  const zoom = typeof block.zoom === "number" ? block.zoom : 11;
  const pinsKey = JSON.stringify(pins.map((p) => [p.lat, p.lon, p.title]));
  useEffect(() => {
    if (!mapStyle || !host.current) return;
    let map: import("maplibre-gl").Map | undefined;
    let cancelled = false;
    void Promise.all([import("maplibre-gl"), import("maplibre-gl/dist/maplibre-gl.css")]).then(([ml]) => {
      if (cancelled || !host.current) return;
      map = new ml.Map({ container: host.current, style: mapStyle, center: [center.lon, center.lat], zoom });
      for (const p of pins) {
        const el = document.createElement("button");
        el.className = "ow-pin";
        el.style.background = p.color;
        el.setAttribute("aria-label", p.title);
        el.onclick = () => void run(block.onPin, { event: { item: p.item } });
        new ml.Marker({ element: el }).setLngLat([p.lon, p.lat]).addTo(map);
      }
    });
    return () => {
      cancelled = true;
      map?.remove();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mapStyle, pinsKey, center.lat, center.lon, zoom]);
  const lats = pins.map((p) => p.lat);
  const lons = pins.map((p) => p.lon);
  const box = { n: Math.max(...lats, center.lat), s: Math.min(...lats, center.lat), w: Math.min(...lons, center.lon), e: Math.max(...lons, center.lon) };
  const spanLat = Math.max(0.01, box.n - box.s) * 1.3;
  const spanLon = Math.max(0.01, box.e - box.w) * 1.3;
  return (
    <Frame block={block} className="ow-map" style={{ minHeight: typeof block.height === "number" ? undefined : 240 }}>
      {mapStyle ? (
        <div ref={host} className="ow-map-gl" />
      ) : (
        <div className="ow-map-plate" aria-hidden>
          {pins.map((p, i) => (
            <span key={i} className="ow-pin" style={{ background: p.color, insetInlineStart: `${50 + ((p.lon - (box.w + box.e) / 2) / spanLon) * 100}%`, top: `${50 - ((p.lat - (box.n + box.s) / 2) / spanLat) * 100}%` }}><Icon name="location" size={14} /></span>
          ))}
        </div>
      )}
      <ul className="ow-map-list">
        {pins.map((p, i) => (
          <li key={i}>
            <button type="button" className="ow-link" onClick={() => void run(block.onPin, { event: { item: p.item } })}>{p.title}</button>
          </li>
        ))}
      </ul>
    </Frame>
  );
}
