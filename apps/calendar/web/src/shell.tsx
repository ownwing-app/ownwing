// The app frame, the same in every OwnWing web app (.claude/skills/ownwing-design/references/app-shell.md),
// drawn for Calendar and Reminders (Files' shell.tsx is the model): a rounded shell on a darker canvas;
// along the top the brand pill (the mark, the wordmark, the sidebar's toggle) and search, last; a
// sidebar that opens (248px) and closes (a 56px rail): the app's primary action, its places, its
// extras (the mini month and calendars, or the smart lists and lists), and you at the foot. Phones get
// a slim header (the brand, a round search button, the avatar), a floating tab bar and a round
// primary button.
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { OWNWING_ID_ACCOUNT, OWNWING_ID_APPS, signOut, type AppName, type Me } from "./api";
import { ArrowUpRight, Bell, DotsThree, Gear, GridFour, Keyboard, MagnifyingGlass, Plus, SidebarCollapse, SidebarExpand, SignOut, UserCircle, X, type Icon } from "./icons";
import { toggleSidebar, useSidebar } from "./look";
import { BlurText, useSlideIndicator } from "./motion";
import { link, leaveSearch, navigate, useLocation } from "./router";
import { openDialog } from "./ui";
import { dir, rtl, t } from "./i18n";
import { useUnread } from "./notifications";

export interface Place {
  path: string;
  label: string;
  icon: Icon;
  count?: number;
  /** the place is open for these paths too */
  match?: (path: string) => boolean;
}

/** The app's mark, in colour: the same tile as public/calendar.svg and public/reminders.svg
 * (docs/brand/tools/marks.py; the OwnWing icon style). */
export function Mark({ app, size = 34 }: { app: AppName; size?: number }) {
  const id = `m${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  if (app === "reminders")
    return (
      <svg className="mark" viewBox="0 0 120 120" width={size} height={size} aria-hidden>
        <defs>
          <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#4FD8C4" />
            <stop offset="1" stopColor="#0FA394" />
          </linearGradient>
        </defs>
        <rect width="120" height="120" rx="28" fill={`url(#${id})`} />
        <path fill="#CDF5EF" fillRule="evenodd" d="M25 35 A11 11 0 1 0 47 35 A11 11 0 1 0 25 35 Z M29.586 36.914 L33.086 40.414 A2 2 0 0 0 35.962 40.365 L42.962 32.865 A2 2 0 0 0 40.038 30.135 L34.45 36.122 L32.414 34.086 A2 2 0 0 0 29.586 36.914 Z" />
        <path fill="#FFFFFF" fillRule="evenodd" d="M61 30 H91 A5 5 0 0 1 96 35 V35 A5 5 0 0 1 91 40 H61 A5 5 0 0 1 56 35 V35 A5 5 0 0 1 61 30 Z M25 60 A11 11 0 1 0 47 60 A11 11 0 1 0 25 60 Z M31 60 A5 5 0 1 0 41 60 A5 5 0 1 0 31 60 Z M61 55 H91 A5 5 0 0 1 96 60 V60 A5 5 0 0 1 91 65 H61 A5 5 0 0 1 56 60 V60 A5 5 0 0 1 61 55 Z M25 85 A11 11 0 1 0 47 85 A11 11 0 1 0 25 85 Z M31 85 A5 5 0 1 0 41 85 A5 5 0 1 0 31 85 Z M61 80 H79 A5 5 0 0 1 84 85 V85 A5 5 0 0 1 79 90 H61 A5 5 0 0 1 56 85 V85 A5 5 0 0 1 61 80 Z" />
      </svg>
    );
  return (
    <svg className="mark" viewBox="0 0 120 120" width={size} height={size} aria-hidden>
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#FF7A6B" />
          <stop offset="1" stopColor="#E5383B" />
        </linearGradient>
      </defs>
      <rect width="120" height="120" rx="28" fill={`url(#${id})`} />
      <path fill="#FFDAD5" d="M26 49 V43 A12 12 0 0 1 38 31 H39 V36 A7 7 0 0 0 53 36 V31 H67 V36 A7 7 0 0 0 81 36 V31 H82 A12 12 0 0 1 94 43 V49 Z" />
      <path fill="#FFFFFF" d="M42 26 A4 4 0 0 1 50 26 V36 A4 4 0 0 1 42 36 Z M70 26 A4 4 0 0 1 78 26 V36 A4 4 0 0 1 70 36 Z" />
      <path fill="#FFFFFF" fillRule="evenodd" d="M26 53 H94 V85 A12 12 0 0 1 82 97 H38 A12 12 0 0 1 26 85 Z M38 62 H44 A3 3 0 0 1 47 65 V69 A3 3 0 0 1 44 72 H38 A3 3 0 0 1 35 69 V65 A3 3 0 0 1 38 62 Z M57 62 H63 A3 3 0 0 1 66 65 V69 A3 3 0 0 1 63 72 H57 A3 3 0 0 1 54 69 V65 A3 3 0 0 1 57 62 Z M38 78 H44 A3 3 0 0 1 47 81 V85 A3 3 0 0 1 44 88 H38 A3 3 0 0 1 35 85 V81 A3 3 0 0 1 38 78 Z M57 78 H63 A3 3 0 0 1 66 81 V85 A3 3 0 0 1 63 88 H57 A3 3 0 0 1 54 85 V81 A3 3 0 0 1 57 78 Z M76 78 H82 A3 3 0 0 1 85 81 V85 A3 3 0 0 1 82 88 H76 A3 3 0 0 1 73 85 V81 A3 3 0 0 1 76 78 Z M72 67 A7 7 0 1 0 86 67 A7 7 0 1 0 72 67 Z" />
    </svg>
  );
}

