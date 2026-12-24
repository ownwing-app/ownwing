// Contacts: the list (search as you type, A–Z sections and a letter rail), the card beside it (a page of
// its own on phones), books, groups, favourites, duplicates, import and export, settings, in the shared
// frame. The address says where you are: `/` all, `/favorites`, `/book/<owner>/<slug>`, `/group/<name>`,
// `/duplicates`, `/transfer`, `/lists` (phones), `/settings`; `?c=<id>` is the open card, `&edit=1` its form,
// `?new=1` a new one, `?q=` the search. Keys: / searches, n new, e edit, ? lists the keys.
import { useEffect, useMemo, useRef } from "react";
import { api, type Book, type Contact, type Me, type Settings } from "./api";
import { Avatar, CardView } from "./card";
import { matches, groupPath, sections, type Section } from "./contacts";
import { useData } from "./data";
import { ContactEditor } from "./editor";
import { CaretRight, Copy, Download, Hashtag, Plus, Share, Star, Trash, Upload, UserPlus, Users, UsersGroup, Info, Pencil } from "./icons";
import { t } from "./i18n";
import { canEdit, deleteBook, deleteGroup, editBook, editMembers, exportBook, importInto, isOwner, newBook, renameGroup, shareBook } from "./manage";
import { DuplicatesPage, SettingsPage, TransferPage } from "./pages";
import { link, navigate, useLocation } from "./router";
import { NotificationsPage, useNotifier } from "./notifications";
import { appName, Dropdown, MoreButton, PageHead, Shell, SideNav, type Place } from "./shell";
import { dialogOpen, Empty, setTitle } from "./ui";
import { fail } from "./undo";

type Scope =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "book"; id: string }
  | { kind: "group"; name: string }
  | { kind: "duplicates" }
  | { kind: "transfer" }
  | { kind: "lists" }
  | { kind: "notifications" }
  | { kind: "settings" };

function parse(path: string): Scope | { redirect: string } {
  const parts = path.split("?")[0].split("/").filter(Boolean).map(decodeURIComponent);
  const [a, b, c, d] = parts;
  switch (a) {
    case undefined:
    case "search":
      return { kind: "all" };
    case "favorites":
      return { kind: "favorites" };
    case "book":
      return b && c ? { kind: "book", id: `${b}/${c}` } : { kind: "all" };
    case "group":
      return b ? { kind: "group", name: b } : { kind: "all" };
    case "duplicates":
      return { kind: "duplicates" };
    case "transfer":
      return { kind: "transfer" };
    case "lists":
      return { kind: "lists" };
    case "notifications":
      return { kind: "notifications" };
    case "settings":
      return { kind: "settings" };
    case "contact":
      return b && c && d ? { redirect: `/?c=${encodeURIComponent(`${b}/${c}/${d}`)}` } : { kind: "all" };
    default:
      return { kind: "all" };
  }
}

const listScope = (s: Scope) => s.kind === "all" || s.kind === "favorites" || s.kind === "book" || s.kind === "group";

/** The address with some of its query changed (`null` removes a key). */
function withQuery(path: string, change: Record<string, string | null>) {
  const [p, q = ""] = path.split("?");
  const u = new URLSearchParams(q);
  for (const [k, v] of Object.entries(change)) {
    if (v === null) u.delete(k);
    else u.set(k, v);
  }
  const s = u.toString();
  return p + (s ? `?${s}` : "");
}

export const useContacts = () => useData<Contact[]>("contacts", api.contacts);
export const useBooks = () => useData<Book[]>("books", api.books);

/** The groups (labels) in the contacts you can see, with their counts. */
const groupsOf = (all: Contact[]) => {
  const m = new Map<string, number>();
  for (const c of all) for (const g of c.groups) m.set(g, (m.get(g) ?? 0) + 1);
  return [...m].map(([name, count]) => ({ name, count })).sort((a, b) => a.name.localeCompare(b.name));
};

