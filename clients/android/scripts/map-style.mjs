#!/usr/bin/env node
// Photos' Places map on Android draws the install's own basemap, the one Photos' web draws
// (apps/photos/web/src/pages/MapPage.tsx `style`): Protomaps tiles, fonts and sprites at Photos'
// `/map/`. This writes that style for MapLibre Native, light and dark, from the web's own
// @protomaps/basemaps (so both draw the same map), with `{photos}` where Photos' address goes.
// Generated: never edit the JSON. Run after the web's basemaps version or style changes:
//   (cd apps/photos/web && npm ci) && node clients/android/scripts/map-style.mjs
import { createRequire } from "node:module";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const require = createRequire(join(root, "apps/photos/web/package.json"));
const { layers, namedFlavor } = require("@protomaps/basemaps");
const out = join(root, "clients/android/app/src/main/assets/map");
mkdirSync(out, { recursive: true });

for (const [file, name] of [["style-light.json", "grayscale"], ["style-dark.json", "black"]]) {
  const flavor = namedFlavor(name);
  // as on the web: world tiles (zoom 0-7) everywhere, detailed ones (to 15) where the photos are,
  // world labels stopping at 7 so a name never prints twice
  const world = layers("world", flavor, { lang: "en" }).map((l) => (l.type === "symbol" ? { ...l, maxzoom: 7 } : l));
  const local = layers("local", flavor, { lang: "en" }).filter((l) => l.type !== "background").map((l) => ({ ...l, id: `local-${l.id}`, minzoom: 7 }));
  const style = {
    version: 8,
    glyphs: "{photos}/map/assets/fonts/{fontstack}/{range}.pbf",
    sprite: `{photos}/map/assets/sprites/${name}`,
    sources: {
      world: { type: "vector", url: "pmtiles://{photos}/map/world.pmtiles", attribution: "© OpenStreetMap · Protomaps" },
      local: { type: "vector", url: "pmtiles://{photos}/map/local.pmtiles" },
    },
    layers: [...world, ...local],
  };
  writeFileSync(join(out, file), JSON.stringify(style) + "\n");
  console.log(`clients/android/app/src/main/assets/map/${file}`);
}
