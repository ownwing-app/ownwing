// The app frame, the same in every OwnWing web app (.claude/skills/ownwing-design/references/app-shell.md),
// as Files draws it (apps/files/web/src/shell.tsx): a rounded shell on a darker canvas; along the top
// the brand pill (the OwnWing mark, the wordmark, the sidebar's toggle) and search, last; a sidebar
// that opens (248px) and closes (a 56px rail, which peeks open over the page under a resting
// pointer): the places in groups with a sliding black pill, and you at the foot. Phones get a slim
// header (the brand, a round search button, the avatar) and a floating tab bar with More.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { initials, type Me } from "./api";
import { CaretRight, DotsThree, SidebarCollapse, SidebarExpand, SignOut, UserCircle, Widget, X, MagnifyingGlass } from "./icons";
import { toggleSidebar, useSidebar } from "./look";
import { useSlideIndicator } from "./motion";
import { Mark } from "./marks";
import { follow, navigate } from "./router";
import { phoneTabs, placeGroups, type Place, type Section } from "./places";
import { SearchPill } from "./search";
import { UnreadCount } from "./Notifications";
import { signOut, useConfirm } from "./ui";
import { t } from "./i18n";

const isTyping = (e: KeyboardEvent) => e.target instanceof HTMLElement && (e.target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName));

/** ⌘\ / Ctrl+\ opens or closes the sidebar (not while typing). */
export function useSidebarKey() {
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === "\\" && (e.metaKey || e.ctrlKey) && !e.altKey && !isTyping(e)) {
        e.preventDefault();
        toggleSidebar();
      }
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, []);
}

/** Wide screens' top bar: the brand pill at the start, search last at the end. The brand pill is the
 *  twin of the open sidebar's user pill and never changes size; only its toggle's icon changes.
 *  `search` false: Home, whose own field is the search (one field on screen). */
export function TopBar({ me, search = true }: { me: Me; search?: boolean }) {
  const open = useSidebar() === "open";
  const label = open ? t("sidebar.hide", "Hide the sidebar") : t("sidebar.show", "Show the sidebar");
  const Icon = open ? SidebarCollapse : SidebarExpand;
  return (
    <header className="top">
      <div className="logo-pill pill panel">
        <a href="/" className="brand" onClick={follow} aria-label={t("nav.home", "OwnWing, home")}>
          <Mark kind="home" size={30} className="mark" />
          <span className="wordmark">OwnWing</span>
        </a>
        <button className="side-toggle pressable" onClick={toggleSidebar} aria-expanded={open} aria-controls="sidebar" aria-label={label} title={label}>
          <Icon size={20} />
        </button>
      </div>
      {search && <SearchPill me={me} />}
    </header>
  );
}

/** One group of places in its card, the open one under a sliding black pill. */
function SideGroup({ title, places, section, open, onPick }: { title?: string; places: Place[]; section: Section; open: boolean; onPick: () => void }) {
  const active = places.some((p) => p.id === section) ? section : "";
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(active);
  return (
    <div className="side-group" role="group" aria-label={title}>
      {title && <div className="side-title" aria-hidden><span>{title}</span></div>}
      <div className="panel side-card">
        <div ref={container} data-slide className="slide-col">
          <span ref={indicator} aria-hidden className="slide-ind" />
          {places.map((p) => {
            const on = p.id === active;
            return (
              <a key={p.id} href={p.path} data-active={on} aria-current={on ? "page" : undefined} title={open ? undefined : p.label} className="side-item" onClick={(e) => { follow(e); onPick(); }}>
                <p.icon size={20} weight={on ? "fill" : "regular"} />
                <span className="side-label">{p.label}</span>
                {p.id === "notifications" && <UnreadCount />}
              </a>
            );
          })}
        </div>
      </div>
    </div>
  );
}

const canHover = () => matchMedia("(hover: hover) and (pointer: fine)").matches;

/** Wide screens' sidebar: the places, and you at the foot. Closed, a rail of round buttons that
 *  peeks open over the page: after 150 ms of a resting pointer, or when keyboard focus comes in;
 *  it closes 250 ms after the pointer leaves, when focus leaves, on Escape, or once a place is
 *  chosen. A peek never changes the stored choice. */
