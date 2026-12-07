// The app frame, the same in every OwnWing web app (.claude/skills/ownwing-design/references/app-shell.md):
// a rounded shell on a darker canvas; along the top the brand pill (the sidebar's toggle, the mark,
// the wordmark) and search, last; a sidebar that opens (248px) and closes (a 56px rail): New, the
// places with a sliding black pill, storage used, and you at the foot. The places are the only
// navigation; Settings, the shortcuts, the OwnWing account and Sign out live in the avatar menu.
// Phones get a slim header (the brand, a round search button, the avatar), a floating tab bar and a
// round New button.
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { OWNWING_ID_ACCOUNT, OWNWING_ID_APPS, signOut, type Me } from "./api";
import { bytes } from "./format";
import { unreadLabel, useUnread } from "./notifications";
import * as act from "./actions";
import { ArrowUpRight, Bell, Broom, ChatRound, Clock, DotsThree, FolderAdd, Gear, GridFour, HardDrive, House, Folder, Keyboard, Lock, MagnifyingGlass, Plus, SidebarCollapse, SidebarExpand, SignOut, Star, Trash, Upload, UploadFolder, UserCircle, Users, X } from "./icons";
import { toggleSidebar, useSidebar } from "./look";
import { BlurText, useSlideIndicator } from "./motion";
import { link, leaveSearch, navigate, useLocation } from "./router";
import { enqueue, fromInput } from "./uploads";
import { dialog, here } from "./ui";
import { SideShared } from "./SideShared";
import { dir, rtl, t } from "./i18n";

/** The places, named in the page's language (called while drawing: the language can change). */
export const places = () =>
  [
    { path: "/", label: t("files.place.home", "Home"), icon: House },
    { path: "/drive", label: t("files.my_drive", "My Drive"), icon: Folder },
    { path: "/shared", label: t("files.place.shared", "Shared with me"), icon: Users },
    { path: "/recent", label: t("files.place.recent", "Recent"), icon: Clock },
    { path: "/starred", label: t("files.place.starred", "Starred"), icon: Star },
    { path: "/vault", label: t("files.vault", "Vault"), icon: Lock },
    // P4: on phones these two are reached from Settings › Search & AI (the tab bar stays seven wide)
    { path: "/ask", label: t("files.place.ask", "Ask"), icon: ChatRound, wide: true },
    { path: "/tidy", label: t("files.place.tidy", "Tidy up"), icon: Broom, wide: true },
    { path: "/trash", label: t("files.place.trash", "Trash"), icon: Trash },
    // phones reach it from the header's bell (the tab bar stays seven wide)
    { path: "/notifications", label: t("files.notifications.title", "Notifications"), icon: Bell, wide: true },
  ] as { path: string; label: string; icon: typeof House; wide?: boolean }[];

const isOn = (path: string, p: string) => (p === "/" ? path === "/" : path === p || path.startsWith(`${p}/`));
const activeOf = (path: string) => places().find((s) => isOn(path, s.path))?.path ?? "";

/** Files' mark (docs/brand/files-mark.svg, the OwnWing icon style: .claude/skills/ownwing-icons):
 *  OwnWing's folder with a slot cut through it, holding a pale sheet, on the periwinkle tile; in
 *  colour wherever it shows (the brand pill, the phone header, sign-in, share pages). */
export function Mark({ size = 34 }: { size?: number }) {
  const id = `fm${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  return (
    <svg className="mark" viewBox="0 0 120 120" width={size} height={size} aria-hidden>
      <defs>
        <linearGradient id={`${id}g`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#8A93FF" />
          <stop offset="1" stopColor="#4B57F0" />
        </linearGradient>
      </defs>
      <rect width="120" height="120" rx="28" fill={`url(#${id}g)`} />
      <path d="M44 30 H76 A6 6 0 0 1 82 36 V58 H38 V36 A6 6 0 0 1 44 30 Z" fill="#DADDFF" />
      <path
        fillRule="evenodd"
        fill="#FFFFFF"
        d="M28 86 V50 A7 7 0 0 1 35 43 H50 A5 5 0 0 1 54 45 L58 49 H85 A7 7 0 0 1 92 56 V86 A8 8 0 0 1 84 94 H36 A8 8 0 0 1 28 86 Z M50 66 H70 A4 4 0 0 1 70 74 H50 A4 4 0 0 1 50 66 Z"
      />
    </svg>
  );
}

/** Where new things go: the folder on screen, or My Drive. */
const target = () => here.get() ?? { id: 1, name: t("files.my_drive", "My Drive") };

/** Hidden file inputs for Upload files / Upload folder: one pair for the whole app (rendered by
 *  App); every New button and the U key ask for them with an event. */
