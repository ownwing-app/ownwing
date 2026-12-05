// Home: the front door. Photos from across the years drift behind a large search, then the last few
// days, memories picked for today, the library by kind, and the places photographed most.
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Aperture, ArrowRight, Camera, FileText, FilmStrip, FolderSimple, Heart, ImagesSquare, MagnifyingGlass, MapPin, Smiley, Memories, SquaresFour, UserCircle } from "../icons";
import { api, thumbUrl, type FolderList, type Status } from "../api";
import { link, navigate } from "../router";
import { dateline, num } from "../format";
import { t, tr } from "../i18n";
import { BlurText, useEnter } from "../motion";
import { ClearButton } from "../shell";
import { greeting } from "../prefs";
import { MemoryCard, useMemoryFeed, type MemoryCover, type MemoryItem } from "./Memories";

interface Category { count: number; covers: MemoryCover[] }
interface HomeFeed {
  marquee: MemoryCover[];
  recent_days: { from: number; to: number; count: number; place: string | null; covers: MemoryCover[] }[];
  categories: { recent: Category; favorites: Category; videos: Category; live: Category };
  places: { name: string; country: string | null; count: number; s: number; n: number; w: number; e: number; covers: MemoryCover[] }[];
  people: MemoryItem[];
}

let homeCache: HomeFeed | null = null;
function useHome() {
  const [feed, setFeed] = useState<HomeFeed | null>(homeCache);
  useEffect(() => {
    const load = () => api.get<HomeFeed>("/api/home").then((f) => { homeCache = f; setFeed(f); }).catch(() => {});
    load();
    window.addEventListener("photos:changed", load);
    return () => window.removeEventListener("photos:changed", load);
  }, []);
  return feed;
}

// Example searches and quick chips are queries (English, French and Arabic are what search reads), not UI text: they stay as written.
const flip = () => (tr().dir === "rtl" ? { transform: "scaleX(-1)" } : undefined);
const IDEAS = ["sunset at the beach", "neige à Montréal", "un gâteau d'anniversaire", "مسجد", "my cat", "receipts", "couscous", "friends at night", "mountains"];
const QUICK = ["Sunsets", "Snow", "Food", "Night", "Selfies", "Documents"];


/** Three rows of photos drifting in opposite directions, softly veiled so the search reads on top. */
function Backdrop({ photos }: { photos: MemoryCover[] }) {
  if (photos.length < 6) return <div className="home-backdrop empty" aria-hidden />;
  const per = Math.ceil(photos.length / 3);
  const rows = [0, 1, 2].map((r) => photos.slice(r * per, (r + 1) * per));
  return (
    <div className="home-backdrop" aria-hidden>
      {rows.map((row, r) => (
        <div key={r} className={`drift-row${r % 2 ? " reverse" : ""}`} style={{ "--dur": `${90 + r * 18}s` } as CSSProperties}>
          {/* the row twice, so the loop has no seam */}
          {[...row, ...row].map((p, i) => (
            <img key={`${p.key}-${i}`} src={thumbUrl(p.key, "m")} alt="" loading="lazy" decoding="async" style={{ backgroundColor: `rgb(${(p.color >> 16) & 255} ${(p.color >> 8) & 255} ${p.color & 255})` }} />
          ))}
        </div>
      ))}
      <div className="home-veil" />
    </div>
  );
}

function BigSearch({ total }: { total: number }) {
  const [v, setV] = useState("");
  const [idea, setIdea] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const timer = setInterval(() => setIdea((i) => (i + 1) % IDEAS.length), 3200);
    return () => clearInterval(timer);
  }, []);
  const go = (q: string) => q.trim() && navigate(`/search?q=${encodeURIComponent(q.trim())}`);
  // one search field on screen at a time: the top bar's search waits until this one scrolls away
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    const el = form.current;
    if (!el) return;
    const root = document.documentElement;
    const io = new IntersectionObserver(([e]) => root.toggleAttribute("data-hero-search", e.isIntersecting), { rootMargin: "-72px 0px 0px 0px" });
    io.observe(el);
    return () => {
      io.disconnect();
      root.removeAttribute("data-hero-search");
    };
  }, []);
  return (
    <div className="home-search-wrap">
      <form ref={form} className="home-search" role="search" onSubmit={(e) => { e.preventDefault(); go(v); }}>
        <MagnifyingGlass size={22} />
        <span className="home-search-field">
          <input ref={input} value={v} onChange={(e) => setV(e.target.value)} aria-label={t("photos.home.search_label", "{count, plural, one {Search # photo} other {Search # photos}}", { count: total })} dir="auto" enterKeyHint="search" autoComplete="off" />
          {!v && (
            <span className="home-ph" aria-hidden>
              <span key={idea} className="home-ph-idea" dir="auto">{t("photos.home.search_for", "Search for “{idea}”", { idea: IDEAS[idea] })}</span>
            </span>
          )}
        </span>
        {v && <ClearButton onClear={() => { setV(""); input.current?.focus(); }} />}
        <button type="submit" className="home-go" aria-label={t("photos.home.search_go", "Search")} disabled={!v.trim()}><ArrowRight size={18} weight="bold" style={flip()} /></button>
      </form>
      <div className="home-quick">
        {QUICK.map((q) => (
          <button key={q} type="button" className="home-chip" onClick={() => go(q)}>{q}</button>
        ))}
      </div>
    </div>
  );
}

