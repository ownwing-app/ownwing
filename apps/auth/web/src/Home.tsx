// Home: OwnWing's start page, the same screen as the iPhone's and Android's hub
// (.claude/skills/ownwing-design/references/home.md): the greeting and one search across the apps on the wall,
// then on the sheet the app library (every app as its logo) and Today. Search and Today come from OwnWing
// (`/api/search`, `/api/hub`), the same answers the phones draw. It has no sidebar: the library is the way to everything.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent } from "react";
import type { AppAccess } from "./api";
import { MagnifyingGlass, X } from "./icons";
import { AppMark, Glyph, isColor, Mark, piece } from "./marks";
import { badge, BellLink, useAppCounts } from "./Notifications";
import { follow } from "./router";
import type { PaneProps } from "./Settings";
import { UserMenu } from "./shell";
import { Group, Row, Spinner, useApi } from "./ui";
import { useAppSearch } from "./workspace";
import { t, tr } from "./i18n";

/** OwnWing's own apps, in the order every Home shows them. */
const CORE_ORDER = ["photos", "files", "calendar", "notes", "contacts", "reminders"];

/** Community apps, on OwnWing's own site: what Add an app leads to. */
const COMMUNITY_APPS = "https://ownwing.app/apps/";

type TodayItem = { app: string; id: string; title: string; subtitle?: string; kind: "event" | "reminder"; url: string; start?: number; end?: number; allDay?: boolean; due?: number; color?: string };

/** "Good morning, Alice": by the hour, with the first word of the person's name. */
export function greeting(name: string, hour = new Date().getHours()): string {
  const first = name.trim().split(/\s+/)[0] ?? "";
  if (hour < 5) return t("home.night", "Good night, {name}", { name: first });
  if (hour < 12) return t("home.morning", "Good morning, {name}", { name: first });
  if (hour < 18) return t("home.afternoon", "Good afternoon, {name}", { name: first });
  return t("home.evening", "Good evening, {name}", { name: first });
}

/** The greeting's first line, by the hour (its second line is the first name). */
export function hello(hour = new Date().getHours()): string {
  if (hour < 5) return t("home.hello.night", "Good night");
  if (hour < 12) return t("home.hello.morning", "Good morning");
  if (hour < 18) return t("home.hello.afternoon", "Good afternoon");
  return t("home.hello.evening", "Good evening");
}

/** The first word of a person's name. */
const firstName = (name: string) => name.trim().split(/\s+/)[0] ?? "";

/** The greeting's size: what the page gives it (styles.css), smaller (down to 28 px) when a word needs it. */
function useFit(text: string, min = 28) {
  const ref = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const fit = () => {
      el.style.fontSize = "";
      let size = parseFloat(getComputedStyle(el).fontSize);
      while (size > min && el.scrollWidth > el.clientWidth) el.style.fontSize = `${(size -= 2)}px`;
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el.parentElement!);
    void document.fonts?.ready.then(fit);
    return () => ro.disconnect();
  }, [text, min]);
  return ref;
}

/** The apps in Home's order: OwnWing's own in theirs, then the extensions as the launcher lists them. */
function ordered(apps: AppAccess[]): AppAccess[] {
  const rank = (a: AppAccess) => {
    const i = CORE_ORDER.indexOf(a.id);
    return i >= 0 ? i : a.core ? CORE_ORDER.length : CORE_ORDER.length + 1;
  };
  return apps.map((a, i) => [a, i] as const).sort(([a, i], [b, j]) => rank(a) - rank(b) || i - j).map(([a]) => a);
}

/** Home arrives once per page load (references/home.md § Arriving): coming back to it from another page,
 * it is simply there. */
let arrived = false;