export function UploadInputs() {
  const files = useRef<HTMLInputElement>(null);
  const folder = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const f = () => files.current?.click();
    const d = () => folder.current?.click();
    addEventListener("files:upload", f);
    addEventListener("files:upload-folder", d);
    return () => {
      removeEventListener("files:upload", f);
      removeEventListener("files:upload-folder", d);
    };
  }, []);
  const take = (list: FileList | null) => {
    const t = target();
    if (list?.length) void enqueue(fromInput(list), t.id, t.name);
  };
  return (
    <>
      <input
        ref={files}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          take(e.target.files);
          e.target.value = "";
        }}
      />
      <input
        ref={folder}
        type="file"
        hidden
        {...({ webkitdirectory: "", directory: "" } as Record<string, string>)}
        onChange={(e) => {
          take(e.target.files);
          e.target.value = "";
        }}
      />
    </>
  );
}

export const pickFiles = () => void (act.lockedHere() || dispatchEvent(new Event("files:upload")));
export const pickFolder = () => void (act.lockedHere() || dispatchEvent(new Event("files:upload-folder")));

/** The black New pill: a folder, files, a whole folder from the computer. At the top of the left
 *  column on wide screens (opening down from its left edge); the round floating button on phones. */
export function NewMenu({ round = false }: { round?: boolean }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        {round ? (
          <button className="fab pressable" aria-label={t("files.new", "New")}>
            <Plus size={26} weight="bold" />
          </button>
        ) : (
          <button className="new-pill pill pressable" aria-label={t("files.new", "New")} title={t("files.new", "New")}>
            <Plus size={20} weight="bold" /> <span className="new-label">{t("files.new", "New")}</span>
          </button>
        )}
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu" align={round ? "end" : "start"} side={round ? "top" : "bottom"} sideOffset={8} collisionPadding={12}>
          <Dropdown.Item className="menu-item" onSelect={() => act.newFolder()}>
            <FolderAdd size={17} /> {t("files.action.new_folder", "New folder")} <kbd>N</kbd>
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item" onSelect={pickFiles}>
            <Upload size={17} /> {t("files.action.upload_files", "Upload files")} <kbd>U</kbd>
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={pickFolder}>
            <UploadFolder size={17} /> {t("files.action.upload_folder", "Upload a folder")}
          </Dropdown.Item>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

/** The search field: the top bar's, last on the line; on phones, the header's while on /search
 *  (`phone`: focused when it appears, and its X always there to leave the search). */
export function SearchPill({ phone = false }: { phone?: boolean }) {
  const path = useLocation();
  const params = new URLSearchParams(path.split("?")[1] ?? "");
  const onSearch = path.startsWith("/search");
  const [q, setQ] = useState(onSearch ? (params.get("q") ?? "") : "");
  const input = useRef<HTMLInputElement>(null);
  // leaving the results empties the field (adjusted while rendering, not in an effect)
  const [wasOn, setWasOn] = useState(onSearch);
  if (wasOn !== onSearch) {
    setWasOn(onSearch);
    if (!onSearch) setQ("");
  }
  useEffect(() => {
    // the phone header and the desktop top bar each have a field: only the one on screen answers
    const f = () => input.current?.offsetParent && input.current.focus();
    addEventListener("files:search", f);
    return () => removeEventListener("files:search", f);
  }, []);
  // results follow the typing, a beat after the last key
  useEffect(() => {
    if (!q.trim()) return;
    const t = setTimeout(() => {
      const p = new URLSearchParams(onSearch ? (location.search.slice(1) ?? "") : "");
      p.set("q", q.trim());
      navigate(`/search?${p}`);
    }, 220);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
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
        placeholder={t("files.search.placeholder", "Search your drive")}
        aria-label={t("files.search.placeholder", "Search your drive")}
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
          aria-label={t("files.search.clear", "Clear the search")}
        >
          <X size={14} weight="bold" />
        </button>
      )}
      {!q && <kbd className="hint">/</kbd>}
    </label>
  );
}

/** The first letters of the first and last names, else the username's first letter. */
export function initials(p: Me["person"]) {
  const words = p.name.split(/\s+/).filter(Boolean);
  const picked = words.length > 1 ? [words[0], words[words.length - 1]] : words;
  const letters = picked.map((w) => [...w][0]!.toUpperCase()).join("");
  return letters || [...p.username][0]?.toUpperCase() || "?";
}

/** Wide screens' top bar: the brand pill at the start, search last at the end. The brand pill is the
 *  twin of the open sidebar's user pill and never changes size: the mark and wordmark (home), and
 *  the sidebar's toggle at its end, whose icon says what it will do (collapse, or expand). */