function SectionHead({ title, href, action }: { title: string; href?: string; action?: string }) {
  return (
    <div className="home-head">
      <h2>{title}</h2>
      {href && (
        <a className="home-more" href={href} onClick={(e) => link(e, href)}>
          {action ?? t("photos.home.see_all", "See all")} <ArrowRight size={14} weight="bold" style={flip()} />
        </a>
      )}
    </div>
  );
}

function Tile({ href, label, count, covers, icon, note, image }: { href: string; label: string; count?: number; covers?: MemoryCover[]; icon: ReactNode; note?: string; image?: string }) {
  const c = covers?.[0];
  const bg = image ?? (c ? thumbUrl(c.key, "m") : null);
  return (
    <a data-enter className="home-tile panel-hover" href={href} onClick={(e) => link(e, href)}>
      <span className="home-tile-photo" style={bg ? { backgroundImage: `url(${bg})`, backgroundColor: c ? `rgb(${(c.color >> 16) & 255} ${(c.color >> 8) & 255} ${c.color & 255})` : undefined } : undefined}>
        <span className="home-tile-icon">{icon}</span>
      </span>
      <span className="home-tile-text">
        <span className="home-tile-label">{label}</span>
        <span className="home-tile-count figures">{note ?? (count !== undefined ? num.format(count) : "")}</span>
      </span>
    </a>
  );
}

