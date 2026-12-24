// The room, the same in every OwnWing web app: the page is painted in Notes' colour; along the top the app's icon
// and name, search and the bell; a sidebar on the paint that opens and closes (a rail of icons): New, the places
// with a sliding ink capsule, the folders and tags, and you at the foot; the title on the paint and one sheet
// under it. Settings, the OwnWing account and Sign out live in the avatar menu. Phones get a slim header, a
// floating ink bar with the open tab as a drop of the app's colour, and a round New button.
import { useEffect, useRef, useState, type ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { OWNWING_ID_ACCOUNT, OWNWING_ID_APPS, signOut, type Folder, type Me } from "./api";
import * as act from "./actions";
import { ArrowUpRight, Bell, CaretDown, CaretRight, Clock, DotsThree, Folder as FolderIcon, FolderAdd, Gear, GridFour, Hashtag, Import, Lock, MagnifyingGlass, Notes, Pin, Plus, SidebarCollapse, SidebarExpand, SignOut, Trash, UserCircle, Users, X } from "./icons";
import { toggleSidebar, useSidebar } from "./look";
import { RiseText, useSlideIndicator } from "./motion";
import { link, leaveSearch, navigate, useLocation } from "./router";
import { dialog, useFolders, useResource } from "./store";
import { collate } from "./format";
import { unreadLabel, useUnread } from "./notifications";
import { dir, rtl, t } from "./i18n";

/** The places, named in the page's language (called while drawing: the language can change). */
export const places = () =>
  [
    { path: "/", label: t("notes.place.all", "All notes"), icon: Notes },
    { path: "/pinned", label: t("notes.place.pinned", "Pinned"), icon: Pin },
    { path: "/recent", label: t("notes.place.recent", "Recent"), icon: Clock },
    { path: "/shared", label: t("notes.place.shared", "Shared with me"), icon: Users },
    { path: "/locked", label: t("notes.place.locked", "Locked"), icon: Lock },
    { path: "/trash", label: t("notes.place.trash", "Trash"), icon: Trash },
  ] as const;

/** The phone's tab bar: fewer places; folders and tags have their own page. */
const tabs = () =>
  [
    { path: "/", label: t("notes.place.all", "All notes"), icon: Notes },
    { path: "/folders", label: t("notes.place.folders", "Folders"), icon: FolderIcon },
    { path: "/shared", label: t("notes.place.shared", "Shared with me"), icon: Users },
    { path: "/trash", label: t("notes.place.trash", "Trash"), icon: Trash },
  ] as const;

const isOn = (path: string, p: string) => (p === "/" ? path === "/" : path === p || path.startsWith(`${p}/`));
const activeOf = (path: string, list: readonly { path: string }[]) => list.find((s) => isOn(path, s.path))?.path ?? "";

/** Notes' icon (docs/brand/system: the generator writes it). */
export function Mark({ size = 34 }: { size?: number }) {
  return <img className="mark" src="/icons/icon.svg" width={size} height={size} alt="" />;
}

/** New: a note (in the folder on screen), a folder, an import. */
export function NewMenu({ round = false }: { round?: boolean }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        {round ? (
          <button className="fab pressable" aria-label={t("notes.new", "New")}>
            <Plus size={26} weight="bold" />
          </button>
        ) : (
          <button className="new-pill pill pressable" aria-label={t("notes.action.new_note", "New note")} title={t("notes.action.new_note", "New note")}>
            <Plus size={20} weight="bold" /> <span className="new-label">{t("notes.action.new_note", "New note")}</span>
          </button>
        )}
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu" align={round ? "end" : "start"} side={round ? "top" : "bottom"} sideOffset={8} collisionPadding={12}>
          <Dropdown.Item className="menu-item" onSelect={() => void act.newNote()}>
            <Notes size={17} /> {t("notes.action.new_note", "New note")} <kbd>N</kbd>
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={() => act.newFolder()}>
            <FolderAdd size={17} /> {t("notes.action.new_folder", "New folder")}
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item" onSelect={() => dialog.set({ kind: "import" })}>
            <Import size={17} /> {t("notes.action.import", "Import notes…")}
          </Dropdown.Item>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

/** The search field: the top bar's, last on the line; on phones, the header's while on /search. */
export function SearchPill({ phone = false }: { phone?: boolean }) {
  const path = useLocation();
  const params = new URLSearchParams(path.split("?")[1] ?? "");
  const onSearch = path.startsWith("/search");
  const [q, setQ] = useState(onSearch ? (params.get("q") ?? "") : "");
  const input = useRef<HTMLInputElement>(null);
  const [wasOn, setWasOn] = useState(onSearch);
  if (wasOn !== onSearch) {
    setWasOn(onSearch);
    if (!onSearch) setQ("");
  }
  useEffect(() => {
    const f = () => input.current?.offsetParent && input.current.focus();
    addEventListener("notes:search", f);
    return () => removeEventListener("notes:search", f);
  }, []);
  useEffect(() => {
    if (!q.trim()) return;
    const timer = setTimeout(() => navigate(`/search?${new URLSearchParams({ q: q.trim() })}`), 220);
    return () => clearTimeout(timer);
  }, [q]);
  return (
    <label className="search-pill pill">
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
        placeholder={t("notes.search.placeholder", "Search your notes")}
        aria-label={t("notes.search.placeholder", "Search your notes")}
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
          aria-label={t("notes.search.clear", "Clear the search")}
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

/** Wide screens' top bar: the app's icon and name (home) with the sidebar's toggle, whose icon says what it will
 *  do (collapse, or expand); search and the bell at the end. */
export function TopBar() {
  const open = useSidebar() === "open";
  const label = open ? t("notes.sidebar.hide", "Hide the sidebar") : t("notes.sidebar.show", "Show the sidebar");
  const Icon = open ? SidebarCollapse : SidebarExpand;
  return (
    <header className="top">
      <div className="logo-pill">
        <a href="/" className="brand" onClick={(e) => link(e, "/")} aria-label={t("notes.home.label", "Notes, all notes")}>
          <Mark size={46} />
          <span className="wordmark">Notes</span>
        </a>
        <button className="side-toggle pressable" onClick={toggleSidebar} aria-expanded={open} aria-controls="sidebar" aria-label={label} title={label}>
          <Icon size={20} />
        </button>
      </div>
      <SearchPill />
      <BellLink />
    </header>
  );
}

/** What's new, with how many are unread: the place Notifications, in the top bar and the phone's header. */
function BellLink() {
  const unread = useUnread();
  const on = useLocation().split("?")[0] === "/notifications";
  return (
    <a href="/notifications" className="bell round pressable" onClick={(e) => link(e, "/notifications")} aria-label={unreadLabel(unread)} aria-current={on ? "page" : undefined}>
      <Bell size={22} weight={on ? "fill" : "regular"} />
      {unread > 0 && (
        <span className="count figures" aria-hidden>
          {unread > 99 ? "99+" : unread}
        </span>
      )}
    </a>
  );
}

/** The folders as a tree: each one's own folders under it, opened or closed (remembered per tab). */
export function FolderTree({ folders, active, compact = false }: { folders: Folder[]; active: string; compact?: boolean }) {
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const byParent = new Map<string | null, Folder[]>();
  const ids = new Set(folders.map((f) => f.id));
  for (const f of folders) {
    // a shared folder whose parent isn't shared with you sits at the top
    const p = f.parent && ids.has(f.parent) ? f.parent : null;
    byParent.set(p, [...(byParent.get(p) ?? []), f]);
  }
  for (const list of byParent.values()) list.sort((a, b) => collate(a.name, b.name));
  const rows: ReactNode[] = [];
  const walk = (parent: string | null, depth: number) => {
    for (const f of byParent.get(parent) ?? []) {
      const kids = byParent.has(f.id);
      const open = !closed.has(f.id);
      rows.push(
        <div key={f.id} className="tree-row" data-active={active === `/folder/${f.id}`} style={{ paddingInlineStart: depth * 16 }}>
          <a href={`/folder/${f.id}`} className="tree-link" onClick={(e) => link(e, `/folder/${f.id}`)}>
            <FolderIcon size={20} weight={active === `/folder/${f.id}` ? "fill" : "regular"} />
            <span className="tree-name">{f.name}</span>
            {f.shared && <Users size={13} className="tree-shared" aria-label={t("notes.folder.shared", "Shared")} />}
            {!compact && <span className="tree-count figures">{f.count || ""}</span>}
          </a>
          <button
            className="tree-caret"
            aria-label={open ? t("notes.folder.collapse", "Close {name}", { name: f.name }) : t("notes.folder.expand", "Open {name}", { name: f.name })}
            onClick={() =>
              setClosed((s) => {
                const n = new Set(s);
                if (open) n.add(f.id);
                else n.delete(f.id);
                return n;
              })
            }
            style={{ visibility: kids ? "visible" : "hidden" }}
          >
            {open ? <CaretDown size={14} /> : <CaretRight size={14} />}
          </button>
          {f.role !== "viewer" && <FolderMenu folder={f} />}
        </div>,
      );
      if (open) walk(f.id, depth + 1);
    }
  };
  walk(null, 0);
  return <div className="tree">{rows}</div>;
}

/** A folder's "…": a note or a folder inside it, rename, move, share, export, delete. */
export function FolderMenu({ folder, big = false }: { folder: Folder; big?: boolean }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        <button className={big ? "tool-btn round" : "tree-more"} aria-label={t("notes.folder.more", "More for {name}", { name: folder.name })}>
          <DotsThree size={big ? 20 : 16} weight="bold" />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu" align="end" sideOffset={6} collisionPadding={12}>
          <act.FolderItems folder={folder} />
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

/** The tags in every note, most used first. */
export function TagList({ active }: { active: string }) {
  const tags = useResource<{ tags: { tag: string; count: number }[] }>("/api/tags").data?.tags ?? [];
  if (!tags.length) return null;
  return (
    <div className="tag-cloud">
      {tags.slice(0, 30).map((g) => (
        <a key={g.tag} href={`/tag/${encodeURIComponent(g.tag)}`} className="tag-chip" data-active={active === `/tag/${encodeURIComponent(g.tag)}`} onClick={(e) => link(e, `/tag/${encodeURIComponent(g.tag)}`)}>
          <Hashtag size={12} />
          {g.tag}
        </a>
      ))}
    </div>
  );
}

/** Wide screens' sidebar: New, the places (the open one on a sliding ink capsule), the folders, the tags, and you
 *  at the foot. Open (labels) or closed (a rail of icons). */
export function SideColumn({ me }: { me: Me }) {
  const path = useLocation().split("?")[0];
  const active = activeOf(path, places());
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  const open = useSidebar() === "open";
  const folders = useFolders();
  const pinned = useResource<{ notes: unknown[] }>("/api/notes?view=pinned").data?.notes.length ?? 0;
  return (
    <aside className="side" id="sidebar">
      <NewMenu />
      <div className="side-places">
        <nav className="side-nav" aria-label={t("notes.places", "Places")}>
          <div className="slide-col" ref={container} data-slide>
            <span className="slide-ind" ref={indicator} />
            {places().map((s) => (
              <a key={s.path} href={s.path} className="side-item" data-active={active === s.path} aria-current={active === s.path ? "page" : undefined} onClick={(e) => link(e, s.path)} title={open ? undefined : s.label}>
                <s.icon size={20} weight={active === s.path ? "fill" : "regular"} />
                <span className="side-label">{s.label}</span>
                {s.path === "/pinned" && pinned > 0 && <span className="side-count">{pinned}</span>}
              </a>
            ))}
          </div>
        </nav>
        {open && (
          <>
            <div className="side-section">
              <div className="side-section-head">
                <h2 className="side-title">{t("notes.folders", "Folders")}</h2>
                <button className="icon-btn small" onClick={() => act.newFolder(null)} aria-label={t("notes.action.new_folder", "New folder")} title={t("notes.action.new_folder", "New folder")}>
                  <Plus size={16} />
                </button>
              </div>
              {folders && folders.length > 0 ? <FolderTree folders={folders} active={path} /> : <p className="side-empty">{t("notes.folders.none", "No folders yet")}</p>}
            </div>
            <div className="side-section">
              <h2 className="side-title">{t("notes.tags", "Tags")}</h2>
              <TagList active={path} />
            </div>
          </>
        )}
      </div>
      <div className="side-foot">
        <UserMenu me={me} side />
      </div>
    </aside>
  );
}

/** The avatar menu, the same in every OwnWing app: who you are, Settings, Your OwnWing account and
 *  All apps (new tabs), Sign out. */
function UserMenu({ me, side = false }: { me: Me; side?: boolean }) {
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        {!side ? (
          <button className="avatar-btn pressable" aria-label={t("notes.account.named", "Your account: {name}", { name: me.person.name })}>
            <span className="avatar">{initials(me.person)}</span>
          </button>
        ) : (
          <button className="user-pill pressable" aria-label={t("notes.account.named", "Your account: {name}", { name: me.person.name })} title={t("notes.account", "Your account")}>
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
            <Gear size={17} /> {t("notes.menu.settings", "Settings")}
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={openAccount}>
            <UserCircle size={17} /> {t("notes.menu.account", "Your OwnWing account")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={t("notes.new_tab", "Opens in a new tab")} />
          </Dropdown.Item>
          <Dropdown.Item className="menu-item" onSelect={openApps}>
            <GridFour size={17} /> {t("notes.menu.all_apps", "All apps")} <ArrowUpRight className="menu-end" size={15} role="img" aria-label={t("notes.new_tab", "Opens in a new tab")} />
          </Dropdown.Item>
          <Dropdown.Separator className="menu-sep" />
          <Dropdown.Item className="menu-item danger" onSelect={signOut}>
            <SignOut size={17} /> {t("notes.menu.sign_out", "Sign out")}
          </Dropdown.Item>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

export const openAccount = () => void window.open(OWNWING_ID_ACCOUNT, "_blank", "noopener");
export const openApps = () => void window.open(OWNWING_ID_APPS, "_blank", "noopener");

/** Phones' header: the brand, then a round search button, the bell and the avatar. On the search page the
 *  search field takes the brand's place. */
export function MobileTop({ me }: { me: Me }) {
  const onSearch = useLocation().startsWith("/search");
  return (
    <header className="mobile-top">
      {onSearch ? (
        <SearchPill phone />
      ) : (
        <>
          <a href="/" className="m-logo" onClick={(e) => link(e, "/")} aria-label={t("notes.home.label", "Notes, all notes")}>
            <Mark size={38} />
            <span className="wordmark">Notes</span>
          </a>
          <button className="m-search round pressable" onClick={() => navigate("/search")} aria-label={t("notes.search", "Search")}>
            <MagnifyingGlass size={20} />
          </button>
          <BellLink />
        </>
      )}
      <UserMenu me={me} />
    </header>
  );
}

export function TabBar() {
  const path = useLocation().split("?")[0];
  const list = tabs();
  const active = activeOf(path, list);
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  return (
    <>
      <nav className="tab-bar pill" aria-label={t("notes.places", "Places")}>
        <div className="slide-row" ref={container} data-slide>
          <span className="slide-ind" ref={indicator} />
          {list.map((s) => (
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

/** A page's title on the paint: an optional line above, the count beside it, tools at the end. */
export function PageHead({ kicker, title, sub, tools }: { kicker?: ReactNode; title: string; sub?: ReactNode; tools?: ReactNode }) {
  return (
    <div className="page-head">
      <div className="page-head-text">
        {kicker && <div className="kicker">{kicker}</div>}
        <RiseText as="h1" className="page-title" text={title} />
        {sub && <p className="page-sub">{sub}</p>}
      </div>
      {tools && <div className="page-tools">{tools}</div>}
    </div>
  );
}
