// Home: OwnWing's start page, the same screen as the iPhone's and Android's hub
// (.claude/skills/ownwing-design/references/home.md): the big greeting, one search across the apps,
// Today and the apps as cards. Search and Today come from OwnWing (`/api/search`, `/api/hub`),
// the same answers the phones draw.
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { AppAccess } from "./api";
import { MagnifyingGlass, X } from "./icons";
import { AppMark } from "./marks";
import type { PaneProps } from "./Settings";
import { HomeBell } from "./Notifications";
import { Group, Row, Spinner, useApi } from "./ui";
import { useAppSearch } from "./workspace";
import { t, tr } from "./i18n";

/** OwnWing's own apps, in the order every Home shows them. */
const CORE_ORDER = ["photos", "files", "notes", "calendar", "reminders", "contacts"];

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

/** A line that shrinks (from `max` down to `min` px) to stay on one line, never wrapping. */
function useFit<T extends HTMLElement>(text: string, max = 44, min = 28) {
  const ref = useRef<T>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const fit = () => {
      let size = max;
      el.style.fontSize = `${size}px`;
      while (size > min && el.scrollWidth > el.clientWidth) el.style.fontSize = `${(size -= 2)}px`;
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [text, max, min]);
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

export function Home({ me }: PaneProps) {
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
  const date = tr().date(now, { weekday: "long", month: "long", day: "numeric" });
  const first = firstName(user.name);
  const name = useFit<HTMLSpanElement>(first);
  return (
    <div className={`home${arrive ? " arrive" : ""}`}>
      <div className="home-glow" aria-hidden />
      <header className="home-head">
        {/* the top row: the date, the bell at its end (references/notifications.md) */}
        <div className="home-top">
          <p className="home-date">{date}</p>
          <HomeBell />
        </div>
        {/* two lines, read as one sentence */}
        <h1 className="home-title" aria-label={greeting(user.name)}>
          <span className="home-hello" aria-hidden>{hello()}</span>
          <span className="home-name" ref={name} aria-hidden>{first}</span>
        </h1>
      </header>
      <SearchField value={q} onChange={setQ} />
      {searching ? <Results q={q} apps={me.apps ?? []} /> : (
        <>
          <Today apps={me.apps ?? []} counting={arrive} />
          <Apps me={me} />
        </>
      )}
    </div>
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
    <div className="home-search" role="search">
      <MagnifyingGlass size={18} />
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
        <button className="home-search-clear pressable" onClick={() => { onChange(""); input.current?.focus(); }} aria-label={t("home.clear", "Clear")}>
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
      <div className="home-section home-status" role="status">
        <Spinner size={16} />
        {t("home.searching", "Searching…")}
      </div>
    );
  }
  if (groups.length === 0) {
    return (
      <div className="home-section">
        <p className="home-status" role="status">{t("home.no_results", "No results for “{query}”", { query: q.trim() })}</p>
        {foot && <p className="group-foot">{foot}</p>}
      </div>
    );
  }
  return (
    <div className="home-section home-results">
      {groups.map((g, i) => (
        <div key={g.app} className="home-result" style={{ "--g": i } as CSSProperties}>
        <Group
          head={<><AppMark id={g.app} size={20} /><span>{g.name}</span></>}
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
  return x.due < now ? t("home.overdue", "Overdue") : tr().date(x.due, { hour: "numeric", minute: "2-digit" });
}

/** A number that counts up from 0 when Home arrives (`counting`), 700 ms after `delay` ms; else it is just there. */
function CountUp({ n, delay, counting }: { n: number; delay: number; counting: boolean }) {
  const still = !counting || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const [shown, setShown] = useState(still ? n : 0);
  useEffect(() => {
    if (still) return;
    let raf = 0;
    const start = performance.now() + delay;
    const step = (now: number) => {
      const p = Math.min(1, Math.max(0, (now - start) / 700));
      setShown(Math.round(n * (1 - Math.pow(1 - p, 3))));
      if (p < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [n, delay, still]);
  return <>{tr().number(still ? n : shown)}</>;
}

/** Today as cards (`GET /api/hub`): Next in the accent, then how many events and reminders, when there are any. */
function Today({ apps, counting }: { apps: AppAccess[]; counting: boolean }) {
  const { data } = useApi<{ today: TodayItem[] }>("/api/hub");
  const [now] = useState(() => Date.now());
  if (!data || data.today.length === 0) return null;
  const events = data.today.filter((x) => x.kind === "event");
  const reminders = data.today.filter((x) => x.kind === "reminder");
  // the first event of the day still to come, else the first reminder due
  const next = events[0] ?? reminders[0];
  const app = (id: string) => apps.find((a) => a.id === id);
  const counts = [
    { id: "calendar", n: events.length, caption: t("home.events_today", "{n, plural, one {event today} other {events today}}", { n: events.length }) },
    { id: "reminders", n: reminders.length, caption: t("home.reminders_due", "{n, plural, one {reminder due} other {reminders due}}", { n: reminders.length }) },
  ].filter((c) => c.n > 0);
  return (
    <section className="home-section home-today" aria-labelledby="home-today">
      <h2 className="home-section-title" id="home-today">{t("home.today", "Today")}</h2>
      <div className={`home-bento${counts.length === 0 ? " alone" : ""}`}>
        <a className="home-card home-next" href={next.url} style={{ "--c": 0 } as CSSProperties}>
          <span className="home-card-top">
            <span className="home-card-label">{t("home.next", "Next")}</span>
            <span className="home-chip"><AppMark id={next.app} size={20} /></span>
          </span>
          <span className="home-card-bottom">
            <span className="home-big">{when(next, now)}</span>
            <span className="home-next-title">{next.title}</span>
            {next.subtitle && <span className="home-next-sub">{next.subtitle}</span>}
          </span>
        </a>
        {counts.map((c, i) => {
          const a = app(c.id);
          return (
            <a key={c.id} className="home-card home-count" href={a?.url ?? next.url} style={{ "--c": i + 1 } as CSSProperties}>
              <span className="home-card-top">
                <span className="home-card-label">{a?.name ?? c.id}</span>
                <AppMark id={c.id} size={28} />
              </span>
              <span className="home-card-bottom">
                <span className="home-big"><CountUp n={c.n} delay={540 + 70 * (i + 1)} counting={counting} /></span>
                <span className="home-count-caption">{c.caption}</span>
              </span>
            </a>
          );
        })}
      </div>
    </section>
  );
}

/** One app card: its mark at the top, its name at the bottom. */
function Tile({ href, mark, name, at }: { href: string; mark: ReactNode; name: string; at: number }) {
  return (
    <li style={{ "--i": at } as CSSProperties}>
      <a className="home-card home-app" href={href}>
        {mark}
        <span className="home-app-name">{name}</span>
      </a>
    </li>
  );
}

/** One group of tiles under its head; nothing at all when it is empty. */
function TileGroup({ id, head, at, children }: { id: string; head: string; at: number; children: ReactNode[] }) {
  if (children.length === 0) return null;
  return (
    <section className="home-section home-group" aria-labelledby={id} style={{ "--i": at } as CSSProperties}>
      <h2 className="home-section-title" id={id}>{head}</h2>
      <ul className="home-apps">{children}</ul>
    </section>
  );
}

/** The apps, always in two groups: Workspace (OwnWing's own, in their order), then More apps (the
 * extensions). Protected sites (an Uptime Kuma, a Portainer) aren't apps here, as on the phones: they
 * live in Settings › Single sign-on (and an extension that lists them, if the install has one). */
function Apps({ me }: { me: PaneProps["me"] }) {
  const apps = ordered(me.apps ?? []);
  if (apps.length === 0) {
    return (
      <section className="home-section group">
        <ul className="cells"><li><div className="row empty">{t("home.no_apps", "No apps yet. Your OwnWing admin chooses which apps you get.")}</div></li></ul>
      </section>
    );
  }
  const core = apps.filter((a) => a.core);
  const more = apps.filter((a) => !a.core);
  // the tiles rise one after another in reading order, More apps after Workspace
  const tile = (a: AppAccess, at: number) => <Tile key={a.id} at={at} href={a.url} name={a.name} mark={<AppMark id={a.id} size={44} name={a.name} color={a.color} />} />;
  return (
    <>
      <TileGroup id="home-workspace" head={t("home.workspace", "Workspace")} at={0}>{core.map((a, i) => tile(a, i))}</TileGroup>
      {more.length > 0 && <TileGroup id="home-more" head={t("home.more_apps", "More apps")} at={core.length}>{more.map((a, i) => tile(a, core.length + i))}</TileGroup>}
    </>
  );
}
