// The app frame, the same in every OwnWing web app (.claude/skills/ownwing-design/references/app-shell.md),
// drawn for Contacts (Files' shell.tsx is the model): a rounded shell on a darker canvas;
// along the top the brand pill (the mark, the wordmark, the sidebar's toggle) and search, last; a
// sidebar that opens (248px) and closes (a 56px rail): the app's primary action, its places, its
// extras (address books and groups), and you at the foot. Phones get
// a slim header (the brand, a round search button, the avatar), a floating tab bar and a round
// primary button.
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { OWNWING_ID_ACCOUNT, OWNWING_ID_APPS, signOut, type Me } from "./api";
import { ArrowUpRight, Bell, DotsThree, Gear, GridFour, Keyboard, MagnifyingGlass, Plus, SidebarCollapse, SidebarExpand, SignOut, UserCircle, X, type Icon } from "./icons";
import { toggleSidebar, useSidebar } from "./look";
import { BlurText, useSlideIndicator } from "./motion";
import { link, navigate, useLocation } from "./router";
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

/** The app's mark, in colour: the same tile as public/contacts.svg (docs/brand/tools/marks.py; the
 * OwnWing icon style). */
export function Mark({ size = 34 }: { size?: number }) {
  const id = `m${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  return (
    <svg className="mark" viewBox="0 0 120 120" width={size} height={size} aria-hidden>
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#A6B4CA" />
          <stop offset="1" stopColor="#5A6A84" />
        </linearGradient>
      </defs>
      <rect width="120" height="120" rx="28" fill={`url(#${id})`} />
      <path fill="#E2E8F1" d="M92 34 H92 A4 4 0 0 1 96 38 V42 A4 4 0 0 1 92 46 H92 A4 4 0 0 1 88 42 V38 A4 4 0 0 1 92 34 Z M92 54 H92 A4 4 0 0 1 96 58 V62 A4 4 0 0 1 92 66 H92 A4 4 0 0 1 88 62 V58 A4 4 0 0 1 92 54 Z M92 74 H92 A4 4 0 0 1 96 78 V82 A4 4 0 0 1 92 86 H92 A4 4 0 0 1 88 82 V78 A4 4 0 0 1 92 74 Z" />
      <path fill="#FFFFFF" fillRule="evenodd" d="M36 24 H72 A12 12 0 0 1 84 36 V84 A12 12 0 0 1 72 96 H36 A12 12 0 0 1 24 84 V36 A12 12 0 0 1 36 24 Z M44 48 A10 10 0 1 0 64 48 A10 10 0 1 0 44 48 Z M37 80 A17 17 0 0 1 71 80 V82 A3 3 0 0 1 68 85 H40 A3 3 0 0 1 37 82 Z" />
    </svg>
  );
}

/** The app's name: a product name, the same in every language. */
export const appName = "Contacts";

const isOn = (path: string, p: Place) => p.match?.(path) ?? (p.path === "/" ? path === "/" : path === p.path || path.startsWith(`${p.path}/`));
export const activeOf = (path: string, places: Place[]) => places.find((p) => isOn(path.split("?")[0], p))?.path ?? "";

/** The search field: the top bar's, last on the line; on phones, the header's while on /search. It filters
 *  the list as you type (`q` in the address, which the list reads). */
export function SearchPill({ placeholder, phone = false }: { placeholder: string; phone?: boolean }) {
  const path = useLocation();
  const fromUrl = new URLSearchParams(path.split("?")[1] ?? "").get("q") ?? "";
  const [q, setQ] = useState(fromUrl);
  const input = useRef<HTMLInputElement>(null);
  const [seen, setSeen] = useState(fromUrl);
  if (seen !== fromUrl) {
    setSeen(fromUrl);
    if (fromUrl !== q.trim()) setQ(fromUrl);
  }
  useEffect(() => {
    const f = () => input.current?.offsetParent && input.current.focus();
    addEventListener("ct:search", f);
    return () => removeEventListener("ct:search", f);
  }, []);
  useEffect(() => {
    const next = q.trim();
    if (next === fromUrl) return;
    const timer = setTimeout(() => {
      const u = new URL(location.href);
      if (next) u.searchParams.set("q", next);
      else u.searchParams.delete("q");
      navigate(u.pathname + u.search, { replace: true });
    }, 140);
    return () => clearTimeout(timer);
  }, [q, fromUrl]);
  const clear = () => {
    setQ("");
    if (phone && location.pathname === "/search") navigate("/", { replace: true });
  };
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
            clear();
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
            clear();
          }}
          aria-label={t("contacts.shell.search_clear", "Clear the search")}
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

