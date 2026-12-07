// Search: type in English, French or Arabic. Matches in file names, captions, places and people come
// first, then what the image model sees. The query shows how it was understood ("read as French,
// also searched 'sunset on the sea'").
import { useRef, useState } from "react";
import { CalendarBlank, FilmStrip, MagnifyingGlass, MapPin, UserCircle, X } from "../icons";
import { type Person, type SearchChip, type SearchInfo } from "../api";
import { useCached } from "../cache";
import { PhotoList, useTimeline } from "./PhotoList";
import { leaveSearch, link, navigate } from "../router";
import { t, tr } from "../i18n";
import { ClearButton, PageHead, useStuck } from "../shell";

// Example searches are queries in the three languages search reads, not UI text: they stay as written.
const EXAMPLES = ["sunset at the beach", "neige à Montréal", "un gâteau d'anniversaire", "مسجد", "receipts", "my cat", "couscous"];
/** A language's name in the page's language. */
function langName(code: string): string {
  try {
    return new Intl.DisplayNames(tr().lang, { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

export function SearchPage({ q, sort }: { q: string; sort: "relevance" | "date" }) {
  const query = q ? `search:q=${encodeURIComponent(q)}&sort=${sort}` : "";
  const tl = useTimeline(query || "search:");
  const [all] = useCached<Person[]>("/api/people");
  const people = (all ?? []).filter((x) => x.name && !x.hidden).slice(0, 12);
  const setSort = (s: string) => navigate(`/search?q=${encodeURIComponent(q)}&sort=${s}`, { replace: true });

  if (!q) {
    return (
      <div className="search-home">
        <PageHead title={t("photos.search.title", "Search")} note={t("photos.search.intro", "Describe what is in the photo, in English, français or العربية. Names, places, folders and captions work too.")} />
        <SearchField initial="" big />
        {people.length > 0 && (
          <section className="search-section">
            <h2>{t("photos.search.people", "People")}</h2>
            <div className="face-row">
              {people.map((p) => (
                <a key={p.id} className="face-chip" href={`/people/${p.id}`} onClick={(e) => link(e, `/people/${p.id}`)}>
                  <img src={`/api/face/${p.face}`} alt="" loading="lazy" />
                  <span dir="auto">{p.name}</span>
                </a>
              ))}
            </div>
          </section>
        )}
        <section className="search-section">
          <h2>{t("photos.search.try", "Try")}</h2>
          <div className="try-row">
            {EXAMPLES.map((e) => (
              <a key={e} className="chip" dir="auto" href={`/search?q=${encodeURIComponent(e)}`} onClick={(ev) => link(ev, `/search?q=${encodeURIComponent(e)}`)}>{e}</a>
            ))}
          </div>
        </section>
      </div>
    );
  }

  const info = tl?.search ?? null;
  return <Results query={query} sort={sort} q={q} tl={tl} info={info} setSort={setSort} />;
}

function Results({ query, sort, q, tl, info, setSort }: { query: string; sort: "relevance" | "date"; q: string; tl: ReturnType<typeof useTimeline>; info: SearchInfo | null; setSort(s: string): void }) {
  const head = useStuck<HTMLDivElement>();
  return (
    <PhotoList
      query={query}
      flat={sort === "relevance"}
      emptyText={t("photos.search.empty", "Nothing matches yet. Try other words, or another language.")}
      head={
        <div className="page-head search-head" ref={head}>
          <SearchField initial={q} />
          <div className="search-meta">
            <span className="search-count">{tl ? t("photos.search.count", "{count, plural, one {# photo} other {# photos}}", { count: tl.n }) : t("photos.search.searching", "Searching…")}</span>
            {info?.read && info.read.chips.length > 0 ? (
              <span className="search-read search-chips" aria-label={t("photos.search.read_label", "How the question was read")}>
                {info.read.chips.map((c, i) => <QueryChip key={i} chip={c} q={q} sort={sort} />)}
                {info.read.rest && <span className="qchip-rest" dir="auto">{info.read.rest}</span>}
              </span>
            ) : info?.lang && info.lang !== "en" && (
              <span className="search-read">{info.translated ? t("photos.search.read_as_also", "Read as {lang}, also searched “{translated}”", { lang: langName(info.lang), translated: info.translated }) : t("photos.search.read_as", "Read as {lang}", { lang: langName(info.lang) })}</span>
            )}
            <div className="density" role="radiogroup" aria-label={t("photos.search.order", "Order")}>
              <button role="radio" aria-checked={sort === "relevance"} onClick={() => setSort("relevance")}>{t("photos.search.best", "Best matches")}</button>
              <button role="radio" aria-checked={sort === "date"} onClick={() => setSort("date")}>{t("photos.search.by_date", "By date")}</button>
            </div>
          </div>
        </div>
      }
    />
  );
}

export function SearchField({ initial, big }: { initial: string; big?: boolean }) {
  const [v, setV] = useState(initial);
  const input = useRef<HTMLInputElement>(null);
  return (
    <form className={`search search-page${big ? " big" : ""}`} role="search" onSubmit={(e) => { e.preventDefault(); if (v.trim()) navigate(`/search?q=${encodeURIComponent(v.trim())}`); }}>
      <MagnifyingGlass size={big ? 22 : 18} />
      <input ref={input} value={v} onChange={(e) => setV(e.target.value)} placeholder={t("photos.search.placeholder", "Search your photos")} aria-label={t("photos.search.field", "Search")} dir="auto" autoFocus={big} enterKeyHint="search" />
      {v && <ClearButton onClear={() => { setV(""); if (initial) leaveSearch(); else input.current?.focus(); }} />}
    </form>
  );
}

const CHIP_ICON = { person: UserCircle, place: MapPin, when: CalendarBlank, kind: FilmStrip } as const;

/** The chip's words in the person's language: names as they are, dates by Intl, the rest by t(). */
export function chipLabel(c: SearchChip): string {
  const fmt = tr();
  const y = (n: number) => fmt.number(n, { useGrouping: false });
  const month = (m: number, year?: number) =>
    year === undefined
      ? fmt.date(new Date(Date.UTC(2000, m - 1, 1)), { month: "long", timeZone: "UTC" })
      : fmt.date(new Date(Date.UTC(year, m - 1, 1)), { month: "long", year: "numeric", timeZone: "UTC" });
  if (c.kind === "kind") {
    switch (c.code) {
      case "video": return t("photos.search.kind_video", "Videos");
      case "favorite": return t("photos.search.kind_favorite", "Favorites");
      case "screenshot": return t("photos.search.kind_screenshot", "Screenshots");
      case "live": return t("photos.search.kind_live", "Live Photos");
    }
  }
  if (c.kind === "when") {
    switch (c.code) {
      case "today": return t("photos.search.when_today", "Today");
      case "yesterday": return t("photos.search.when_yesterday", "Yesterday");
      case "this_week": return t("photos.search.when_this_week", "This week");
      case "last_week": return t("photos.search.when_last_week", "Last week");
      case "this_month": return t("photos.search.when_this_month", "This month");
      case "last_month": return t("photos.search.when_last_month", "Last month");
      case "year": if (c.year !== undefined) return y(c.year); break;
      case "years": if (c.year !== undefined && c.year_to !== undefined) return `${y(c.year)}–${y(c.year_to)}`; break;
      case "month": if (c.month) return month(c.month, c.year); break;
      case "season":
        if (c.season) {
          return c.year !== undefined
            ? t("photos.search.when_season_year", "{season, select, summer {Summer} winter {Winter} spring {Spring} other {Autumn}} {year}", { season: c.season, year: y(c.year) })
            : t("photos.search.when_season", "{season, select, summer {Summer} winter {Winter} spring {Spring} other {Autumn}}", { season: c.season });
        }
        break;
    }
  }
  return c.label;
}

/** One part of how the question was read ("Morocco", "Summer 2024"); x searches again without it. */
function QueryChip({ chip, q, sort }: { chip: SearchChip; q: string; sort: string }) {
  const Icon = CHIP_ICON[chip.kind];
  const without = q.replace(chip.source, " ").replace(/\s+/g, " ").trim();
  const label = chipLabel(chip);
  return (
    <span className={`qchip qchip-${chip.kind}`}>
      <Icon size={14} /> <span dir="auto">{label}</span>
      <button type="button" aria-label={t("photos.search.without", "Search again without {label}", { label })} title={t("photos.search.without_short", "Without this")}
        onClick={() => (without ? navigate(`/search?q=${encodeURIComponent(without)}${sort === "date" ? "&sort=date" : ""}`, { replace: true }) : leaveSearch())}>
        <X size={12} weight="bold" />
      </button>
    </span>
  );
}