export function Home({ me }: Pick<PaneProps, "me">) {
  const [q, setQ] = useState("");
  const user = me.user!;
  // the entrance plays on the first Home of this page's life only
  const [arrive] = useState(() => !arrived);
  useEffect(() => {
    document.title = "OwnWing";
    arrived = true;
  }, []);
  const [now] = useState(() => Date.now());
  const searching = q.trim().length >= 2;
  const first = firstName(user.name);
  const hour = new Date(now).getHours();
  const title = useFit(`${hello(hour)} ${first}`);
  const apps = me.apps ?? [];
  return (
    <div className={`home${arrive ? " arrive" : ""}`}>
      <header className="home-top">
        <a href="/" className="brand" onClick={follow} aria-label={t("nav.home", "OwnWing, home")}>
          <Mark kind="home" size={50} className="mark" />
          <span className="wordmark">OwnWing</span>
        </a>
        <span className="grow" />
        <BellLink />
        <UserMenu me={me} />
      </header>
      <div className="home-head">
        <p className="home-date">{tr().date(now, { weekday: "long", month: "long", day: "numeric" })}</p>
        {/* one line on wide screens, two on phones; read as one sentence */}
        <h1 className="home-title" ref={title} aria-label={greeting(user.name, hour)}>
          <span aria-hidden className="one">{greeting(user.name, hour)}</span>
          <span aria-hidden className="two">{hello(hour)}</span>
          <span aria-hidden className="two">{first}</span>
        </h1>
        <SearchField value={q} onChange={setQ} />
        <img className="home-bird" src={hour < 5 ? "/flock/owen-sleep.svg" : "/flock/owen-key.svg"} alt="" />
      </div>
      <main className="home-sheet">
        {searching ? (
          <Results q={q} apps={apps} />
        ) : (
          <div className="home-rooms">
            <Library apps={apps} />
            <Today apps={apps} />
          </div>
        )}
      </main>
    </div>
  );
}

type Place = { id: string; name: string; href: string; color?: string; settings?: boolean; onClick?: (e: MouseEvent<HTMLAnchorElement>) => void };

/** The app library: OwnWing's own apps in their order, the extensions in the launcher's, then Settings;
 * one more is a link away. Protected sites (an Uptime Kuma, a Portainer) aren't apps here, as on the phones: they
 * live in Settings › Single sign-on. */
