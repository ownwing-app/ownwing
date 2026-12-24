// The room, the same in every OwnWing web app (.claude/skills/ownwing-design/references/app-shell.md): the page is
// painted in Photos' colour; along the top its icon and name, search and the bell; a sidebar on the paint with every
// place, in the iPhone's groups, that opens with labels or closes to a rail, you at its foot; the title on the paint
// and one sheet under it. Phones get a slim header and a floating ink bar with the open place as a drop of colour.
// Settings and Sign out are in the account menu; light or dark is the person's OwnWing setting
// (packages/contracts/auth § Light or dark).
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { createPortal } from "react-dom";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import {
  Aperture, Archive, ArrowUp, ArrowUpRight, Bell, Cards, Check, DotsThree, FilmStrip, FolderSimple, GearSix, GridFour, Heart, House, Images,
  Lock, MagnifyingGlass, MapTrifold, Memories, Paw, SidebarCollapse, SidebarExpand, SignOut, SquaresFour, Trash, Tray, User, UserCircle, X, type Icon } from "./icons";
import type { Status } from "./api";
import { leaveSearch, link, navigate } from "./router";
import { num } from "./format";
import { unreadLabel, useUnread } from "./notifications";
import { t, tr } from "./i18n";
import { RiseText, reduced, transition, useSlideIndicator } from "./motion";

/** OwnWing: the account (passcode, passkeys, devices, light or dark), through Photos' server, which knows its address. */
export const OWNWING_ID_ACCOUNT = "/auth/account";
/** OwnWing's launcher, every app this person may open (All apps), through Photos' server. */
export const OWNWING_ID_APPS = "/auth/apps";

/* ---------- appearance: the person's light or dark (OwnWing) and Photos' accent ---------- */

/** The colours a person can give the room (tokens.css, `data-accent`), drawn as each one's bright piece. Pink is
 *  Photos' own: no attribute. */
export const ACCENTS = [
  { id: "pink", swatch: "#FF7FA8" },
  { id: "blue", swatch: "#5B8CFF" },
  { id: "violet", swatch: "#9A7BFF" },
  { id: "orchid", swatch: "#D986EA" },
  { id: "coral", swatch: "#FF6152" },
  { id: "orange", swatch: "#FF9A3D" },
  { id: "lime", swatch: "#A3D43B" },
  { id: "green", swatch: "#2DBE8D" },
  { id: "teal", swatch: "#17B8C4" },
  { id: "steel", swatch: "#8FA9CC" },
] as const;
/** The accent's name, in the page's language. */
const accentName = (id: Accent): string =>
  ({
    pink: t("photos.accent.pink", "Pink"),
    blue: t("photos.accent.blue", "Blue"),
    violet: t("photos.accent.violet", "Violet"),
    orchid: t("photos.accent.orchid", "Orchid"),
    coral: t("photos.accent.coral", "Coral"),
    orange: t("photos.accent.orange", "Orange"),
    lime: t("photos.accent.lime", "Lime"),
    green: t("photos.accent.green", "Green"),
    teal: t("photos.accent.teal", "Teal"),
    steel: t("photos.accent.steel", "Steel"),
  })[id];
type Accent = (typeof ACCENTS)[number]["id"];
export type Theme = "system" | "light" | "dark";
type Look = { theme: Theme; accent: Accent };

/** This browser's copy of the person's light or dark, so the first paint is right (index.html). */
const THEME_KEY = "ownwing-theme";

const read = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const write = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* private mode: the choice lasts for this visit */
  }
};
const asTheme = (t: string | null | undefined): Theme => (t === "light" || t === "dark" ? t : "system");

const lookListeners = new Set<() => void>();
let look: Look = (() => {
  const a = read("photos-accent");
  return { theme: asTheme(read(THEME_KEY)), accent: ACCENTS.some((x) => x.id === a) ? (a as Accent) : "pink" };
})();
/** The browser's own bar takes the colour of the room's paint. */
function paintBar() {
  const paint = getComputedStyle(document.documentElement).backgroundColor;
  document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]').forEach((el) => {
    el.media = "all";
    el.content = paint;
  });
}
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", paintBar);

function applyLook(l: Look) {
  const root = document.documentElement;
  if (l.theme === "system") delete root.dataset.theme;
  else root.dataset.theme = l.theme;
  if (l.accent === "pink") delete root.dataset.accent;
  else root.dataset.accent = l.accent;
  paintBar();
}
applyLook(look);