/** The app's name: a product name, the same in every language. */
export const appName = (app: AppName) => (app === "reminders" ? "Reminders" : "Calendar");

const isOn = (path: string, p: Place) => p.match?.(path) ?? (p.path === "/" ? path === "/" : path === p.path || path.startsWith(`${p.path}/`));
export const activeOf = (path: string, places: Place[]) => places.find((p) => isOn(path.split("?")[0], p))?.path ?? "";

/** The search field: the top bar's, last on the line; on phones, the header's while on /search. */
export function SearchPill({ placeholder, phone = false }: { placeholder: string; phone?: boolean }) {
  const path = useLocation();
  const onSearch = path.startsWith("/search");
  const [q, setQ] = useState(onSearch ? (new URLSearchParams(path.split("?")[1] ?? "").get("q") ?? "") : "");
  const input = useRef<HTMLInputElement>(null);
  const [wasOn, setWasOn] = useState(onSearch);
  if (wasOn !== onSearch) {
    setWasOn(onSearch);
    if (!onSearch) setQ("");
  }
  useEffect(() => {
    const f = () => input.current?.offsetParent && input.current.focus();
    addEventListener("cal:search", f);
    return () => removeEventListener("cal:search", f);
  }, []);
  useEffect(() => {
    if (!q.trim()) return;
    const timer = setTimeout(() => navigate(`/search?${new URLSearchParams({ q: q.trim() })}`), 220);
    return () => clearTimeout(timer);
  }, [q]);
  return (
    <label className="search-pill pill panel">
      <MagnifyingGlass size={18} />
      <input
        ref={input}
        autoFocus={phone && !q}
        value={q}
        onChange={(e) => setQ(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            setQ("");
            leaveSearch();
            input.current?.blur();
          }
        }}
        placeholder={placeholder}
        aria-label={placeholder}
        enterKeyHint="search"
      />
      {(q || phone) && (
        <button
          className="search-clear"
          onClick={(e) => {
            e.preventDefault();
            setQ("");
            leaveSearch();
          }}
          aria-label={t("calendar.shell.search_clear", "Clear the search")}
        >
          <X size={14} weight="bold" />
        </button>
      )}
      {!q && <kbd className="hint">/</kbd>}
    </label>
  );
}

/** The first letters of the first and last names, else the username's first letter. */
export function initials(p: { name: string; username?: string }) {
  const words = p.name.split(/\s+/).filter(Boolean);
  const picked = words.length > 1 ? [words[0], words[words.length - 1]] : words;
  const letters = picked.map((w) => [...w][0]!.toUpperCase()).join("");
  return letters || [...(p.username ?? "")][0]?.toUpperCase() || "?";
}