function BookRow({ b, active }: { b: Book; active: boolean }) {
  const to = `/book/${b.id}`;
  return (
    <li className="ct-nav-row" data-active={active} style={{ "--c": b.color } as React.CSSProperties}>
      <a href={to} className="ct-nav-link" aria-current={active ? "page" : undefined} onClick={(e) => link(e, to)}>
        <span className="ct-dot" />
        <span className="ct-nav-name">{b.name}</span>
        {b.grants.length > 0 && <Share size={13} className="ct-nav-shared" aria-label={t("contacts.side.is_shared", "Shared")} />}
        <span className="ct-nav-count figures">{b.count}</span>
      </a>
      <MoreButton className="icon-btn small ct-nav-more" label={t("contacts.side.options", "Options for {name}", { name: b.name })}>
        {(isOwner(b) || (b.family && canEdit(b))) && (
          <Dropdown.Item className="menu-item" onSelect={() => editBook(b)}>
            <Info size={17} /> {t("contacts.manage.info", "Info")}
          </Dropdown.Item>
        )}
        {b.role === "owner" && !b.family && (
          <Dropdown.Item className="menu-item" onSelect={() => shareBook(b)}>
            <Share size={17} /> {t("contacts.manage.share", "Share")}
          </Dropdown.Item>
        )}
        <Dropdown.Item className="menu-item" onSelect={() => exportBook(b, "vcard")}>
          <Download size={17} /> {t("contacts.manage.export_vcard", "Export as vCard")}
        </Dropdown.Item>
        <Dropdown.Item className="menu-item" onSelect={() => exportBook(b, "csv")}>
          <Download size={17} /> {t("contacts.manage.export_csv", "Export as CSV")}
        </Dropdown.Item>
        {canEdit(b) && (
          <Dropdown.Item className="menu-item" onSelect={() => importInto(b)}>
            <Upload size={17} /> {t("contacts.manage.import", "Import a file…")}
          </Dropdown.Item>
        )}
        <Dropdown.Separator className="menu-sep" />
        <Dropdown.Item className="menu-item danger" onSelect={() => void deleteBook(b)}>
          <Trash size={17} /> {b.role === "owner" || b.family ? t("contacts.manage.delete", "Delete") : t("contacts.manage.leave", "Leave")}
        </Dropdown.Item>
      </MoreButton>
    </li>
  );
}