function TopBar({ search }: { search: string }) {
  const open = useSidebar() === "open";
  const label = open ? t("contacts.shell.sidebar_hide", "Hide the sidebar") : t("contacts.shell.sidebar_show", "Show the sidebar");
  const Toggle = open ? SidebarCollapse : SidebarExpand;
  return (
    <header className="top">
      <div className="logo-pill pill panel">
        <a href="/" className="brand" onClick={(e) => link(e, "/")} aria-label={t("contacts.shell.home", "{app}, home", { app: appName })}>
          <Mark size={30} />
          <span className="wordmark">{appName}</span>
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
  /** the primary action: New contact */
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

export function Shell({ me, primary, side, tabs, search, shortcuts, children }: ShellProps) {
  const open = useSidebar() === "open";
  const { ref, peek } = useSidebarPeek(open);
  const showKeys = () => openDialog(t("contacts.shell.shortcuts", "Keyboard shortcuts"), () => <Shortcuts list={shortcuts} />, { wide: true });
  useEffect(() => {
    addEventListener("ct:shortcuts", showKeys);
    return () => removeEventListener("ct:shortcuts", showKeys);
  });
  return (
    <>
      <div className="frame-edge" aria-hidden />
      <TopBar search={search} />
      <aside ref={ref} className="side" id="sidebar" data-peek={peek || undefined}>
        <button className="new-pill pill pressable" onClick={primary.run} aria-label={primary.label} title={primary.label}>
          <Plus size={20} weight="bold" /> <span className="new-label">{primary.label}</span>
        </button>
        <div className="side-scroll">{side(open || peek)}</div>
        <div className="side-foot">
          <UserMenu me={me} onShortcuts={showKeys} side />
        </div>
      </aside>
      <MobileTop me={me} search={search} onShortcuts={showKeys} />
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
  const named = t("contacts.shell.account_named", "Your account: {name}", { name: me.person.name });
  const newTab = t("contacts.shell.new_tab", "Opens in a new tab");
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        {!side ? (
          <button className="avatar-btn pressable" aria-label={named}>
            <span className="avatar">{initials(me.person)}</span>
          </button>
        ) : (
          <button className="user-pill pill panel pressable" aria-label={named} title={t("contacts.shell.account", "Your account")}>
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
            <Gear size={17} /> {t("contacts.shell.settings", "Settings")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={onShortcuts}>
            <Keyboard size={17} /> {t("contacts.shell.shortcuts", "Keyboard shortcuts")} <kbd>?</kbd>
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={openAccount}>
            <UserCircle size={17} /> {t("contacts.shell.ownwing_account", "Your OwnWing account")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={newTab} />
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => void window.open(OWNWING_ID_APPS, "_blank", "noopener")}>
            <GridFour size={17} /> {t("contacts.shell.all_apps", "All apps")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={newTab} />
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={signOut}>
            <SignOut size={17} /> {t("contacts.shell.sign_out", "Sign out")}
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
    <button className="m-bell round panel pressable" onClick={() => navigate("/notifications")} aria-label={n ? t("contacts.notify.bell_unread", "Notifications, {count} unread", { count: n }) : t("contacts.notify.title", "Notifications")}>
      <Bell size={20} />
      {n > 0 && <span className="bell-badge figures">{n > 99 ? "99+" : n}</span>}
    </button>
  );
}

function MobileTop({ me, search, onShortcuts }: { me: Me; search: string; onShortcuts: () => void }) {
  const onSearch = useLocation().startsWith("/search");
  return (
    <header className="mobile-top">
      {onSearch ? (
        <SearchPill placeholder={search} phone />
      ) : (
        <>
          <a href="/" className="m-logo pill panel" onClick={(e) => link(e, "/")} aria-label={t("contacts.shell.home", "{app}, home", { app: appName })}>
            <Mark size={28} />
            <span className="wordmark">{appName}</span>
          </a>
          <button className="m-search round panel pressable" onClick={() => navigate("/search")} aria-label={t("contacts.shell.search", "Search")}>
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
    <nav className="tab-bar pill panel" aria-label={t("contacts.shell.places", "Places")}>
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
        <button className={className} aria-label={label ?? t("contacts.shell.more", "More")}>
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
