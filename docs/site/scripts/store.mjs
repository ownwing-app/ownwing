// The OwnWing Store's catalog: fetched from the Store's published index into src/data/store.json
// before every dev and build. When the index can't be reached (offline, not published yet, not the
// expected shape) the committed snapshot stays as it is. Point it elsewhere with OWNWING_STORE_URL.
import { readFileSync, writeFileSync } from "node:fs";

const url = process.env.OWNWING_STORE_URL || "https://store.ownwing.app/index.json";
const file = new URL("../src/data/store.json", import.meta.url);

try {
  const res = await fetch(url, { signal: AbortSignal.timeout(10_000) });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  const index = await res.json();
  if (index?.version !== 1 || !Array.isArray(index.apps)) throw new Error("not a version 1 index");
  const next = JSON.stringify(index, null, 2) + "\n";
  // `generated` changes on every run: only a change in the apps rewrites the snapshot
  let same = false;
  try { same = JSON.stringify(JSON.parse(readFileSync(file, "utf8")).apps) === JSON.stringify(index.apps); } catch {}
  if (!same) writeFileSync(file, next);
  console.log(`store: ${index.apps.length} app${index.apps.length === 1 ? "" : "s"} from ${url}${same ? " (unchanged)" : ""}`);
} catch (e) {
  console.warn(`store: keeping the committed snapshot (${url}: ${e.message})`);
}
