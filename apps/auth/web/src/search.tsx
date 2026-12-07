// The top bar's search (.claude/skills/ownwing-design/references/app-shell.md § OwnWing in the
// frame): one field over a small index kept in the page: the settings' places and rows, your apps,
// and for admins people and applications (the admin API the pages already call, loaded the first
// time the field is focused). Results open under the field; Enter opens the highlighted one (the
// first), the arrows move, Escape clears and leaves.
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { appName, call, type Application, type Me, type Person } from "./api";
import { MagnifyingGlass, X } from "./icons";
import { AppMark } from "./marks";
import { navigate } from "./router";
import { settingsMatch, settingsWords } from "./settingsWords";
import { Avatar, Chip } from "./ui";
import { placeGroups } from "./places";
import { t } from "./i18n";
import { useAppSearch } from "./workspace";

type Hit = { key: string; group: string; title: string; sub?: string; words?: string; href: string; external?: boolean; icon: ReactNode };

const fold = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** The settings' own rows, each with the page it is on. */
function rows(me: Me): Hit[] {
  const group = t("settings.title", "Settings");
  const r = (key: string, title: string, href: string, under: string, icon: ReactNode): Hit => ({ key, group, title, sub: under, words: settingsWords(key), href, icon });
  const security = t("settings.security", "Sign-in & security");
  const general = t("general.title", "General");
  const out: Hit[] = [
    r("passcode", t("passcode.change", "Change passcode"), "/security", security, <Chip glyph="asterisk" color="gray" />),
    r("two-step", t("totp.head", "Two-step codes"), "/security", security, <Chip glyph="shield" color="blue" />),
    r("passkeys", t("passkeys.head", "Passkeys"), "/security", security, <Chip glyph="key" color="green" />),
    r("devices", t("devices.title", "Devices and sessions"), "/security/devices", security, <Chip glyph="laptop" color="gray" />),
    r("app-passwords", t("apppw.title", "App passwords"), "/security/app-passwords", security, <Chip glyph="key" color="indigo" />),
    r("agents", t("agents.title", "Connected agents"), "/security/agents", security, <Chip glyph="code" color="blue" />),
    r("appearance", t("general.appearance", "Appearance"), "/general", general, <Chip glyph="contrast" color="indigo" />),
    r("notifications", t("notifications.title", "Notifications"), "/general/notifications", general, <Chip glyph="bell" color="red" />),
    r("alerts", t("notifications.alerts", "Alerts on this computer"), "/general/notifications", t("notifications.title", "Notifications"), <Chip glyph="bell" color="red" />),
    r("storage", t("storage.head", "Storage"), "/account", t("account.title", "Your account"), <Chip glyph="server" color="gray" />),
    r("language", t("general.language", "Language"), "/general/language", general, <Chip glyph="globe" color="blue" />),
  ];
  if (me.admin) {
    const people = t("settings.people", "People & groups");
    const sso = t("settings.sso", "Single sign-on");
    out.push(
      r("groups", t("people.groups", "Groups"), "/people", people, <Chip glyph="people" color="indigo" />),
      r("applications", t("sso.apps", "Applications"), "/sso", sso, <Chip glyph="apps" color="cyan" />),
      r("sites", t("sso.sites", "Protected sites"), "/sso", sso, <Chip glyph="lock" color="cyan" />),
    );
  }
  return out;
}