const commitLook = (next: Look) => {
  look = next;
  write("photos-accent", next.accent);
  applyLook(next);
  lookListeners.forEach((l) => l());
};

/** The person's light or dark as Photos' server has it (from OwnWing): kept for the next first
 *  paint, and applied now if this browser's copy was out of date. */
export function setTheme(theme: string | null | undefined) {
  const t = asTheme(theme);
  write(THEME_KEY, t);
  if (t !== look.theme) transition(() => commitLook({ ...look, theme: t }));
}

export function useLook() {
  const l = useSyncExternalStore(
    (fn) => {
      lookListeners.add(fn);
      return () => lookListeners.delete(fn);
    },
    () => look,
  );
  return {
    ...l,
    setAccent: (accent: Accent) => accent !== look.accent && transition(() => commitLook({ ...look, accent })),
  };
}

/* ---------- navigation: the same places, in the same groups, as on the iPhone ---------- */

type Place = { path: string; label: string; icon: Icon };

/** The four main places: the sidebar's first group (untitled), the phone's tabs (then More). */
const tabs = (): readonly Place[] => [
  { path: "/", label: t("photos.nav.home", "Home"), icon: House },
  { path: "/library", label: t("photos.nav.library", "Library"), icon: SquaresFour },
  { path: "/memories", label: t("photos.nav.memories", "Memories"), icon: Memories },
  { path: "/people", label: t("photos.nav.people", "People"), icon: UserCircle },
];

/** Every other place, grouped as in the iPhone's More: the sidebar's titled groups, the phone's More sheet. */
const moreGroups = (): readonly { title: string; places: readonly Place[] }[] => [
  {
    title: t("photos.nav.group_library", "Library"),
    places: [
      { path: "/favorites", label: t("photos.nav.favorites", "Favorites"), icon: Heart },
      { path: "/albums", label: t("photos.nav.albums", "Albums"), icon: Images },
      { path: "/folders", label: t("photos.nav.folders", "Folders"), icon: FolderSimple },
      { path: "/videos", label: t("photos.nav.videos", "Videos"), icon: FilmStrip },
      { path: "/live", label: t("photos.nav.live", "Live Photos"), icon: Aperture },
      { path: "/private", label: t("photos.nav.private", "Private"), icon: Lock },
    ],
  },
  {
    title: t("photos.nav.group_discover", "Discover"),
    places: [
      { path: "/places", label: t("photos.nav.places", "Places"), icon: MapTrifold },
      { path: "/pets", label: t("photos.nav.pets", "Pets"), icon: Paw },
    ],
  },
  {
    title: t("photos.nav.group_tidy", "Tidy up"),
    places: [
      { path: "/desk", label: t("photos.nav.desk", "Desk"), icon: Tray },
      { path: "/similar", label: t("photos.nav.similar", "Similar"), icon: Cards },
      { path: "/archive", label: t("photos.nav.archive", "Archive"), icon: Archive },
      { path: "/trash", label: t("photos.nav.trash", "Trash"), icon: Trash },
    ],
  },
  { title: t("photos.nav.group_backup", "Backup"), places: [{ path: "/backup", label: t("photos.nav.backup", "Backup"), icon: ArrowUp }] },
];
const morePlaces = () => moreGroups().flatMap((g) => g.places);

const isOn = (path: string, p: string) => (p === "/" ? path === "/" : path === p || path.startsWith(`${p}/`));
const activeOf = (path: string, list: readonly { path: string }[]) => list.find((s) => isOn(path, s.path))?.path ?? "";

/** Photos' icon (docs/brand/system: the generator writes it). */
export function Mark({ size = 34 }: { size?: number }) {
  return <img className="mark" src="/icons/icon.svg" width={size} height={size} alt="" />;
}

/** Who is signed in, as `/api/session` says (from their OwnWing token). */
export interface Account {
  name: string | null;
  username: string | null;
}

/* ---------- the sidebar: open (icons and labels) or closed (a rail of icons) ---------- */

/** This browser's choice, also read by index.html so the first paint has the right width. */
const SIDEBAR_KEY = "ownwing-sidebar";
type SideState = "open" | "closed";
const sideListeners = new Set<() => void>();
const sideNow = (): SideState => (document.documentElement.dataset.sidebar === "closed" ? "closed" : "open");