export function SideColumn({ me, section }: { me: Me; section: Section }) {
  const open = useSidebar() === "open";
  const [peekWanted, setPeek] = useState(false);
  const peek = peekWanted && !open;
  const side = useRef<HTMLElement>(null);
  const timer = useRef(0);
  const hovered = useRef(false);
  const later = (f: () => void, ms: number) => {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(f, ms);
  };
  const close = () => {
    clearTimeout(timer.current);
    setPeek(false);
  };
  useEffect(() => () => clearTimeout(timer.current), []);
  // a menu open from the foot keeps the peek
  const menuOpen = () => !!side.current?.querySelector(".account-menu");
  return (
    <aside
      ref={side}
      className="side"
      id="sidebar"
      data-peek={peek ? "" : undefined}
      onPointerEnter={(e) => {
        hovered.current = true;
        if (open || e.pointerType !== "mouse" || !canHover()) return;
        later(() => setPeek(true), 150);
      }}
      onPointerLeave={() => {
        hovered.current = false;
        if (open) return;
        if (!peek) return clearTimeout(timer.current);
        later(() => menuOpen() || setPeek(false), 250);
      }}
      onFocus={(e) => {
        if (!open && e.target instanceof HTMLElement && e.target.matches(":focus-visible")) {
          clearTimeout(timer.current);
          setPeek(true);
        }
      }}
      onBlur={(e) => {
        if (!side.current?.contains(e.relatedTarget as Node) && !hovered.current) close();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape" && peek && !menuOpen()) close();
      }}
    >
      <nav className="side-places" aria-label={t("nav.places", "Places")}>
        {placeGroups(!!me.admin).map((g, i) => (
          <SideGroup key={i} title={g.title} places={g.places} section={section} open={open || peek} onPick={close} />
        ))}
      </nav>
      <div className="side-foot">
        <UserMenu me={me} side />
      </div>
    </aside>
  );
}

/** The person's avatar: a circle in the accent, their initials. */
export function MeAvatar({ me }: { me: Me }) {
  return <span className="avatar me" aria-hidden>{initials(me.user!.name || me.user!.username)}</span>;
}

/** The avatar menu, as in every OwnWing app: who you are, Your account, All apps (here, the Apps
 *  page itself), Sign out (red, confirmed).
 *  Wide screens: the user pill at the foot of the sidebar, opening toward the page; phones: the
 *  header's avatar, opening down. */
export function UserMenu({ me, side = false }: { me: Me; side?: boolean }) {
  const user = me.user!;
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const { confirm, dialog } = useConfirm();
  useEffect(() => {
    if (!open) return;
    menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    const down = (e: PointerEvent) => wrap.current?.contains(e.target as Node) || setOpen(false);
    addEventListener("pointerdown", down);
    return () => removeEventListener("pointerdown", down);
  }, [open]);
  const shut = (refocus = true) => {
    setOpen(false);
    if (refocus) trigger.current?.focus();
  };
  async function out() {
    shut(false);
    if (await confirm({ title: t("signout.title", "Sign out of OwnWing?"), message: t("signout.message", "This browser signs out. Apps already open keep their own session until it runs out."), confirm: t("signout.confirm", "Sign Out"), destructive: true })) await signOut();
  }
  const named = t("menu.account.named", "Your account: {name}", { name: user.name });
  return (
    <div className={`menu-wrap${side ? " at-side" : ""}`} ref={wrap}>
      {side ? (
        <button ref={trigger} className="user-pill pill panel pressable" aria-haspopup="menu" aria-expanded={open} data-state={open ? "open" : undefined} aria-label={named} title={t("account.title", "Your account")} onClick={() => setOpen(!open)}>
          <MeAvatar me={me} />
          <span className="user-text">
            <span className="user-name">{user.name}</span>
            <bdi className="user-handle" dir="ltr">@{user.username}</bdi>
          </span>
        </button>
      ) : (
        <button ref={trigger} className="avatar-btn pressable" aria-haspopup="menu" aria-expanded={open} aria-label={named} onClick={() => setOpen(!open)}>
          <MeAvatar me={me} />
        </button>
      )}
      {open && (
        <div
          ref={menu}
          className="menu account-menu"
          role="menu"
          aria-label={named}
          onKeyDown={(e) => {
            const items = [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
            const i = items.indexOf(document.activeElement as HTMLElement);
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              shut();
            } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
            } else if (e.key === "Tab") shut(false);
          }}
        >
          <div className="menu-head">
            <strong>{user.name}</strong>
            <bdi className="muted" dir="ltr">@{user.username}</bdi>
          </div>
          <button
            role="menuitem"
            className="menu-item"
            onClick={() => {
              shut(false);
              navigate("/account");
            }}
          >
            <UserCircle size={17} /> {t("account.title", "Your account")}
          </button>
          <button
            role="menuitem"
            className="menu-item"
            onClick={() => {
              shut(false);
              navigate("/");
            }}
          >
            <Widget size={17} /> {t("menu.all_apps", "All apps")}
          </button>
          <div className="menu-sep" role="separator" />
          <button role="menuitem" className="menu-item danger" onClick={out}>
            <SignOut size={17} /> {t("signout.row", "Sign out")}
          </button>
        </div>
      )}
      {dialog && createPortal(dialog, document.body)}
    </div>
  );
}