function TopBar({ app, search }: { app: AppName; search: string }) {
  const open = useSidebar() === "open";
  const label = open ? t("calendar.shell.sidebar_hide", "Hide the sidebar") : t("calendar.shell.sidebar_show", "Show the sidebar");
  const Toggle = open ? SidebarCollapse : SidebarExpand;
  return (
    <header className="top">
      <div className="logo-pill pill panel">
        <a href="/" className="brand" onClick={(e) => link(e, "/")} aria-label={t("calendar.shell.home", "{app}, home", { app: appName(app) })}>
          <Mark app={app} size={30} />
          <span className="wordmark">{appName(app)}</span>
        </a>
        <button className="side-toggle pressable" onClick={toggleSidebar} aria-expanded={open} aria-controls="sidebar" aria-label={label} title={label}>
          <Toggle size={20} />
        </button>
      </div>
      <SearchPill placeholder={search} />
    </header>
  );
}

/** A peek while closed (app-shell.md, as in Files): resting a pointer on the rail for 150 ms, or keyboard
 *  focus entering it, opens it over the page; it closes 250 ms after the pointer leaves. */
function useSidebarPeek(open: boolean) {
  const ref = useRef<HTMLElement>(null);
  const [peek, setPeek] = useState(false);
  useEffect(() => {
    const side = ref.current;
    if (!side || open) return;
    const canPeek = () => innerWidth >= 768 && matchMedia("(hover: hover) and (pointer: fine)").matches;
    let shown = false;
    let timer = 0;
    let hovered = false;
    let keyed = false;
    let quiet = false;
    const menuOpen = () => !!side.querySelector('[aria-expanded="true"]');
    const show = (next: boolean) => {
      clearTimeout(timer);
      if (next === shown) return;
      shown = next;
      setPeek(next);
    };
    const idle = () => !hovered && !keyed && !menuOpen();
    const closeSoon = () => {
      clearTimeout(timer);
      if (shown) timer = window.setTimeout(() => idle() && show(false), 250);
    };
    const enter = (e: PointerEvent) => {
      if (e.pointerType !== "mouse" || !canPeek()) return;
      hovered = true;
      quiet = false;
      clearTimeout(timer);
      if (!shown) timer = window.setTimeout(() => show(true), 150);
    };
    const leave = (e: PointerEvent) => {
      if (e.pointerType !== "mouse") return;
      hovered = false;
      quiet = false;
      clearTimeout(timer);
      if (idle()) closeSoon();
    };
    const focusIn = (e: FocusEvent) => {
      if (!(e.target instanceof HTMLElement) || !e.target.matches(":focus-visible") || !canPeek()) return;
      keyed = true;
      if (!quiet) show(true);
    };
    const focusOut = (e: FocusEvent) => {
      if (e.relatedTarget instanceof Node && side.contains(e.relatedTarget)) return;
      keyed = false;
      quiet = false;
      if (idle()) show(false);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !shown || menuOpen()) return;
      quiet = true;
      show(false);
    };
    const chose = (e: MouseEvent) => {
      if (!shown || !(e.target instanceof Element) || !e.target.closest("a[href]")) return;
      quiet = true;
      show(false);
    };
    const menus = new MutationObserver(() => {
      if (!menuOpen()) {
        hovered = side.matches(":hover");
        closeSoon();
      }
    });
    menus.observe(side, { subtree: true, attributes: true, attributeFilter: ["aria-expanded"] });
    side.addEventListener("pointerenter", enter);
    side.addEventListener("pointerleave", leave);
    side.addEventListener("focusin", focusIn);
    side.addEventListener("focusout", focusOut);
    side.addEventListener("click", chose);
    document.addEventListener("keydown", key);
    return () => {
      clearTimeout(timer);
      menus.disconnect();
      side.removeEventListener("pointerenter", enter);
      side.removeEventListener("pointerleave", leave);
      side.removeEventListener("focusin", focusIn);
      side.removeEventListener("focusout", focusOut);
      side.removeEventListener("click", chose);
      document.removeEventListener("keydown", key);
      setPeek(false);
    };
  }, [open]);
  return { ref, peek: peek && !open };
}