function Library({ apps }: { apps: AppAccess[] }) {
  const counts = useAppCounts();
  const places: Place[] = [
    ...ordered(apps).map((a) => ({ id: a.id, name: a.name, href: a.url, color: a.color })),
    { id: "settings", name: t("settings.title", "Settings"), href: "/account", settings: true, onClick: follow },
  ];
  return (
    <nav className="library" aria-labelledby="home-apps">
      <header>
        <h2 id="home-apps">{t("home.apps", "Your apps")}</h2>
        <a className="add-app pressable" href={COMMUNITY_APPS} target="_blank" rel="noopener"><Glyph kind="plus" size={18} weight={2.4} />{t("home.add_app", "Add an app")}</a>
      </header>
      {!apps.length && <p className="home-none">{t("home.no_apps", "No apps yet. Your OwnWing admin chooses which apps you get.")}</p>}
      <ul>
        {places.map((p, i) => {
          const n = p.settings ? 0 : (counts[p.id] ?? 0);
          return (
            <li key={p.id} style={{ "--i": i } as CSSProperties}>
              <a className="app" href={p.href} onClick={p.onClick} aria-label={n ? t("home.app_unread", "{app}, {count} unread", { app: p.name, count: tr().number(n) }) : undefined}>
                <span className="app-logo">
                  {p.settings ? <Mark kind="settings" size={88} /> : <AppMark id={p.id} size={88} name={p.name} color={p.color} />}
                  {n > 0 && <span className="count" aria-hidden>{badge(n)}</span>}
                </span>
                <span className="app-name">{p.name}</span>
              </a>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}

/** The one field: "/" focuses it, Escape clears it. */
function SearchField({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && (e.target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName));
      if (e.key === "/" && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        input.current?.focus();
      }
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);
  const label = t("home.search", "Search your apps");
  return (
    <div className="search-pill home-search" role="search">
      <MagnifyingGlass size={22} />
      <input
        ref={input}
        type="search"
        value={value}
        placeholder={label}
        aria-label={label}
        enterKeyHint="search"
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            onChange("");
            e.currentTarget.blur();
          }
        }}
      />
      {value && (
        <button className="search-clear pressable" onClick={() => { onChange(""); input.current?.focus(); }} aria-label={t("home.clear", "Clear")}>
          <X size={14} weight="bold" />
        </button>
      )}
    </div>
  );
}

/** Every app's hits, one group per app in the apps' order. */
function Results({ q, apps }: { q: string; apps: AppAccess[] }) {
  const { groups, failed, loading } = useAppSearch(q);
  const name = (id: string) => apps.find((a) => a.id === id)?.name ?? id;
  const foot = failed.length ? t("home.not_searched", "Not searched: {apps}", { apps: tr().list(failed.map(name)) }) : null;
  if (loading) {
    return (
      <div className="home-status" role="status">
        <Spinner size={16} />
        {t("home.searching", "Searching…")}
      </div>
    );
  }
  if (groups.length === 0) {
    return (
      <div>
        <p className="home-status" role="status">{t("home.no_results", "No results for “{query}”", { query: q.trim() })}</p>
        {foot && <p className="group-foot">{foot}</p>}
      </div>
    );
  }
  return (
    <div className="home-results">
      {groups.map((g, i) => (
        <div key={g.app} className="home-result" style={{ "--g": i } as CSSProperties}>
        <Group
          head={<><AppMark id={g.app} size={22} name={g.name} color={apps.find((a) => a.id === g.app)?.color} /><span>{g.name}</span></>}
          foot={i === groups.length - 1 ? foot : undefined}
        >
          {g.items.map((it) => (
            <Row
              key={it.id}
              lead="mark"
              icon={<HitPicture src={it.thumb} app={g.app} />}
              title={it.title}
              sub={it.subtitle}
              href={it.url}
              chevron={false}
            />
          ))}
        </Group>
        </div>
      ))}
    </div>
  );
}

/** A hit's picture, or its app's mark when it has none or it doesn't load (the phones do the same). */
function HitPicture({ src, app }: { src?: string; app: string }) {
  const [failed, setFailed] = useState(false);
  if (!src || failed) return <AppMark id={app} size={36} />;
  return <img className="home-thumb" src={src} alt="" loading="lazy" onError={() => setFailed(true)} />;
}

/** When a Today line is: an event's time (or all day), a reminder's (overdue, or today). */
function when(x: TodayItem, now: number): string | undefined {
  if (x.kind === "event") return x.allDay ? t("home.all_day", "All day") : x.start ? tr().date(x.start, { hour: "numeric", minute: "2-digit" }) : undefined;
  if (!x.due) return t("home.today_due", "Today");
  // a day without a time is late only once it is over
  if (x.allDay) return x.due < new Date(now).setHours(0, 0, 0, 0) ? t("home.overdue", "Overdue") : t("home.today_due", "Today");
  return x.due < now ? t("home.overdue", "Overdue") : tr().date(x.due, { hour: "numeric", minute: "2-digit" });
}

/** Lines under Next, before the day's own app has the rest. */
const LINES = 4;

/** Today (`GET /api/hub`): what's next, large, in its app's colour; then the rest of the day in order. */
function Today({ apps }: { apps: AppAccess[] }) {
  const { data } = useApi<{ today: TodayItem[] }>(`/api/hub?tz=${Intl.DateTimeFormat().resolvedOptions().timeZone ?? ""}`);
  const [now] = useState(() => Date.now());
  if (!data || data.today.length === 0) return null;
  // the first event of the day still to come, else the first reminder due
  const next = data.today.find((x) => x.kind === "event") ?? data.today[0];
  const rest = data.today.filter((x) => x !== next);
  const more = rest.length - LINES;
  const color = apps.find((a) => a.id === next.app)?.color;
  return (
    <section className="home-today" aria-labelledby="home-today">
      <h2 id="home-today">{t("home.today", "Today")}</h2>
      <a className="home-next pressable" href={next.url} style={{ "--piece": isColor(color) ? piece(color) : undefined } as CSSProperties}>
        <span>{t("home.next", "Next")}</span>
        <span className="home-when">{when(next, now)}</span>
        <span className="home-what">
          <b>{next.title}</b>
          {next.subtitle && <span>{next.subtitle}</span>}
        </span>
      </a>
      {rest.length > 0 && (
        <ul className="home-day">
          {rest.slice(0, LINES).map((x) => (
            <li key={`${x.app}/${x.id}`}>
              <a href={x.url}>
                <AppMark id={x.app} size={36} />
                <span className="home-what">
                  <b>{x.title}</b>
                  {x.subtitle && <span>{x.subtitle}</span>}
                </span>
                <span className="home-time">{when(x, now)}</span>
              </a>
            </li>
          ))}
        </ul>
      )}
      {more > 0 && <p className="home-more">{t("home.more_today", "{n, plural, one {# more today} other {# more today}}", { n: more })}</p>}
    </section>
  );
}