/** Phones' header: the brand, then a round search button and the avatar. Searching, the field
 *  takes the brand's place. `search` false: Home, whose own field is the search. */
export function MobileTop({ me, search = true }: { me: Me; search?: boolean }) {
  const [searching, setSearching] = useState(false);
  return (
    <header className="mobile-top">
      {searching ? (
        <SearchPill me={me} phone onLeave={() => setSearching(false)} />
      ) : (
        <>
          <a href="/" className="m-logo pill panel" onClick={follow} aria-label={t("nav.home", "OwnWing, home")}>
            <Mark kind="home" size={28} className="mark" />
            <span className="wordmark">OwnWing</span>
          </a>
          {search && (
            <button className="m-search round panel pressable" onClick={() => setSearching(true)} aria-label={t("search.label", "Search")}>
              <MagnifyingGlass size={20} />
            </button>
          )}
        </>
      )}
      <UserMenu me={me} />
    </header>
  );
}

/** Phones' tab bar: a floating pill whose black indicator slides to the open place and shows its
 *  label; More opens every other place, in the sidebar's groups. */
export function TabBar({ me, section }: { me: Me; section: Section }) {
  const { tabs, more } = phoneTabs(!!me.admin);
  const [sheet, setSheet] = useState(false);
  const inMore = more.some((g) => g.places.some((p) => p.id === section));
  const key = inMore ? "more" : section;
  const { container, indicator } = useSlideIndicator<HTMLDivElement, HTMLSpanElement>(key);
  return (
    <>
      <nav className="tab-bar pill panel" aria-label={t("nav.places", "Places")}>
        <div className="slide-row" ref={container} data-slide>
          <span className="slide-ind" ref={indicator} aria-hidden />
          {tabs.map((p) => {
            const on = key === p.id;
            return (
              <a key={p.id} href={p.path} className="tab" data-active={on} aria-current={on ? "page" : undefined} onClick={follow} aria-label={p.label}>
                <p.icon size={22} weight={on ? "fill" : "regular"} />
                {on && <span className="tab-label">{p.label}</span>}
              </a>
            );
          })}
          {more.length > 0 && (
            <button type="button" className="tab" data-active={key === "more"} aria-label={t("nav.more", "More")} aria-haspopup="dialog" onClick={() => setSheet(true)}>
              <DotsThree size={22} weight={key === "more" ? "fill" : "regular"} />
              {key === "more" && <span className="tab-label">{t("nav.more", "More")}</span>}
            </button>
          )}
        </div>
      </nav>
      {sheet && (
        <MoreSheet onClose={() => setSheet(false)}>
          {more.map((g, i) => (
            <section key={i} className="more-group" aria-label={g.title}>
              {g.title && <h3 className="more-label">{g.title}</h3>}
              <div className="more-list panel">
                {g.places.map((p) => (
                  <a
                    key={p.id}
                    href={p.path}
                    className="more-item"
                    aria-current={section === p.id ? "page" : undefined}
                    onClick={(e) => {
                      follow(e);
                      setSheet(false);
                    }}
                  >
                    <p.icon size={22} weight={section === p.id ? "fill" : "regular"} />
                    <span>{p.label}</span>
                    <CaretRight className="more-chev" size={16} />
                  </a>
                ))}
              </div>
            </section>
          ))}
        </MoreSheet>
      )}
    </>
  );
}

/** The phone's More: a sheet from the bottom, its title and a close button. */
function MoreSheet({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  const sheet = useRef<HTMLElement>(null);
  useEffect(() => {
    sheet.current?.focus();
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    addEventListener("keydown", k);
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      removeEventListener("keydown", k);
      document.body.style.overflow = prev;
    };
  }, [onClose]);
  return (
    <div className="scrim more-scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <section ref={sheet} className="sheet more-sheet" role="dialog" aria-modal="true" aria-label={t("nav.more", "More")} tabIndex={-1}>
        <div className="more-head">
          <h2>{t("nav.more", "More")}</h2>
          <button className="icon-btn" onClick={onClose} aria-label={t("ui.close", "Close")}>
            <X size={20} />
          </button>
        </div>
        {children}
      </section>
    </div>
  );
}
