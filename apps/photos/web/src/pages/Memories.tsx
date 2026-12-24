// Memories: the library told back as stories. A featured memory slowly drifts through its photos;
// below it, shelves by kind (on this day, trips, moments, people, seasons, years). Each memory opens
// its photos (a date range, a search, or a person).
import { useEffect, useRef, useState, type CSSProperties } from "react";
import { ArrowRight, CaretLeft, CaretRight } from "../icons";
import { api, thumbUrl } from "../api";
import { link } from "../router";
import { t, tr } from "../i18n";
import { RiseText, useEnter } from "../motion";
import { Empty, PageHead } from "../shell";
import { CardsSkeleton } from "../skeleton";

export interface MemoryCover { key: string; color: number; id: number }
export interface MemoryItem {
  kind: "on_this_day" | "trip" | "season" | "year" | "theme" | "person";
  id: string;
  title: string | null;
  count: number;
  from?: number;
  to?: number;
  covers?: MemoryCover[];
  place?: string | null;
  years_ago?: number;
  days?: number;
  country?: string | null;
  places?: number;
  query?: string;
  person?: number;
  face?: number;
}
export interface MemoryShelf { id: string; title: string; memories: MemoryItem[] }
export interface MemoryFeed { featured: MemoryItem | null; shelves: MemoryShelf[] }

let feedCache: MemoryFeed | null = null;
export function useMemoryFeed() {
  const [feed, setFeed] = useState<MemoryFeed | null>(feedCache);
  useEffect(() => {
    const load = () => api.get<MemoryFeed>("/api/memories/feed").then((f) => { feedCache = f; setFeed(f); }).catch(() => {});
    load();
    window.addEventListener("photos:changed", load);
    return () => window.removeEventListener("photos:changed", load);
  }, []);
  return feed;
}