/** What the field searches: the places, the rows, your apps; people and applications once loaded. */
function useIndex(me: Me, admin: { people: Person[]; apps: Application[] } | null): Hit[] {
  return useMemo(() => {
    const places = placeGroups(!!me.admin).flatMap((g) => g.places).map<Hit>((p) => ({ key: `place-${p.id}`, group: t("settings.title", "Settings"), title: p.label, words: settingsWords(p.id), href: p.path, icon: <span className="hit-icon"><p.icon size={18} /></span> }));
    const apps = (me.apps ?? []).map<Hit>((a) => ({ key: `app-${a.id}`, group: t("settings.apps", "Apps"), title: a.name, sub: a.url.replace(/^https?:\/\//, "").replace(/\/$/, ""), href: a.url, external: true, icon: <AppMark id={a.id} size={28} /> }));
    const sites = (me.sites ?? []).map<Hit>((s) => ({ key: `site-${s.id}`, group: t("settings.apps", "Apps"), title: s.name, sub: s.url.replace(/^https?:\/\//, "").replace(/\/$/, ""), href: s.url, external: true, icon: <AppMark id={s.id} size={28} site /> }));
    const people = (admin?.people ?? []).map<Hit>((p) => ({ key: `person-${p.sub}`, group: t("people.head", "People"), title: p.name, sub: `@${p.username}`, href: `/people/${p.sub}`, icon: <Avatar name={p.name} seed={p.sub} size={28} /> }));
    const applications = (admin?.apps ?? []).map<Hit>((a) => ({
      key: `application-${a.id}`,
      group: a.kind === "proxy" ? t("sso.sites", "Protected sites") : t("sso.apps", "Applications"),
      title: a.name,
      words: a.id,
      href: a.kind === "proxy" ? `/sso/sites/${encodeURIComponent(a.id)}` : `/sso/apps/${encodeURIComponent(a.id)}`,
      icon: <AppMark id={a.id} size={28} site={a.kind === "proxy"} plain={a.kind === "native"} />,
    }));
    return [...places, ...rows(me), ...apps, ...sites, ...people, ...applications];
  }, [me, admin]);
}

/** The hits for a query: a title that starts with it first, then one that contains it, then the line under it. */
function find(index: Hit[], q: string): Hit[] {
  const f = fold(q.trim());
  if (!f) return [];
  const scored: [number, Hit][] = [];
  for (const h of index) {
    const title = fold(h.title);
    const rest = fold(`${h.sub ?? ""} ${h.words ?? ""}`);
    // the row's own words first, then the line under it, then what people call it (a typo forgiven)
    const score = title.startsWith(f) ? 0 : title.split(/\s+/).some((w) => w.startsWith(f)) ? 1 : title.includes(f) ? 2 : rest.includes(f) ? 3 : settingsMatch(q, `${h.title} ${h.sub ?? ""} ${h.words ?? ""}`) ? 4 : -1;
    if (score >= 0) scored.push([score, h]);
  }
  // the groups stay in the index's order, the best matches first within each
  const order = [...new Set(index.map((h) => h.group))];
  return scored
    .sort((a, b) => order.indexOf(a[1].group) - order.indexOf(b[1].group) || a[0] - b[0])
    .map(([, h]) => h)
    .slice(0, 14);
}

/** The search field and its results. `phone`: the header's (it opens focused, its X always shown). */
export function SearchPill({ me, phone = false, onLeave }: { me: Me; phone?: boolean; onLeave?: () => void }) {
  const [q, setQ] = useState("");
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(0);
  const [admin, setAdmin] = useState<{ people: Person[]; apps: Application[] } | null>(null);
  const loading = useRef(false);
  const input = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const id = useId();
  const index = useIndex(me, admin);
  const local = useMemo(() => find(index, q), [index, q]);
  // then what each app found (its own group, under the settings' hits)
  const across = useAppSearch(q);
  const hits = useMemo(
    () => [
      ...local,
      ...across.groups.flatMap((g) =>
        g.items.map<Hit>((it) => ({
          key: `in-${g.app}-${it.id}`,
          group: g.name,
          title: it.title,
          sub: it.subtitle,
          href: it.url,
          external: true,
          icon: it.thumb ? <img className="search-thumb" src={it.thumb} alt="" loading="lazy" onError={(e) => (e.currentTarget.style.visibility = "hidden")} /> : <AppMark id={g.app} size={28} />,
        })),
      ),
    ],
    [local, across.groups],
  );
  const shown = open && q.trim().length > 0;

  // "/" focuses it (the field on screen: the top bar's, or the phone header's)
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && (e.target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName));
      if (e.key === "/" && !typing && !e.metaKey && !e.ctrlKey && !e.altKey && input.current?.offsetParent) {
        e.preventDefault();
        input.current.focus();
      }
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);
  // a click anywhere else closes the results
  useEffect(() => {
    if (!open) return;
    const down = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    addEventListener("pointerdown", down);
    return () => removeEventListener("pointerdown", down);
  }, [open]);

  /** People and applications, for admins, the first time the field is used. */
  function load() {
    if (!me.admin || loading.current) return;
    loading.current = true;
    void Promise.all([call<{ people: Person[] }>("GET", "/api/admin/people"), call<{ apps: Application[] }>("GET", "/api/admin/apps")]).then(([p, a]) => {
      setAdmin({ people: p.ok ? p.data.people : [], apps: a.ok ? a.data.apps : [] });
    });
  }
  function leave() {
    setQ("");
    setOpen(false);
    input.current?.blur();
    onLeave?.();
  }
  function go(h: Hit) {
    setQ("");
    setOpen(false);
    input.current?.blur();
    onLeave?.();
    if (h.external) location.assign(h.href);
    else navigate(h.href);
  }

  const placeholder = me.admin ? t("search.placeholder", "Search settings, apps and people") : t("search.placeholder.member", "Search settings and apps");
  const active = hits.length ? Math.min(at, hits.length - 1) : -1;
  return (
    <div className={`search${phone ? " phone" : ""}`} ref={box}>
      <label className="search-pill pill panel">
        <MagnifyingGlass size={18} />
        <input
          ref={input}
          role="combobox"
          aria-expanded={shown}
          aria-controls={`${id}-list`}
          aria-autocomplete="list"
          aria-activedescendant={shown && active >= 0 ? `${id}-${active}` : undefined}
          autoFocus={phone}
          value={q}
          onFocus={() => {
            load();
            setOpen(true);
          }}
          onChange={(e) => {
            setQ(e.target.value);
            setAt(0);
            setOpen(true);
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              leave();
            } else if (e.key === "ArrowDown" && hits.length) {
              e.preventDefault();
              setAt((active + 1) % hits.length);
            } else if (e.key === "ArrowUp" && hits.length) {
              e.preventDefault();
              setAt((active - 1 + hits.length) % hits.length);
            } else if (e.key === "Enter" && active >= 0) {
              e.preventDefault();
              go(hits[active]);
            }
          }}
          placeholder={placeholder}
          aria-label={placeholder}
          enterKeyHint="go"
          spellCheck={false}
          autoComplete="off"
        />
        {(q || phone) && (
          <button
            type="button"
            className="search-clear"
            onClick={(e) => {
              e.preventDefault();
              if (q && !phone) {
                setQ("");
                input.current?.focus();
              } else leave();
            }}
            aria-label={t("search.clear", "Clear the search")}
          >
            <X size={14} weight="bold" />
          </button>
        )}
        {!q && !phone && <kbd className="hint">/</kbd>}
      </label>
      {shown && (
        <div className="search-pop" id={`${id}-list`} role="listbox" aria-label={placeholder}>
          {hits.length === 0 && across.loading && <p className="search-none">{t("search.looking", "Looking in your apps…")}</p>}
          {hits.length === 0 && !across.loading && <p className="search-none">{t("search.none", "Nothing matches “{q}”.", { q: q.trim() })}</p>}
          {hits.map((h, i) => (
            <div key={h.key} role="presentation">
              {(i === 0 || hits[i - 1].group !== h.group) && <div className="search-group" role="presentation">{h.group}</div>}
              <div
                id={`${id}-${i}`}
                role="option"
                aria-selected={i === active}
                className="search-hit"
                onPointerMove={() => i !== active && setAt(i)}
                onPointerDown={(e) => e.preventDefault()}
                onClick={() => go(h)}
              >
                {h.icon}
                <span className="search-text">
                  <span className="search-title">{h.title}</span>
                  {h.sub && <bdi className="search-sub">{h.sub}</bdi>}
                </span>
              </div>
            </div>
          ))}
          {across.failed.length > 0 && <p className="search-none">{t("search.failed", "Couldn't search {apps}.", { apps: across.failed.map((id) => appName(id) ?? id).join(", ") })}</p>}
        </div>
      )}
    </div>
  );
}