/** The sidebar's width is about to change (opening, closing, a peek): sliding indicators follow the
 *  items while it moves and measure again once it has settled. */
function followWidth() {
  const root = document.documentElement;
  const side = document.getElementById("sidebar");
  const settled = () => window.dispatchEvent(new Event("photos:sidebar-settled"));
  if (side && !reduced() && innerWidth >= 768) {
    root.dataset.sidebarMoving = "";
    let timer = 0;
    const done = () => {
      clearTimeout(timer);
      side.removeEventListener("transitionend", onEnd);
      delete root.dataset.sidebarMoving;
      settled();
    };
    const onEnd = (e: TransitionEvent) => {
      if (e.target === side && e.propertyName === "width") done();
    };
    side.addEventListener("transitionend", onEnd);
    timer = window.setTimeout(done, 400);
  } else requestAnimationFrame(settled);
}

function setSidebar(next: SideState, remember: boolean) {
  const root = document.documentElement;
  if (remember) write(SIDEBAR_KEY, next);
  if (sideNow() === next && root.dataset.sidebar) return;
  // the width, the page's padding and the labels move together (app.css)
  followWidth();
  root.dataset.sidebar = next;
  sideListeners.forEach((l) => l());
}
const toggleSidebar = () => setSidebar(sideNow() === "open" ? "closed" : "open", true);

// with no choice made yet, the sidebar follows the window: open from 1100 px, closed below
matchMedia("(min-width: 1100px)").addEventListener("change", (e) => {
  if (!read(SIDEBAR_KEY)) setSidebar(e.matches ? "open" : "closed", false);
});

function useSidebar() {
  return useSyncExternalStore(
    (fn) => {
      sideListeners.add(fn);
      return () => sideListeners.delete(fn);
    },
    sideNow,
  );
}

/** A peek while closed (app-shell.md): resting a pointer on the rail for 150 ms, or keyboard focus
 *  entering it, opens it over the page (`data-peek` on `.side`; the page doesn't move and the stored
 *  choice doesn't change). It closes 250 ms after the pointer leaves (coming back cancels that), when
 *  focus leaves, on Escape, or once a place is chosen; never while the account menu from it is open.
 *  Only with a pointer that hovers: touch screens have no peek. */