/** Address books and groups: the sidebar's extras, and a page of their own on phones. */
function NavLists({ scope, books, all }: { scope: Scope; books: Book[]; all: Contact[] }) {
  const groups = groupsOf(all);
  const own = books.filter((b) => !b.family && b.role === "owner");
  const family = books.filter((b) => b.family);
  const shared = books.filter((b) => !b.family && b.role !== "owner");
  const section = (title: string, list: Book[], add?: boolean) =>
    list.length === 0 && !add ? null : (
      <section className="ct-nav-group" key={title}>
        <div className="ct-nav-head">
          <h3 className="side-title">{title}</h3>
          {add && (
            <button type="button" className="icon-btn small" onClick={newBook} aria-label={t("contacts.manage.new", "New address book")}>
              <Plus size={16} />
            </button>
          )}
        </div>
        <ul className="ct-nav-list">
          {list.map((b) => (
            <BookRow key={b.id} b={b} active={scope.kind === "book" && scope.id === b.id} />
          ))}
        </ul>
      </section>
    );
  return (
    <div className="ct-books">
      {section(t("contacts.side.mine", "My address books"), own, true)}
      {section(t("contacts.side.family", "Family"), family)}
      {section(t("contacts.side.shared", "Shared with me"), shared)}
      <section className="ct-nav-group">
        <div className="ct-nav-head">
          <h3 className="side-title">{t("contacts.side.groups", "Groups")}</h3>
          <button type="button" className="icon-btn small" onClick={() => editMembers("", all, (n) => navigate(groupPath(n)))} aria-label={t("contacts.group.new", "New group")}>
            <Plus size={16} />
          </button>
        </div>
        <ul className="ct-nav-list">
          {groups.length === 0 && <li className="muted ct-nav-empty">{t("contacts.side.no_groups", "Groups you make show here.")}</li>}
          {groups.map((g) => {
            const active = scope.kind === "group" && scope.name === g.name;
            return (
              <li key={g.name} className="ct-nav-row" data-active={active}>
                <a href={groupPath(g.name)} className="ct-nav-link" aria-current={active ? "page" : undefined} onClick={(e) => link(e, groupPath(g.name))}>
                  <UsersGroup size={16} />
                  <span className="ct-nav-name">{g.name}</span>
                  <span className="ct-nav-count figures">{g.count}</span>
                </a>
                <MoreButton className="icon-btn small ct-nav-more" label={t("contacts.side.options", "Options for {name}", { name: g.name })}>
                  <Dropdown.Item className="menu-item" onSelect={() => editMembers(g.name, all, () => undefined)}>
                    <UserPlus size={17} /> {t("contacts.group.edit_members", "People in the group…")}
                  </Dropdown.Item>
                  <Dropdown.Item className="menu-item" onSelect={() => renameGroup(g.name, (to) => active && navigate(groupPath(to), { replace: true }))}>
                    <Pencil size={17} /> {t("contacts.group.rename", "Rename the group")}
                  </Dropdown.Item>
                  <Dropdown.Separator className="menu-sep" />
                  <Dropdown.Item className="menu-item danger" onSelect={() => void deleteGroup(g.name, () => active && navigate("/", { replace: true }))}>
                    <Trash size={17} /> {t("contacts.manage.delete", "Delete")}
                  </Dropdown.Item>
                </MoreButton>
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}

function ListsPage({ scope, books, all }: { scope: Scope; books: Book[]; all: Contact[] }) {
  return (
    <div className="page lists-home settings">
      <PageHead title={t("contacts.side.lists", "Books and groups")} />
      <NavLists scope={scope} books={books} all={all} />
      <section className="group">
        <ul className="cells">
          {[
            ["/duplicates", t("contacts.dup.title", "Duplicates"), Copy],
            ["/transfer", t("contacts.transfer.title", "Import & export"), Upload],
          ].map(([to, label, I]) => {
            const Icon = I as typeof Copy;
            return (
              <li key={to as string} className="with-chip">
                <a className="row" href={to as string} onClick={(e) => link(e, to as string)}>
                  <span className="icon-chip">
                    <Icon size={17} />
                  </span>
                  <span className="text">{label as string}</span>
                  <CaretRight className="chev" size={16} />
                </a>
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}

function Row({ c, selected, onOpen }: { c: Contact; selected: boolean; onOpen: () => void }) {
  return (
    <li>
      <button type="button" className="ct-row" data-selected={selected || undefined} onClick={onOpen} aria-current={selected ? "true" : undefined}>
        <Avatar c={c} size={40} />
        <span className="ct-row-text">
          <span className="ct-row-name">{c.displayName}</span>
          {c.company && c.kind === "person" ? <span className="ct-row-sub">{c.company}</span> : null}
        </span>
        {c.favorite && <Star size={14} weight="fill" className="star-on" aria-label={t("contacts.card.favorite_is", "Favourite")} />}
      </button>
    </li>
  );
}

function ListPane({ list, favorites, selected, onOpen, empty }: { list: Section[]; favorites: Contact[]; selected: string | null; onOpen: (id: string) => void; empty: React.ReactNode }) {
  const scroller = useRef<HTMLDivElement>(null);
  const letters = list.map((s) => s.letter);
  const jump = (l: string) => scroller.current?.querySelector(`[data-letter="${CSS.escape(l)}"]`)?.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  if (list.length === 0) return <div className="ct-list">{empty}</div>;
  return (
    <div className="ct-list" ref={scroller}>
      <div className="ct-list-body">
        {favorites.length > 0 && (
          <ul className="ct-favs" aria-label={t("contacts.side.favorites", "Favourites")}>
            {favorites.map((c) => (
              <li key={c.id}>
                <button type="button" onClick={() => onOpen(c.id)}>
                  <Avatar c={c} size={56} />
                  <span>{c.name.given || c.displayName}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
        {list.map((s) => (
          <section key={s.letter} data-letter={s.letter} className="ct-section">
            <h2 className="ct-letter" id={`ct-${s.letter}`}>
              {s.letter}
            </h2>
            <ul>
              {s.items.map((c) => (
                <Row key={c.id} c={c} selected={selected === c.id} onOpen={() => onOpen(c.id)} />
              ))}
            </ul>
          </section>
        ))}
      </div>
      <nav className="ct-rail" aria-label={t("contacts.list.letters", "Jump to a letter")}>
        {letters.map((l) => (
          <button type="button" key={l} onClick={() => jump(l)} aria-label={l}>
            {l}
          </button>
        ))}
      </nav>
    </div>
  );
}

export function ContactsApp({ me }: { me: Me }) {
  const path = useLocation();
  const parsed = useMemo(() => parse(path), [path]);
  const query = new URLSearchParams(path.split("?")[1] ?? "");
  const q = query.get("q") ?? "";
  const open = query.get("c");
  const creating = query.get("new") === "1";
  const editing = query.get("edit") === "1";
  const { data: all, error } = useContacts();
  const { data: books } = useBooks();
  const { data: settings } = useData<Settings>("settings", api.settings);
  const by = (settings ?? me.settings).sortBy;
  const redirect = "redirect" in parsed ? parsed.redirect : null;
  useEffect(() => {
    if (redirect) navigate(redirect, { replace: true });
  }, [redirect]);
  const scope = useMemo<Scope>(() => ("redirect" in parsed ? { kind: "all" } : parsed), [parsed]);
  const base = path.split("?")[0] || "/";

  const bookList = useMemo(() => books ?? [], [books]);
  const contacts = useMemo(() => all ?? [], [all]);
  const shown = useMemo(() => {
    let l = contacts;
    if (scope.kind === "favorites") l = l.filter((c) => c.favorite);
    else if (scope.kind === "book") l = l.filter((c) => c.book === scope.id);
    else if (scope.kind === "group") l = l.filter((c) => c.groups.includes(scope.name));
    if (q) l = l.filter((c) => matches(c, q));
    return l;
  }, [contacts, scope, q]);
  const secs = useMemo(() => sections(shown, by), [shown, by]);
  const selected = open ? (contacts.find((c) => c.id === open) ?? null) : null;
  const { data: fetched } = useData<Contact>(open && !selected && all ? `contact:${open}` : null, () => api.contact(open!));
  const current = selected ?? fetched ?? null;

  const defaultBook = (): string => {
    if (scope.kind === "book") {
      const b = bookList.find((x) => x.id === scope.id);
      if (b && canEdit(b)) return b.id;
    }
    return (bookList.find((b) => canEdit(b) && b.role === "owner" && !b.family) ?? bookList.find(canEdit))?.id ?? "";
  };
  const go = (change: Record<string, string | null>) => navigate(withQuery(path, change));
  const startNew = () => {
    if (!bookList.some(canEdit)) return fail(new Error(t("contacts.edit.no_book", "You have no address book you can add to.")));
    navigate(withQuery(listScope(scope) ? path : "/", { new: "1", c: null, edit: null }));
  };
  const back = () => navigate(withQuery(path, { c: null, edit: null, new: null }), { replace: false });

  const title =
    scope.kind === "notifications"
      ? t("contacts.notify.title", "Notifications")
      : scope.kind === "favorites"
      ? t("contacts.side.favorites", "Favourites")
      : scope.kind === "book"
        ? (bookList.find((b) => b.id === scope.id)?.name ?? "")
        : scope.kind === "group"
          ? scope.name
          : q && base === "/search"
            ? t("contacts.search.title", "Results for “{q}”", { q })
            : t("contacts.side.all", "All contacts");
  useEffect(() => {
    setTitle(`${current && !creating ? current.displayName : title || appName} · ${appName}`);
  }, [title, current, creating]);

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (e.metaKey || e.ctrlKey || e.altKey || dialogOpen() || el?.closest("input, textarea, select, [contenteditable]")) return;
      if (e.key === "/") {
        e.preventDefault();
        dispatchEvent(new Event("ct:search"));
      } else if (e.key === "?") dispatchEvent(new Event("ct:shortcuts"));
      else if (e.key === "n") {
        e.preventDefault();
        startNew();
      } else if (e.key === "e" && current && !current.readonly && !creating && !editing) {
        e.preventDefault();
        go({ edit: "1" });
      } else if (e.key === "Escape" && (editing || creating)) back();
    };
    addEventListener("keydown", on);
    return () => removeEventListener("keydown", on);
  });

  useNotifier();
  const places: Place[] = [
    { path: "/", label: t("contacts.side.all", "All contacts"), icon: Users, count: contacts.length, match: (p) => p === "/" || p === "/search" || p.startsWith("/contact/") },
    { path: "/favorites", label: t("contacts.side.favorites", "Favourites"), icon: Star, count: contacts.filter((c) => c.favorite).length },
    { path: "/duplicates", label: t("contacts.dup.title", "Duplicates"), icon: Copy },
    { path: "/transfer", label: t("contacts.transfer.title", "Import & export"), icon: Upload },
  ];
  const tabs: Place[] = [
    places[0],
    places[1],
    { path: "/lists", label: t("contacts.side.lists_tab", "Lists"), icon: Hashtag, match: (p) => p === "/lists" || p.startsWith("/book/") || p.startsWith("/group/") },
    places[2],
  ];

  const nothingYet = contacts.length === 0 && !q;
  const empty = error ? (
    <p className="muted pad">{error.message}</p>
  ) : !all ? (
    <div className="skeleton-list pad">
      {[60, 45, 52, 38].map((w, i) => (
        <div className="sk-row" key={i}>
          <div className="sk-glyph" />
          <div className="sk-line" style={{ width: `${w}%` }} />
        </div>
      ))}
    </div>
  ) : nothingYet ? (
    <Empty bird="no-contacts" title={t("contacts.list.empty", "No contacts yet")} text={t("contacts.list.empty_text", "Add one, import a file, or add your OwnWing address book to your phone.")}>
      <button type="button" className="btn pill primary" onClick={startNew}>
        <Plus size={16} weight="bold" /> {t("contacts.shell.new", "New contact")}
      </button>
      <button type="button" className="btn pill" onClick={() => navigate("/transfer")}>
        {t("contacts.transfer.title", "Import & export")}
      </button>
    </Empty>
  ) : (
    q ? (
      <Empty bird="nothing-found" title={t("contacts.search.none", "Nothing found")} text={t("contacts.search.none_text", "Try other words.")} />
    ) : (
      <Empty bird={scope.kind === "favorites" ? "no-star" : "no-contacts"} title={scope.kind === "favorites" ? t("contacts.list.no_favorites", "Tap the star on a card to keep someone here.") : t("contacts.list.none_here", "No one here yet.")} />
    )
  );

  const detail = creating ? (
    <ContactEditor key="new" books={bookList} groups={groupsOf(contacts).map((g) => g.name)} defaultBook={defaultBook()} defaultGroup={scope.kind === "group" ? scope.name : undefined} onCancel={back} onDone={(c) => navigate(withQuery(path, { new: null, c: c.id, edit: null }))} />
  ) : current ? (
    editing && !current.readonly ? (
      <ContactEditor key={`${current.id}:${current.etag}`} contact={current} books={bookList} groups={groupsOf(contacts).map((g) => g.name)} defaultBook={current.book} onCancel={() => go({ edit: null })} onDone={() => go({ edit: null })} />
    ) : (
      <CardView key={current.id} c={current} books={bookList} onEdit={() => go({ edit: "1" })} onBack={back} />
    )
  ) : secs.length === 0 ? null : (
    <div className="ct-placeholder">
      <span className="empty-art">
        <img src={`/flock/${open && all ? "gone" : "pick-one"}.svg`} alt="" />
      </span>
      <p>{open && all ? t("contacts.card.gone", "That contact isn't here any more.") : t("contacts.card.pick", "Pick someone from the list.")}</p>
    </div>
  );

  const tools = (
    <>
      {scope.kind === "group" && (
        <button type="button" className="btn pill" onClick={() => editMembers(scope.name, contacts, () => undefined)}>
          <UserPlus size={16} /> {t("contacts.group.edit_members", "People in the group…")}
        </button>
      )}
      {scope.kind === "book" && (() => {
        const b = bookList.find((x) => x.id === scope.id);
        return b && b.role === "owner" && !b.family ? (
          <button type="button" className="btn pill" onClick={() => shareBook(b)}>
            <Share size={16} /> {t("contacts.manage.share", "Share")}
          </button>
        ) : null;
      })()}
    </>
  );

  let body;
  if (scope.kind === "notifications") body = <NotificationsPage />;
  else if (scope.kind === "settings") body = <SettingsPage me={me} />;
  else if (scope.kind === "duplicates") body = <DuplicatesPage />;
  else if (scope.kind === "transfer") body = <TransferPage books={bookList} />;
  else if (scope.kind === "lists") body = <ListsPage scope={scope} books={bookList} all={contacts} />;
  else
    body = (
      <div className="page ct-page" data-detail={open || creating ? "1" : "0"}>
        <PageHead title={title} sub={all ? t("contacts.list.count", "{n, plural, one {# contact} other {# contacts}}", { n: shown.length }) : undefined} tools={tools} />
        <div className="ct">
          <div className="ct-left">
            <ListPane list={secs} favorites={scope.kind === "all" && !q ? contacts.filter((c) => c.favorite) : []} selected={open} onOpen={(id) => navigate(withQuery(path, { c: id, edit: null, new: null }))} empty={empty} />
          </div>
          <div className="ct-right">{detail}</div>
        </div>
      </div>
    );

  return (
    <Shell
      me={me}
      primary={{ label: t("contacts.shell.new", "New contact"), run: startNew }}
      search={t("contacts.shell.search", "Search")}
      tabs={tabs}
      shortcuts={[
        [["/"], t("contacts.keys.search", "Search")],
        [["n"], t("contacts.keys.new", "New contact")],
        [["e"], t("contacts.keys.edit", "Edit the open card")],
        [["Esc"], t("contacts.keys.close", "Close the form")],
        [["?"], t("contacts.shell.shortcuts", "Keyboard shortcuts")],
      ]}
      side={(shown2) => (
        <>
          <SideNav places={places} label={t("contacts.shell.places", "Places")} shown={shown2} />
          <div className="side-extras">
            <NavLists scope={scope} books={bookList} all={contacts} />
          </div>
        </>
      )}
    >
      {body}
    </Shell>
  );
}