/** The places as a card of items under a sliding black pill. */
export function SideNav({ places, label, shown }: { places: Place[]; label: string; shown: boolean }) {
  const path = useLocation();
  const active = activeOf(path, places);
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  return (
    <nav className="side-nav panel" aria-label={label}>
      <div className="slide-col" ref={container} data-slide>
        <span className="slide-ind" ref={indicator} />
        {places.map((s) => (
          <a
            key={s.path}
            href={s.path}
            className="side-item"
            data-active={active === s.path}
            aria-current={active === s.path ? "page" : undefined}
            onClick={(e) => link(e, s.path)}
            title={shown ? undefined : s.label}
          >
            <s.icon size={20} weight={active === s.path ? "fill" : "regular"} />
            <span className="side-label">{s.label}</span>
            {!!s.count && <span className="side-count figures">{s.count > 99 ? "99+" : s.count}</span>}
          </a>
        ))}
      </div>
    </nav>
  );
}

export interface ShellProps {
  me: Me;
  app: AppName;
  /** the primary action: New event, New reminder */
  primary: { label: string; run: () => void };
  /** the sidebar's places and extras; `shown`: open or peeking (labels showing) */
  side: (shown: boolean) => ReactNode;
  /** the phone's tab bar */
  tabs: Place[];
  search: string;
  /** the app's keyboard shortcuts: [keys, what they do] */
  shortcuts: [string[], string][];
  children: ReactNode;
}

export function Shell({ me, app, primary, side, tabs, search, shortcuts, children }: ShellProps) {
  const open = useSidebar() === "open";
  const { ref, peek } = useSidebarPeek(open);
  const showKeys = () => openDialog(t("calendar.shell.shortcuts", "Keyboard shortcuts"), () => <Shortcuts list={shortcuts} />, { wide: true });
  useEffect(() => {
    addEventListener("cal:shortcuts", showKeys);
    return () => removeEventListener("cal:shortcuts", showKeys);
  });
  return (
    <>
      <div className="frame-edge" aria-hidden />
      <TopBar app={app} search={search} />
      <aside ref={ref} className="side" id="sidebar" data-peek={peek || undefined}>
        <button className="new-pill pill pressable" onClick={primary.run} aria-label={primary.label} title={primary.label}>
          <Plus size={20} weight="bold" /> <span className="new-label">{primary.label}</span>
        </button>
        <div className="side-scroll">{side(open || peek)}</div>
        <div className="side-foot">
          <UserMenu me={me} onShortcuts={showKeys} side />
        </div>
      </aside>
      <MobileTop me={me} app={app} search={search} onShortcuts={showKeys} />
      <main className="page-area">{children}</main>
      <TabBar tabs={tabs} />
      <div className="fab-wrap">
        <button className="fab pressable" onClick={primary.run} aria-label={primary.label}>
          <Plus size={26} weight="bold" />
        </button>
      </div>
    </>
  );
}