const fmt = (o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(tr().lang, { ...o, timeZone: "UTC" });
const yearOf = (ts: number) => new Date(ts * 1000).getUTCFullYear();
/** A year as digits without grouping ("2024"), in the page's numerals. */
const year = (y: number) => tr().number(y, { useGrouping: false });

/** The title of a memory in the page's language: the server names the kinds in English. */
export function memoryTitle(m: MemoryItem): string {
  if (m.kind === "on_this_day" && m.years_ago) return t("photos.memories.years_ago", "{count, plural, one {A year ago today} other {# years ago today}}", { count: m.years_ago });
  const season = /^season-(\d+)-(\d)$/.exec(m.id);
  if (m.kind === "season" && season) {
    const y = Number(season[1]);
    if (season[2] === "0") return t("photos.memories.winter", "Winter {from}–{to}", { from: year(y - 1), to: tr().number(y % 100, { minimumIntegerDigits: 2 }) });
    return t("photos.memories.season", "{season, select, spring {Spring {year}} summer {Summer {year}} other {Autumn {year}}}", { season: ["", "spring", "summer", "autumn"][Number(season[2])], year: year(y) });
  }
  if (m.kind === "theme") {
    const theme: Record<string, string> = {
      "theme-sunsets": t("photos.memories.theme_sunsets", "Sunsets"),
      "theme-snow": t("photos.memories.theme_snow", "Snow days"),
      "theme-sea": t("photos.memories.theme_sea", "By the sea"),
      "theme-food": t("photos.memories.theme_food", "Good food"),
      "theme-night": t("photos.memories.theme_night", "City lights"),
      "theme-celebrations": t("photos.memories.theme_celebrations", "Celebrations"),
      "theme-mountains": t("photos.memories.theme_mountains", "Mountains"),
      "theme-pets": t("photos.memories.theme_pets", "Pets"),
      "theme-flowers": t("photos.memories.theme_flowers", "Flowers"),
    };
    if (theme[m.id]) return theme[m.id];
  }
  return m.title ?? "";
}

/** A shelf's title; the server names the shelves in English. */
export function shelfTitle(s: MemoryShelf): string {
  switch (s.id) {
    case "on_this_day": return t("photos.memories.shelf_on_this_day", "On this day");
    case "trips": return t("photos.memories.shelf_trips", "Trips");
    case "moments": return t("photos.memories.shelf_moments", "Moments");
    case "people": return t("photos.memories.shelf_people", "People");
    case "seasons": return t("photos.memories.shelf_seasons", "Seasons");
    case "years": return t("photos.memories.shelf_years", "Years");
    default: return s.title;
  }
}

const photos = (n: number) => t("photos.memories.photos", "{count, plural, one {# photo} other {# photos}}", { count: n });

/** "June 2024", "June – July 2024" or "December 2024 – January 2025" ("Jun – Jul 2024" when short). */
function months(from: number, to: number, short = false) {
  const a = new Date(from * 1000), b = new Date((to - 1) * 1000);
  const m = fmt({ month: short ? "short" : "long" });
  const my = fmt({ month: short ? "short" : "long", year: "numeric" });
  const range = (x: string, y: string) => t("photos.memories.range", "{from} – {to}", { from: x, to: y });
  if (a.getUTCFullYear() === b.getUTCFullYear() && a.getUTCMonth() === b.getUTCMonth()) return my.format(a);
  if (a.getUTCFullYear() === b.getUTCFullYear()) return range(m.format(a), my.format(b));
  return range(my.format(a), my.format(b));
}

/** The line under a memory's title; `short` for cards (the memory's own page gets the full line). */
export function memoryNote(m: MemoryItem, short = false): string {
  switch (m.kind) {
    case "on_this_day": {
      const y = year(yearOf((m.from ?? 0) + 86400));
      if (short && m.place) return t("photos.memories.note_day_place_short", "{place}, {year}", { place: m.place, year: y });
      if (m.place) return t("photos.memories.note_day_place", "{place}, {year} · {count, plural, one {# photo} other {# photos}}", { place: m.place, year: y, count: m.count });
      return t("photos.memories.note_day", "{year} · {count, plural, one {# photo} other {# photos}}", { year: y, count: m.count });
    }
    case "trip":
      return short
        ? t("photos.memories.note_trip_short", "{range} · {days, plural, one {# day} other {# days}}", { range: months(m.from!, m.to!, true), days: m.days ?? 0 })
        : t("photos.memories.note_trip", "{range} · {days, plural, one {# day} other {# days}} · {count, plural, one {# photo} other {# photos}}", { range: months(m.from!, m.to!), days: m.days ?? 0, count: m.count });
    case "year":
      return m.places
        ? t("photos.memories.note_year_places", "{count, plural, one {# photo} other {# photos}} · {places, plural, one {# place} other {# places}}", { count: m.count, places: m.places })
        : photos(m.count);
    default:
      return photos(m.count);
  }
}

export function memoryLink(m: MemoryItem): string {
  if (m.kind === "theme") return `/search?q=${encodeURIComponent(m.query ?? m.title ?? "")}&sort=date`;
  if (m.kind === "person") return `/people/${m.person}`;
  return `/memories/${m.id}?from=${m.from}&to=${m.to}&title=${encodeURIComponent(memoryTitle(m))}&note=${encodeURIComponent(memoryNote(m))}`;
}

const rgb = (c: number) => `rgb(${(c >> 16) & 255} ${(c >> 8) & 255} ${c & 255})`;

/** The photos of a memory, stacked; CSS fades through them (on hover for cards, always for the hero). */
function Layers({ covers, size }: { covers: MemoryCover[]; size: "l" | "p" }) {
  const list = covers.length ? covers : [];
  return (
    <span className="mem-layers" style={{ backgroundColor: list[0] ? rgb(list[0].color) : undefined }}>
      {list.slice(0, 4).map((c, i) => (
        <img key={c.key + i} className="mem-layer" src={thumbUrl(c.key, size)} alt="" loading={size === "p" || i === 0 ? "eager" : "lazy"} decoding="async"
          style={{ "--i": i } as CSSProperties} />
      ))}
    </span>
  );
}

export function MemoryCard({ m, wide }: { m: MemoryItem; wide?: boolean }) {
  const href = memoryLink(m);
  if (m.kind === "person") {
    return (
      <a data-enter className="mem-person" href={href} onClick={(e) => link(e, href)}>
        <span className="mem-face">{m.face && <img src={`/api/face/${m.face}`} alt="" loading="lazy" />}</span>
        <span className={`mem-person-name${m.title ? "" : " unnamed"}`} dir="auto">{m.title ?? t("photos.memories.add_name", "Add a name")}</span>
        <span className="mem-person-count figures">{photos(m.count)}</span>
      </a>
    );
  }
  return (
    <a data-enter className={`mem-card kind-${m.kind}${wide ? " wide" : ""}${(m.covers?.length ?? 0) > 1 ? " cycles" : ""}`} href={href} onClick={(e) => link(e, href)}>
      <Layers covers={m.covers ?? []} size="l" />
      <span className="mem-text">
        <span className="mem-title" dir="auto">{memoryTitle(m)}</span>
        <span className="mem-note figures" dir="auto">{memoryNote(m, true)}</span>
      </span>
    </a>
  );
}

/** The featured memory: its story on the left, three of its photos on the right. */
function Hero({ m }: { m: MemoryItem }) {
  const href = memoryLink(m);
  const covers = (m.covers ?? []).slice(0, 3);
  return (
    <a className="mem-feature" href={href} onClick={(e) => link(e, href)} aria-label={t("photos.memories.feature_label", "{title}, {note}", { title: memoryTitle(m), note: memoryNote(m) })}>
      <span className="mem-feature-text">
        <RiseText as="span" className="mem-feature-title" text={memoryTitle(m)} />
        <span className="mem-feature-note figures" dir="auto">{memoryNote(m)}</span>
        <span className="mem-feature-meta">{t("photos.memories.picked", "{kind, select, on_this_day {On this day · picked for today} trip {Trip · picked for today} season {Season · picked for today} year {Year · picked for today} theme {Moment · picked for today} other {Person · picked for today}}", { kind: m.kind })}</span>
        <span className="btn primary mem-feature-go">{t("photos.memories.open", "Open memory")} <ArrowRight size={16} weight="bold" style={tr().dir === "rtl" ? { transform: "scaleX(-1)" } : undefined} /></span>
      </span>
      <span className={`mem-mosaic n${covers.length}`}>
        {covers.map((c, i) => (
          <span key={c.key + i} className="mem-mosaic-cell" style={{ backgroundColor: rgb(c.color) }}>
            <img src={thumbUrl(c.key, i === 0 ? "p" : "l")} alt="" decoding="async" />
          </span>
        ))}
      </span>
    </a>
  );
}

/** A titled row of memories that scrolls sideways (arrow buttons on wide screens). */
export function Shelf({ shelf, compact }: { shelf: MemoryShelf; compact?: boolean }) {
  const row = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ start: true, end: false });
  useEffect(() => {
    const el = row.current!;
    // in a right-to-left page scrollLeft counts down from 0
    const on = () => setEdges({ start: Math.abs(el.scrollLeft) < 8, end: Math.abs(el.scrollLeft) + el.clientWidth > el.scrollWidth - 8 });
    on();
    el.addEventListener("scroll", on, { passive: true });
    const ro = new ResizeObserver(on);
    ro.observe(el);
    return () => {
      el.removeEventListener("scroll", on);
      ro.disconnect();
    };
  }, [shelf.memories.length]);
  const flip = tr().dir === "rtl" ? { transform: "scaleX(-1)" } : undefined;
  const page = (dir: 1 | -1) => row.current?.scrollBy({ left: dir * (tr().dir === "rtl" ? -1 : 1) * row.current.clientWidth * 0.85, behavior: "smooth" });
  return (
    <section className={`mem-shelf${compact ? " compact" : ""}`} aria-label={shelfTitle(shelf)}>
      <div className="mem-shelf-head">
        <h2>{shelfTitle(shelf)}</h2>
        <span className="mem-shelf-count figures">{shelf.memories.length}</span>
        <div className="mem-shelf-nav">
          <button type="button" className="icon-btn" onClick={() => page(-1)} disabled={edges.start} aria-label={t("photos.memories.earlier", "Earlier in {title}", { title: shelfTitle(shelf) })}><CaretLeft size={18} style={flip} /></button>
          <button type="button" className="icon-btn" onClick={() => page(1)} disabled={edges.end} aria-label={t("photos.memories.more", "More in {title}", { title: shelfTitle(shelf) })}><CaretRight size={18} style={flip} /></button>
        </div>
      </div>
      <div className="mem-row" ref={row}>
        {shelf.memories.map((m) => <MemoryCard key={m.id} m={m} wide={shelf.id === "years"} />)}
      </div>
    </section>
  );
}

export function MemoriesPage() {
  const feed = useMemoryFeed();
  const ref = useEnter<HTMLDivElement>([feed?.shelves.length ?? 0]);
  return (
    <>
      <PageHead title={t("photos.memories.title", "Memories")} note={t("photos.memories.intro", "Your library told as stories: this date in other years, trips away, moments the photos share, people, seasons and years.")} />
      <div ref={ref}>
      {!feed && <CardsSkeleton count={4} className="albums" />}
      {feed?.featured && <Hero m={feed.featured} />}
      {feed?.shelves.map((s) => <Shelf key={s.id} shelf={s} />)}
      {feed && !feed.shelves.length && <Empty bird="no-memories" title={t("photos.memories.none", "No memories yet")}><p>{t("photos.memories.empty_hint", "They appear as the library fills up: trips need photos with a place, moments need the search model.")}</p></Empty>}
      </div>
    </>
  );
}