export function TopBar() {
  const open = useSidebar() === "open";
  const label = open ? t("files.sidebar.hide", "Hide the sidebar") : t("files.sidebar.show", "Show the sidebar");
  const Icon = open ? SidebarCollapse : SidebarExpand;
  return (
    <header className="top">
      <div className="logo-pill pill panel">
        <a href="/" className="brand" onClick={(e) => link(e, "/")} aria-label={t("files.home.label", "Files, home")}>
          <Mark size={30} />
          <span className="wordmark">Files</span>
        </a>
        <button className="side-toggle pressable" onClick={toggleSidebar} aria-expanded={open} aria-controls="sidebar" aria-label={label} title={label}>
          <Icon size={20} />
        </button>
      </div>
      <SearchPill />
    </header>
  );
}

/** A peek while closed (app-shell.md): resting a pointer on the rail for 150 ms, or keyboard focus
 *  entering it, opens it over the page (`data-peek` on `.side`; the page doesn't move and the stored
 *  choice doesn't change). It closes 250 ms after the pointer leaves (coming back cancels that), when
 *  focus leaves, on Escape, or once a place is chosen; never while a menu from it (New, the account)
 *  is open. Only with a pointer that hovers: touch screens have no peek. The sliding pill measures
 *  again when the width transition ends (motion.tsx). */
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
    // a menu from the rail closing: the peek stays only while the pointer or keyboard focus is on it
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

/** Wide screens' sidebar: New, the places (the open one under a sliding black pill), the storage
 *  used, and you at the foot. Open (248px, labels) or closed (a 56px rail of round buttons), and a
 *  peek over the page while closed. */
export function SideColumn({ me }: { me: Me }) {
  const path = useLocation();
  const active = activeOf(path.split("?")[0]);
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  const open = useSidebar() === "open";
  const { ref, peek } = useSidebarPeek(open);
  const unread = useUnread();
  return (
    <aside ref={ref} className="side" id="sidebar" data-peek={peek || undefined}>
      <NewMenu />
      <nav className="side-nav panel" aria-label={t("files.places", "Places")}>
        <div className="slide-col" ref={container} data-slide>
          <span className="slide-ind" ref={indicator} />
          {places().map((s) => (
            <a
              key={s.path}
              href={s.path}
              className="side-item"
              data-active={active === s.path}
              aria-current={active === s.path ? "page" : undefined}
              onClick={(e) => link(e, s.path)}
              title={open || peek ? undefined : s.label}
              aria-label={s.path === "/notifications" ? unreadLabel(unread) : undefined}
            >
              <s.icon size={20} weight={active === s.path ? "fill" : "regular"} />
              <span className="side-label">{s.label}</span>
              {s.path === "/notifications" && unread > 0 && <Count n={unread} />}
            </a>
          ))}
        </div>
      </nav>
      <SideShared open={open || peek} />
      <SideStorage me={me} shown={open || peek} />
      <div className="side-foot">
        <UserMenu me={me} side />
      </div>
    </aside>
  );
}

/** The unread count: a small pill at an item's end (a corner badge on the closed rail). */
function Count({ n }: { n: number }) {
  return (
    <span className="side-count figures accent" aria-hidden>
      {n > 99 ? "99+" : n}
    </span>
  );
}

/** How much of the drive is used, as on Home's storage card; opens Settings › Storage. Only while
 *  the sidebar is open (it fades on the rail, out of reach). */
function SideStorage({ me, shown }: { me: Me; shown: boolean }) {
  const s = me.storage;
  if (!s) return null;
  const used = s.used + s.trash;
  const cap = s.quota ?? used + s.diskFree;
  const pct = Math.min(100, Math.max(1.5, (used / Math.max(1, cap)) * 100));
  const label = s.quota
    ? t("files.storage.used_of", "{used} of {quota} used", { used: bytes(used), quota: bytes(s.quota) })
    : t("files.storage.used_free", "{used} used · {free} free", { used: bytes(used), free: bytes(s.diskFree) });
  const named = t("files.storage.named", "Storage: {figures}", { figures: label });
  return (
    <a href="/settings" className="side-storage" inert={!shown} onClick={(e) => link(e, "/settings")} title={named} aria-label={named}>
      <span className="side-storage-head">
        <HardDrive size={17} /> {t("files.storage", "Storage")}
      </span>
      <span className="side-storage-bar" aria-hidden>
        <span style={{ width: `${pct}%` }} />
      </span>
      <span className="side-storage-sub figures">{label}</span>
    </a>
  );
}

/** The avatar menu, the same in every OwnWing app and on the iPhone: who you are, Settings, Files'
 *  keyboard shortcuts, Your OwnWing account and All apps (new tabs), Sign out. Account matters (passcode,
 *  passkeys, devices, light or dark) live only in OwnWing. Wide screens: the foot of the
 *  sidebar (`side`), opening toward the page; phones: the header avatar, opening down. */