function useSidebarPeek(open: boolean) {
  const ref = useRef<HTMLElement>(null);
  const [peek, setPeek] = useState(false);
  useEffect(() => {
    const side = ref.current;
    if (!side || open) return;
    const canPeek = () => innerWidth >= 768 && matchMedia("(hover: hover) and (pointer: fine)").matches;
    let shown = false;
    let timer = 0;
    let hovered = false; // the pointer is on the rail
    let keyed = false; // keyboard focus is in it
    let quiet = false; // closed on purpose (Escape, a place chosen): focus moving inside doesn't reopen it
    const menuOpen = () => !!side.querySelector('[aria-expanded="true"]');
    const show = (next: boolean) => {
      clearTimeout(timer);
      if (next === shown) return;
      shown = next;
      followWidth();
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
      quiet = false; // a pointer arriving afresh peeks again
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
    // the account menu closing: the peek stays only while the pointer or keyboard focus is on it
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

const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
/** Typing in a field: the single-key shortcuts stay out of the way. */
const typing = (el: EventTarget | null) => el instanceof HTMLElement && !!el.closest("input, textarea, select, [contenteditable]");
/** The search field on screen: the top bar's, or the page's own while the top one steps aside. */
const searchField = () =>
  [...document.querySelectorAll<HTMLInputElement>('form[role="search"] input')].find((i) => i.offsetParent !== null && getComputedStyle(i).visibility !== "hidden");

/** The frame's keys: ⌘\ or Ctrl+\ opens or closes the sidebar, / goes to the search field. */
function useShellKeys() {
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.defaultPrevented || typing(e.target)) return;
      if (e.key === "\\" && (isMac ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey) {
        if (innerWidth < 768) return;
        e.preventDefault();
        toggleSidebar();
      } else if (e.key === "/" && !e.metaKey && !e.ctrlKey && !e.altKey) {
        // a viewer, sheet or menu on top owns the keys
        if (document.querySelector(".viewer, .sheet, .menu, .review-deck")) return;
        const field = searchField();
        if (!field) return;
        e.preventDefault();
        field.focus();
        field.select();
      }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, []);
}

/** The top bar (wide screens): Photos' icon and name (home) with the sidebar's toggle, whose icon says what it will
 *  do; then what is being prepared, search and the bell. */
export function TopBar({ path, status }: { path: string; status: Status | null }) {
  const side = useSidebar();
  useShellKeys();
  const working = status ? status.jobs.thumbs + status.jobs.proxy + status.jobs.embed + status.jobs.faces : 0;
  const toggleLabel = side === "open" ? t("photos.nav.hide_sidebar", "Hide the sidebar") : t("photos.nav.show_sidebar", "Show the sidebar");
  return (
    <header className="top">
      <div className="logo-pill">
        <a href="/" className="brand" onClick={(e) => link(e, "/")} aria-label={t("photos.nav.home_label", "Photos, home")}>
          <Mark size={46} />
          <span className="wordmark">Photos</span>
        </a>
        <button type="button" className="side-toggle pressable" onClick={toggleSidebar} aria-expanded={side === "open"} aria-controls="sidebar"
          aria-label={toggleLabel} title={`${toggleLabel} (${isMac ? "⌘\\" : "Ctrl+\\"})`} aria-keyshortcuts={isMac ? "Meta+\\" : "Control+\\"}>
          {side === "open" ? <SidebarCollapse size={20} /> : <SidebarExpand size={20} />}
        </button>
      </div>
      {working > 0 && (
        <span className="working" title={t("photos.nav.working", "{count, plural, one {# item is being prepared: thumbnails, search and faces} other {# items are being prepared: thumbnails, search and faces}}", { count: working })}>
          <span className="spinner" aria-hidden /> <span className="figures">{num.format(working)}</span>
        </span>
      )}
      <TopSearch path={path} total={status ? status.photos + status.videos : 0} />
      <BellLink path={path} />
    </header>
  );
}

/** What's new, with how many are unread: the place Notifications, in the top bar and the phone's header. */
function BellLink({ path }: { path: string }) {
  const unread = useUnread();
  const on = path === "/notifications";
  return (
    <a href="/notifications" className="bell round pressable" onClick={(e) => link(e, "/notifications")} aria-label={unreadLabel(unread)} aria-current={on ? "page" : undefined}>
      <Bell size={22} weight={on ? "fill" : "regular"} />
      {unread > 0 && (
        <span className="count figures" aria-hidden>
          {unread > 99 ? "99+" : num.format(unread)}
        </span>
      )}
    </a>
  );
}

function TopSearch({ path, total }: { path: string; total: number }) {
  // the search page without a query shows its own big field, so this one steps aside there
  const own = path === "/search" && !new URLSearchParams(location.search).get("q");
  const urlQ = () => (location.pathname === "/search" ? new URLSearchParams(location.search).get("q") ?? "" : "");
  const [v, setV] = useState(urlQ);
  // the field follows the page: it keeps the words on the results, and empties on any other page
  const [seen, setSeen] = useState(path);
  if (seen !== path) {
    setSeen(path);
    setV(urlQ());
  }
  const input = useRef<HTMLInputElement>(null);
  return (
    <form className={`search-pill${own ? " stand-aside" : ""}`} aria-hidden={own || undefined} role="search" onSubmit={(e) => { e.preventDefault(); if (v.trim()) navigate(`/search?q=${encodeURIComponent(v.trim())}`); }}>
      <MagnifyingGlass size={18} />
      <input ref={input} value={v} onChange={(e) => setV(e.target.value)} placeholder={total ? t("photos.nav.search_count", "{count, plural, one {Search # photo} other {Search # photos}}", { count: total }) : t("photos.nav.search_all", "Search your photos")} aria-label={t("photos.nav.search", "Search")} aria-keyshortcuts="/" dir="auto" enterKeyHint="search"
        onKeyDown={(e) => { if (e.key === "Escape") { setV(urlQ()); (e.target as HTMLInputElement).blur(); } }} />
      {v ? <ClearButton onClear={() => { setV(""); if (location.pathname === "/search") leaveSearch(); else input.current?.focus(); }} /> : <kbd className="hint" aria-hidden>/</kbd>}
    </form>
  );
}

export function ClearButton({ onClear }: { onClear(): void }) {
  return (
    <button type="button" className="search-clear" onClick={onClear} aria-label={t("photos.nav.clear_search", "Clear the search")} title={t("photos.nav.clear", "Clear")}>
      <X size={14} weight="bold" />
    </button>
  );
}

/** "Alex Martin" → "AM"; the username's first letter when there is no name; null when neither is known. */
function initials(a: Account | null) {
  const parts = (a?.name ?? "").trim().split(/\s+/).filter(Boolean);
  if (parts.length) return (parts[0][0] + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase();
  return a?.username?.[0]?.toUpperCase() ?? null;
}

/** The person's name to show: their name, else their username, else "Your account". */
export const accountName = (a: Account | null) => a?.name?.trim() || a?.username || t("photos.nav.account", "Your account");

/** The person's avatar: an ink circle with their initials (a person's outline when
 *  OwnWing has given neither name nor username). */
export function Avatar({ account, size }: { account: Account | null; size?: number }) {
  const i = initials(account);
  return (
    <span className="avatar" aria-hidden style={size ? { width: size, height: size, fontSize: Math.round(size * 0.37) } : undefined}>
      {i ?? <User size="58%" />}
    </span>
  );
}

/** The account menu, the same in every OwnWing app and on the iPhone, in this order: who you are,
 *  Settings, Your OwnWing account and All apps (new tabs), Sign out. Wide screens: the user pill at the sidebar's
 *  foot, opening toward the page; phones: the avatar in the header, opening down. */
function AccountMenu({ account, onSignOut, placement }: { account: Account | null; onSignOut(): void; placement: "side" | "header" }) {
  const side = placement === "side";
  const label = t("photos.nav.account", "Your account");
  return (
    // not modal: a modal menu locks the page's scrolling, which hides the scrollbar and widens the page
    <Dropdown.Root modal={false} dir={tr().dir}>
      {side ? (
        <Dropdown.Trigger className="user-pill pressable" aria-label={label}>
          <Avatar account={account} />
          <span className="user-text">
            <span className="user-name"><bdi>{accountName(account)}</bdi></span>
            {account?.username && <span className="user-handle"><bdi>@{account.username}</bdi></span>}
          </span>
        </Dropdown.Trigger>
      ) : (
        <Dropdown.Trigger className="avatar-btn pressable" aria-label={label} title={label}>
          <Avatar account={account} />
        </Dropdown.Trigger>
      )}
      <Dropdown.Portal>
        <Dropdown.Content className="menu account-menu" side={side ? (tr().dir === "rtl" ? "left" : "right") : "bottom"} align="end" sideOffset={side ? 14 : 8} collisionPadding={12}>
          {account && (account.name || account.username) && (
            <div className="menu-head">
              <strong><bdi>{accountName(account)}</bdi></strong>
              {account.username && <bdi className="muted" dir="ltr">@{account.username}</bdi>}
            </div>
          )}
          <Dropdown.Item className="menu-item" onSelect={() => navigate("/settings")}><GearSix size={18} /> {t("photos.nav.settings", "Settings")}</Dropdown.Item>
          <Dropdown.Item className="menu-item" asChild>
            <a href={OWNWING_ID_ACCOUNT} target="_blank" rel="noreferrer">
              <UserCircle size={18} /> {t("photos.nav.ownwing_account", "Your OwnWing account")}
              <ArrowUpRight size={16} className="menu-end" />
            </a>
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" asChild>
            <a href={OWNWING_ID_APPS} target="_blank" rel="noreferrer">
              <GridFour size={18} /> {t("photos.nav.all_apps", "All apps")}
              <ArrowUpRight size={16} className="menu-end" />
            </a>
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={onSignOut}><SignOut size={18} /> {t("photos.nav.sign_out", "Sign out")}</Dropdown.Item>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

export function AccentSwatches({ value, onChange }: { value: string; onChange(a: Accent): void }) {
  return (
    <div className="swatches" role="radiogroup" aria-label={t("photos.nav.accent", "Accent colour")}>
      {ACCENTS.map((a) => (
        <button key={a.id} type="button" role="radio" aria-checked={value === a.id} aria-label={accentName(a.id)} title={accentName(a.id)}
          className={`swatch pressable${value === a.id ? " on" : ""}`} style={{ background: a.swatch }} onClick={() => onChange(a.id)}>
          {value === a.id && <Check size={18} weight="bold" />}
        </button>
      ))}
    </div>
  );
}

/** One group of the sidebar: its title (not for the first), its places, and the ink capsule that slides to the open one. */
function SideGroup({ title, places, path, status, open }: { title?: string; places: readonly Place[]; path: string; status: Status | null; open: boolean }) {
  const active = activeOf(path, places);
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  return (
    <div className="side-group" role="group" aria-label={title || undefined}>
      {title && <div className="side-title" aria-hidden>{title}</div>}
        <div ref={container} data-slide className="slide-col">
          <span ref={indicator} aria-hidden className="slide-ind" />
          {places.map(({ path: p, label, icon: Icon }) => {
            const on = p === active;
            const count = p === "/trash" && status?.trashed ? status.trashed : 0;
            return (
              <a key={p} href={p} data-active={on} aria-current={on ? "page" : undefined} aria-label={count ? t("photos.nav.place_count", "{place}, {count}", { place: label, count }) : undefined}
                title={open ? undefined : label} className="side-item" onClick={(e) => link(e, p)}>
                <Icon size={20} weight={on ? "fill" : "regular"} />
                <span className="side-label">{label}</span>
                {count > 0 && <span className="side-count">{num.format(count)}</span>}
              </a>
            );
          })}
        </div>
    </div>
  );
}

/** The sidebar (wide screens): every place, the four main ones first, then the iPhone's More groups,
 *  and the person at its foot. Open, with labels; closed, a rail of icons. The places scroll on
 *  short windows; the person always stays in view. */
export function SideColumn({ path, status, account, onSignOut }: { path: string; status: Status | null; account: Account | null; onSignOut(): void }) {
  const open = useSidebar() === "open";
  const { ref, peek } = useSidebarPeek(open);
  const wide = open || peek;
  // on a short window the places scroll: the open one is always in view
  const places = useRef<HTMLElement>(null);
  useEffect(() => {
    places.current?.querySelector<HTMLElement>('[aria-current="page"]')?.scrollIntoView({ block: "nearest" });
  }, [path, open]);
  return (
    <aside ref={ref} className="side" id="sidebar" data-peek={peek || undefined}>
      <nav ref={places} className="side-places" aria-label={t("photos.nav.sections", "Sections")}>
        <SideGroup places={tabs()} path={path} status={status} open={wide} />
        {moreGroups().map((g) => <SideGroup key={g.title} title={g.title} places={g.places} path={path} status={status} open={wide} />)}
      </nav>
      <div className="side-foot">
        <AccountMenu account={account} onSignOut={onSignOut} placement="side" />
      </div>
    </aside>
  );
}

/** Phone header: the icon and name, search, the bell and the account. */
export function MobileTop({ path, account, onSignOut }: { path: string; account: Account | null; onSignOut(): void }) {
  // a page with its own search field on screen needs no second one up here
  const ownSearch = path === "/search";
  return (
    <header className="mobile-top">
      <a href="/" className="m-logo" onClick={(e) => link(e, "/")} aria-label={t("photos.nav.home_label", "Photos, home")}>
        <Mark size={38} />
        <span className="wordmark">Photos</span>
      </a>
      {!ownSearch && <a href="/search" className="round pressable" aria-label={t("photos.nav.search", "Search")} onClick={(e) => link(e, "/search")}><MagnifyingGlass size={20} /></a>}
      <BellLink path={path} />
      <AccountMenu account={account} onSignOut={onSignOut} placement="header" />
    </header>
  );
}

/** Phone navigation: a floating ink bar with the four main places (the open one a drop of the room's colour with its
 *  name); every other place is behind More, grouped as on the iPhone, and shows there while it is open. */
export function TabBar({ path, status }: { path: string; status: Status | null }) {
  const tabList = tabs();
  const tab = activeOf(path, tabList);
  const more = morePlaces().find((s) => isOn(path, s.path));
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(tab || more?.path || "");
  return (
    <nav aria-label={t("photos.nav.sections", "Sections")} className="tab-bar pill">
      <div ref={container} data-slide className="slide-row">
        <span ref={indicator} aria-hidden className="slide-ind" />
        {tabList.map(({ path: p, label, icon: Icon }) => {
          const on = p === tab;
          return (
            <a key={p} href={p} data-active={on} aria-current={on ? "page" : undefined} aria-label={label} className="tab" onClick={(e) => link(e, p)}>
              <Icon size={22} weight={on ? "fill" : "regular"} />
              {on && <span className="tab-label">{label}</span>}
            </a>
          );
        })}
        <Dropdown.Root modal={false} dir={tr().dir}>
          <Dropdown.Trigger asChild>
            <button type="button" data-active={!!more} aria-label={t("photos.nav.more", "More")} className="tab">
              {more ? <more.icon size={22} weight="fill" /> : <DotsThree size={22} weight="bold" />}
              {more && <span className="tab-label">{more.label}</span>}
            </button>
          </Dropdown.Trigger>
          <Dropdown.Portal>
            <Dropdown.Content className="menu more-menu" side="top" align="end" sideOffset={16} collisionPadding={14}>
              {moreGroups().map((g) => (
                <Dropdown.Group key={g.title}>
                  {g.places.length > 1 && <Dropdown.Label className="menu-label">{g.title}</Dropdown.Label>}
                  {g.places.map(({ path: p, label, icon: Icon }) => (
                    <Dropdown.Item key={p} className="menu-item" onSelect={() => navigate(p)}>
                      <Icon size={20} weight={isOn(path, p) ? "fill" : "regular"} /> {label}
                      {p === "/trash" && status?.trashed ? <span className="menu-end muted figures">{num.format(status.trashed)}</span> : null}
                    </Dropdown.Item>
                  ))}
                </Dropdown.Group>
              ))}
            </Dropdown.Content>
          </Dropdown.Portal>
        </Dropdown.Root>
      </div>
    </nav>
  );
}

/** Back to the top: a round button that appears once a page has been scrolled well down, on every
 *  page (not the map, where nothing scrolls). Hidden while photos are selected, whose bar sits there. */
export function ToTop({ path }: { path: string }) {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    let raf = 0;
    const on = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => setShown(window.scrollY > innerHeight * 1.2));
    };
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => {
      window.removeEventListener("scroll", on);
      cancelAnimationFrame(raf);
    };
  }, [path]);
  if (path === "/places") return null;
  const go = () => window.scrollTo({ top: 0, behavior: reduced() ? "auto" : "smooth" });
  return (
    <button type="button" className={`to-top${shown ? " shown" : ""}`} onClick={go} aria-label={t("photos.nav.to_top", "Back to the top")} title={t("photos.nav.to_top", "Back to the top")} tabIndex={shown ? 0 : -1} aria-hidden={!shown}>
      <ArrowUp size={20} weight="bold" />
    </button>
  );
}

/** The end of the title's line, where a list puts its own tools (HeadTools): the open page's, or none. */
let headSlot: HTMLElement | null = null;
const slotListeners = new Set<() => void>();
const setHeadSlot = (el: HTMLElement | null) => {
  headSlot = el;
  slotListeners.forEach((l) => l());
};
const onHeadSlot = (fn: () => void) => {
  slotListeners.add(fn);
  return () => void slotListeners.delete(fn);
};

/** Tools of what the page shows, beside its title; over the content on a page with no title on the paint,
 *  and for a list that is only a part of its page (`inline`). */
export function HeadTools({ inline, children }: { inline?: boolean; children: ReactNode }) {
  const slot = useSyncExternalStore(onHeadSlot, () => headSlot);
  return slot && !inline ? createPortal(children, slot) : <div className="list-tools">{children}</div>;
}

/** A page's title on the paint: a line beside it, tools at the end. It stands first in the page: the sheet starts at
 *  its foot. */
export function PageHead({ title, note, children }: { title: ReactNode; note?: ReactNode; children?: ReactNode }) {
  return (
    <div className="page-head">
      <div className="page-head-text">
        {typeof title === "string" ? <RiseText as="h1" className="page-title" text={title} /> : title}
        {note && <p className="page-sub">{note}</p>}
      </div>
      <div className="page-tools">
        {children}
        <div ref={setHeadSlot} className="head-slot" />
      </div>
    </div>
  );
}

export type Bird = "owen" | "owen-think" | "owen-cheer" | "owen-sleep" | "luna" | "bill";

/** Nothing here: a bird, a line, and what fills the page. */
export function Empty({ bird = "owen", title, children }: { bird?: Bird; title?: ReactNode; children?: ReactNode }) {
  return (
    <div className="empty">
      <div className="empty-art" aria-hidden>
        <img src={`/flock/${bird}.svg`} alt="" />
      </div>
      {title && <strong>{title}</strong>}
      {children}
    </div>
  );
}