export function HomePage({ status }: { status: Status | null }) {
  const home = useHome();
  const memories = useMemoryFeed();
  const [folders, setFolders] = useState<FolderList | null>(null);
  useEffect(() => {
    api.get<FolderList>("/api/folders?path=").then(setFolders).catch(() => {});
  }, []);
  const ref = useEnter<HTMLDivElement>([home ? 1 : 0, memories ? 1 : 0, folders ? 1 : 0]);
  const total = status ? status.photos + status.videos : 0;
  const today = tr().date(new Date(), { weekday: "long", month: "long", day: "numeric" });
  const folder = (name: string) => folders?.folders.find((f) => f.name === name);
  const folderTile = (name: string, label: string, icon: ReactNode) => {
    const f = folder(name);
    return f ? <Tile key={name} href={`/folders/${encodeURIComponent(name)}`} label={label} count={f.count} covers={f.cover ? [{ key: f.cover, color: 0x777777, id: 0 }] : []} icon={icon} /> : null;
  };
  const pick = (id: string, n: number) => memories?.shelves.find((s) => s.id === id)?.memories.slice(0, n) ?? [];
  const forYou = [...pick("on_this_day", 3), ...pick("trips", 3), ...pick("moments", 3)];
  const c = home?.categories;

  return (
    <div ref={ref} className="home">
      <section className="home-hero">
        <Backdrop photos={home?.marquee ?? []} />
        <div className="home-hero-inner">
          <BlurText as="h1" className="home-title" text={greeting()} />
          <p className="home-sub">{today}{total ? <> · <span className="figures">{t("photos.home.total", "{count, plural, one {# photo or video} other {# photos and videos}}", { count: total })}</span></> : null}</p>
          <BigSearch total={total} />
        </div>
      </section>

      {home && home.recent_days.length > 0 && (
        <section className="home-section">
          <SectionHead title={t("photos.home.recently", "Recently")} href="/library" action={t("photos.home.library", "Library")} />
          <div className="home-days">
            {home.recent_days.slice(0, 4).map((d) => {
              const title = dateline(d.from);
              const note = d.place
                ? t("photos.home.day_note_place", "{place} · {count, plural, one {# photo} other {# photos}}", { place: d.place, count: d.count })
                : t("photos.home.day_note", "{count, plural, one {# photo} other {# photos}}", { count: d.count });
              const href = `/memories/day-${d.from}?from=${d.from}&to=${d.to}&title=${encodeURIComponent(title)}&note=${encodeURIComponent(note)}`;
              return (
                <a key={d.from} data-enter className="home-day" href={href} onClick={(e) => link(e, href)}>
                  <span className="home-day-strip" style={{ gridTemplateColumns: `repeat(${Math.max(1, Math.min(3, d.covers.length))}, minmax(0, 1fr))` }}>
                    {d.covers.slice(0, 3).map((cv) => <img key={cv.key} src={thumbUrl(cv.key, "m")} alt="" loading="lazy" />)}
                  </span>
                  <span className="home-day-title">{title}</span>
                  <span className="home-day-note figures" dir="auto">{note}</span>
                </a>
              );
            })}
          </div>
        </section>
      )}

      {forYou.length > 0 && (
        <section className="home-section">
          <SectionHead title={t("photos.home.for_you", "For you")} href="/memories" action={t("photos.home.all_memories", "All memories")} />
          <div className="mem-row home-memories">{forYou.map((m) => <MemoryCard key={m.id} m={m} />)}</div>
        </section>
      )}

      <section className="home-section">
        <SectionHead title={t("photos.home.browse", "Browse")} />
        <div className="home-tiles">
          <Tile href="/library" label={t("photos.home.recent", "Recent")} note={c ? t("photos.home.this_month", "{count} this month", { count: num.format(c.recent.count) }) : undefined} covers={c?.recent.covers} icon={<SquaresFour size={17} weight="fill" />} />
          <Tile href="/favorites" label={t("photos.home.favorites", "Favorites")} count={c?.favorites.count} covers={c?.favorites.covers} icon={<Heart size={17} weight="fill" />} note={c && !c.favorites.count ? t("photos.home.favorites_hint", "Tap a heart to start") : undefined} />
          <Tile href="/videos" label={t("photos.home.videos", "Videos")} count={c?.videos.count} covers={c?.videos.covers} icon={<FilmStrip size={17} weight="fill" />} />
          <Tile href="/live" label={t("photos.home.live", "Live Photos")} count={c?.live.count} covers={c?.live.covers} icon={<Aperture size={17} weight="fill" />} />
          {folderTile("Camera", t("photos.home.camera", "Camera"), <Camera size={17} weight="fill" />)}
          {folderTile("Screenshots", t("photos.home.screenshots", "Screenshots"), <ImagesSquare size={17} weight="fill" />)}
          {folderTile("Documents & receipts", t("photos.home.documents", "Documents & receipts"), <FileText size={17} weight="fill" />)}
          {folderTile("Memes & graphics", t("photos.home.memes", "Memes & graphics"), <Smiley size={17} weight="fill" />)}
          <Tile href="/memories" label={t("photos.home.memories", "Memories")} covers={memories?.featured?.covers} icon={<Memories size={17} weight="fill" />} note={memories ? t("photos.home.stories", "{count, plural, one {# story} other {# stories}}", { count: memories.shelves.reduce((n, s) => n + s.memories.length, 0) }) : undefined} />
          <Tile href="/people" label={t("photos.home.people", "People")} image={home?.people[0]?.face ? `/api/face/${home.people[0].face}` : undefined} icon={<UserCircle size={17} weight="fill" />} note={home ? t("photos.home.faces", "{count, plural, one {#+ face} other {#+ faces}}", { count: home.people.length }) : undefined} />
          <Tile href="/places" label={t("photos.home.places", "Places")} covers={home?.places[0]?.covers} icon={<MapPin size={17} weight="fill" />} note={home ? t("photos.home.places_count", "{count, plural, one {#+ place} other {#+ places}}", { count: home.places.length }) : undefined} />
          <Tile href="/folders" label={t("photos.home.all_folders", "All folders")} covers={folders?.folders[0]?.cover ? [{ key: folders.folders[0].cover, color: 0x777777, id: 0 }] : []} icon={<FolderSimple size={17} weight="fill" />} note={folders ? t("photos.home.folders_count", "{count, plural, one {# folder} other {# folders}}", { count: folders.folders.length }) : undefined} />
        </div>
      </section>

      {home && home.people.length > 0 && (
        <section className="home-section">
          <SectionHead title={t("photos.home.people", "People")} href="/people" />
          <div className="mem-row">{home.people.map((m) => <MemoryCard key={m.id} m={m} />)}</div>
        </section>
      )}

      {home && home.places.length > 0 && (
        <section className="home-section">
          <SectionHead title={t("photos.home.places_been", "Places you have been")} href="/places" action={t("photos.home.map", "Map")} />
          <div className="home-places">
            {home.places.map((p) => {
              const pad = 0.01;
              const href = `/places/area?s=${p.s - pad}&n=${p.n + pad}&w=${p.w - pad}&e=${p.e + pad}&title=${encodeURIComponent(p.name)}`;
              const cv = p.covers[0];
              return (
                <a key={p.name} data-enter className="home-place" href={href} onClick={(e) => link(e, href)}>
                  <span className="home-place-photo" style={cv ? { backgroundImage: `url(${thumbUrl(cv.key, "m")})` } : undefined} />
                  <span className="home-place-text">
                    <span className="home-place-name" dir="auto">{p.name}</span>
                    <span className="home-place-note figures" dir="auto">{p.country ? `${p.country} · ` : ""}{num.format(p.count)}</span>
                  </span>
                </a>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}

export default HomePage;