function UserMenu({ me, side = false }: { me: Me; side?: boolean }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        {!side ? (
          <button className="avatar-btn pressable" aria-label={t("files.account.named", "Your account: {name}", { name: me.person.name })}>
            <span className="avatar">{initials(me.person)}</span>
          </button>
        ) : (
          <button className="user-pill pill panel pressable" aria-label={t("files.account.named", "Your account: {name}", { name: me.person.name })} title={t("files.account", "Your account")}>
            <span className="avatar">{initials(me.person)}</span>
            <span className="user-text">
              <span className="user-name">{me.person.name}</span>
              <bdi className="user-handle" dir="ltr">@{me.person.username}</bdi>
            </span>
          </button>
        )}
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu account-menu" side={side ? (rtl() ? "left" : "right") : "bottom"} align="end" sideOffset={side ? 14 : 8} collisionPadding={12}>
          <div className="menu-head">
            <strong>{me.person.name}</strong>
            <bdi className="muted" dir="ltr">@{me.person.username}</bdi>
          </div>
          <Dropdown.Item className="menu-item" onSelect={() => navigate("/settings")}>
            <Gear size={17} /> {t("files.menu.settings", "Settings")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "shortcuts" })}>
            <Keyboard size={17} /> {t("files.menu.shortcuts", "Keyboard shortcuts")} <kbd>?</kbd>
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={openAccount}>
            <UserCircle size={17} /> {t("files.menu.account", "Your OwnWing account")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={t("files.new_tab", "Opens in a new tab")} />
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={openApps}>
            <GridFour size={17} /> {t("files.menu.all_apps", "All apps")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={t("files.new_tab", "Opens in a new tab")} />
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={signOut}>
            <SignOut size={17} /> {t("files.menu.sign_out", "Sign out")}
          </Dropdown.Item>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

/** Your OwnWing account (light or dark, passkeys, devices), in a new tab, through Files' server. */
export const openAccount = () => void window.open(OWNWING_ID_ACCOUNT, "_blank", "noopener");

/** All apps: OwnWing's launcher, in a new tab, through Files' server. */
export const openApps = () => void window.open(OWNWING_ID_APPS, "_blank", "noopener");

/** Phones' header: the brand, then a round search button and the avatar. On the search page the
 *  search field takes the brand's place. */
export function MobileTop({ me }: { me: Me }) {
  const onSearch = useLocation().startsWith("/search");
  const unread = useUnread();
  return (
    <header className="mobile-top">
      {onSearch ? (
        <SearchPill phone />
      ) : (
        <>
          <a href="/" className="m-logo pill panel" onClick={(e) => link(e, "/")} aria-label={t("files.home.label", "Files, home")}>
            <Mark size={28} />
            <span className="wordmark">Files</span>
          </a>
          <button className="m-search round panel pressable" onClick={() => navigate("/search")} aria-label={t("files.search", "Search")}>
            <MagnifyingGlass size={20} />
          </button>
          <button className="m-bell round panel pressable" onClick={() => navigate("/notifications")} aria-label={unreadLabel(unread)}>
            <Bell size={20} />
            {unread > 0 && (
              <span className="m-bell-count figures" aria-hidden>
                {unread > 99 ? "99+" : unread}
              </span>
            )}
          </button>
        </>
      )}
      <UserMenu me={me} />
    </header>
  );
}

export function TabBar() {
  const path = useLocation();
  const active = activeOf(path.split("?")[0]);
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  return (
    <>
      <nav className="tab-bar pill panel" aria-label={t("files.places", "Places")}>
        <div className="slide-row" ref={container} data-slide>
          <span className="slide-ind" ref={indicator} />
          {places().filter((s) => !s.wide).map((s) => (
            <a key={s.path} href={s.path} className="tab" data-active={active === s.path} aria-current={active === s.path ? "page" : undefined} onClick={(e) => link(e, s.path)} aria-label={s.label}>
              <s.icon size={22} weight={active === s.path ? "fill" : "regular"} />
              {active === s.path && <span className="tab-label">{s.label}</span>}
            </a>
          ))}
        </div>
      </nav>
      <div className="fab-wrap">
        <NewMenu round />
      </div>
    </>
  );
}

/** A page's title row: an optional line above, the title rising out of a blur, tools on the right. */
export function PageHead({ kicker, title, sub, tools, children }: { kicker?: ReactNode; title: string; sub?: ReactNode; tools?: ReactNode; children?: ReactNode }) {
  return (
    <div className="page-head">
      <div className="page-head-text">
        {kicker && <div className="kicker">{kicker}</div>}
        <BlurText as="h1" className="page-title" text={title} />
        {sub && <p className="page-sub">{sub}</p>}
        {children}
      </div>
      {tools && <div className="page-tools">{tools}</div>}
    </div>
  );
}

export function MoreButton({ children }: { children: ReactNode }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        <button className="tool-btn round panel" aria-label={t("files.more", "More")}>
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