function Shortcuts({ list }: { list: [string[], string][] }) {
  return (
    <dl className="keys">
      {list.map(([keys, what]) => (
        <div key={what}>
          <dt>
            {keys.map((k) => (
              <kbd key={k}>{k}</kbd>
            ))}
          </dt>
          <dd>{what}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The avatar menu, the same in every OwnWing app and on the iPhone: who you are, Settings, the keyboard
 *  shortcuts, Your OwnWing account and All apps (new tabs), Sign out. */
function UserMenu({ me, side = false, onShortcuts }: { me: Me; side?: boolean; onShortcuts: () => void }) {
  const named = t("calendar.shell.account_named", "Your account: {name}", { name: me.person.name });
  const newTab = t("calendar.shell.new_tab", "Opens in a new tab");
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        {!side ? (
          <button className="avatar-btn pressable" aria-label={named}>
            <span className="avatar">{initials(me.person)}</span>
          </button>
        ) : (
          <button className="user-pill pill panel pressable" aria-label={named} title={t("calendar.shell.account", "Your account")}>
            <span className="avatar">{initials(me.person)}</span>
            <span className="user-text">
              <span className="user-name">{me.person.name}</span>
              <bdi className="user-handle" dir="ltr">
                @{me.person.username}
              </bdi>
            </span>
          </button>
        )}
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu account-menu" side={side ? (rtl() ? "left" : "right") : "bottom"} align="end" sideOffset={side ? 14 : 8} collisionPadding={12}>
          <div className="menu-head">
            <strong>{me.person.name}</strong>
            <bdi className="muted" dir="ltr">
              @{me.person.username}
            </bdi>
          </div>
          <Dropdown.Item className="menu-item" onSelect={() => navigate("/settings")}>
            <Gear size={17} /> {t("calendar.shell.settings", "Settings")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={onShortcuts}>
            <Keyboard size={17} /> {t("calendar.shell.shortcuts", "Keyboard shortcuts")} <kbd>?</kbd>
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={openAccount}>
            <UserCircle size={17} /> {t("calendar.shell.ownwing_account", "Your OwnWing account")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={newTab} />
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => void window.open(OWNWING_ID_APPS, "_blank", "noopener")}>
            <GridFour size={17} /> {t("calendar.shell.all_apps", "All apps")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={newTab} />
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={signOut}>
            <SignOut size={17} /> {t("calendar.shell.sign_out", "Sign out")}
          </Dropdown.Item>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

/** Your OwnWing account (light or dark, passkeys, devices), in a new tab, through this app's server. */
export const openAccount = () => void window.open(OWNWING_ID_ACCOUNT, "_blank", "noopener");


/** The phone header's bell: this app's Notifications, with the unread count (the sidebar is not there). */
function BellButton() {
  const n = useUnread();
  return (
    <button className="m-bell round panel pressable" onClick={() => navigate("/notifications")} aria-label={n ? t("calendar.notify.bell_unread", "Notifications, {count} unread", { count: n }) : t("calendar.notify.title", "Notifications")}>
      <Bell size={20} />
      {n > 0 && <span className="bell-badge figures">{n > 99 ? "99+" : n}</span>}
    </button>
  );
}

function MobileTop({ me, app, search, onShortcuts }: { me: Me; app: AppName; search: string; onShortcuts: () => void }) {
  const onSearch = useLocation().startsWith("/search");
  return (
    <header className="mobile-top">
      {onSearch ? (
        <SearchPill placeholder={search} phone />
      ) : (
        <>
          <a href="/" className="m-logo pill panel" onClick={(e) => link(e, "/")} aria-label={t("calendar.shell.home", "{app}, home", { app: appName(app) })}>
            <Mark app={app} size={28} />
            <span className="wordmark">{appName(app)}</span>
          </a>
          <button className="m-search round panel pressable" onClick={() => navigate("/search")} aria-label={t("calendar.shell.search", "Search")}>
            <MagnifyingGlass size={20} />
          </button>
          <BellButton />
        </>
      )}
      <UserMenu me={me} onShortcuts={onShortcuts} />
    </header>
  );
}

function TabBar({ tabs }: { tabs: Place[] }) {
  const path = useLocation();
  const active = activeOf(path, tabs);
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  return (
    <nav className="tab-bar pill panel" aria-label={t("calendar.shell.places", "Places")}>
      <div className="slide-row" ref={container} data-slide>
        <span className="slide-ind" ref={indicator} />
        {tabs.map((s) => (
          <a key={s.path} href={s.path} className="tab" data-active={active === s.path} aria-current={active === s.path ? "page" : undefined} onClick={(e) => link(e, s.path)} aria-label={s.label}>
            <s.icon size={22} weight={active === s.path ? "fill" : "regular"} />
            {active === s.path && <span className="tab-label">{s.label}</span>}
          </a>
        ))}
      </div>
    </nav>
  );
}

/** A page's title row: an optional line above, the title rising out of a blur, tools at the end. */
export function PageHead({ kicker, title, sub, tools, color }: { kicker?: ReactNode; title: string; sub?: ReactNode; tools?: ReactNode; color?: string }) {
  return (
    <div className="page-head">
      <div className="page-head-text">
        {kicker && <div className="kicker">{kicker}</div>}
        <span style={color ? { color } : undefined}>
          <BlurText as="h1" className="page-title" text={title} />
        </span>
        {sub && <p className="page-sub">{sub}</p>}
      </div>
      {tools && <div className="page-tools">{tools}</div>}
    </div>
  );
}

/** A round "…" button opening a menu of `children` (Dropdown items). */
export function MoreButton({ children, label, className = "tool-btn round panel" }: { children: ReactNode; label?: string; className?: string }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        <button className={className} aria-label={label ?? t("calendar.shell.more", "More")}>
          <DotsThree size={20} weight="bold" />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu" align="end" sideOffset={8} collisionPadding={12}>
          {children}
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

export { Dropdown };
