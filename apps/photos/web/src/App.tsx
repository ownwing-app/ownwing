// The app: the frame (shell.tsx: top bar and sidebar on wide screens, header and floating tab bar on phones), routes, sign-in.
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Toaster } from "sonner";
import { CaretRight, DotsThree, Folder, FolderOpen, Plus, Trash, Warning } from "./icons";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { api, setSharedAlbum, type Album, type FolderList, type Status } from "./api";
import { SharedAlbumPage, SharedAlbums, SpaceSwitch, setMe, setTogether, useSpace } from "./pages/Together";
import { ActionsProvider, changed, useActions } from "./actions";
import { PhotoList } from "./pages/PhotoList";
import { link, navigate, useLocation } from "./router";
import { gsap, isBooting, markBooted, reduced, useEnter } from "./motion";
import { getPrefs, setTrashDays, useTrashDays } from "./prefs";
import { Empty, MobileTop, PageHead, SideColumn, TabBar, ToTop, TopBar, setTheme, type Account } from "./shell";
import { num, shortDate } from "./format";
import { followAccount, t, speaks, useChosen } from "./i18n";
import { LanguageNotice } from "./i18n/LanguageNotice";
import { Login } from "./pages/Login";
import { CardsSkeleton, GridSkeleton } from "./skeleton";
import { ask } from "./confirm";
import { Notifications } from "./pages/Notifications";
import { startPolling } from "./notifications";
import { useCached } from "./cache";
// pages other than the library load on first visit, so opening the app parses less code
const SearchPage = lazy(() => import("./pages/Search").then((m) => ({ default: m.SearchPage })));
const PeoplePage = lazy(() => import("./pages/People").then((m) => ({ default: m.PeoplePage })));
const PersonPage = lazy(() => import("./pages/People").then((m) => ({ default: m.PersonPage })));
const DeskPage = lazy(() => import("./pages/Desk").then((m) => ({ default: m.DeskPage })));
const SharePage = lazy(() => import("./pages/SharePage").then((m) => ({ default: m.SharePage })));
const MapPage = lazy(() => import("./pages/MapPage"));
const MemoriesPage = lazy(() => import("./pages/Memories").then((m) => ({ default: m.MemoriesPage })));
const HomePage = lazy(() => import("./pages/Home"));
const SettingsPage = lazy(() => import("./pages/Settings"));
const SimilarPage = lazy(() => import("./pages/Similar").then((m) => ({ default: m.SimilarPage })));
const BackupSection = lazy(() => import("./pages/BackupSection").then((m) => ({ default: m.BackupSection })));

/** `GET /api/session`: signed in or not, and once in, the person's light or dark (OwnWing's) and who they are. */
interface Session {
  signed_in: boolean;
  theme?: string;
  /** the person's language (OwnWing's, a BCP 47 tag); null = automatic; absent from an older server */
  locale?: string | null;
  user?: Account & { sub?: string };
  /** behind the gateway: takes part in shared albums, and is in the family (its library) */
  sharing?: boolean;
  family?: boolean;
}

export function App() {
  const [auth, setAuth] = useState<"loading" | "login" | "signed-out" | "in">("loading");
  const [status, setStatus] = useState<Status | null>(null);
  const [account, setAccount] = useState<Account | null>(null);
  const loc = useLocation();
  const chosen = useChosen();
  const path = loc.split("?")[0];

  // the trash's retention, for the words of the confirmations
  useEffect(() => {
    if (auth === "in") api.get<{ trash_days: number }>("/api/settings").then((s) => setTrashDays(s.trash_days)).catch(() => {});
  }, [auth]);

  // opening Photos lands on the page chosen in Settings
  useEffect(() => {
    if (auth === "in" && location.pathname === "/" && !location.search && getPrefs().start === "library") history.replaceState(null, "", "/library");
  }, [auth]);

  // entrances play only for screens reached by navigating, never over the first paint
  useEffect(() => {
    if (auth !== "in") return;
    const t = setTimeout(markBooted, 50);
    // fetch the other pages' code once the library is up, so moving to them never waits on a download
    const idle = window.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 1200));
    idle(() => {
      void import("./pages/Search");
      void import("./pages/People");
      void import("./pages/Desk");
      void import("./pages/MapPage");
      void import("./pages/Memories");
      void import("./pages/Home");
      void import("./pages/Settings");
      void import("./viewer/Editor");
    });
    // iOS only shows :active press states once a touch listener exists
    const noop = () => {};
    document.addEventListener("touchstart", noop, { passive: true });
    // light or dark may have changed in OwnWing while this tab was in the background
    const back = () => {
      if (document.visibilityState === "visible") api.get<Session>("/api/session").then((s) => { if (s.signed_in) { setTheme(s.theme); followAccount(s.locale); } }).catch(() => {});
    };
    document.addEventListener("visibilitychange", back);
    return () => {
      clearTimeout(t);
      document.removeEventListener("touchstart", noop);
      document.removeEventListener("visibilitychange", back);
    };
  }, [auth]);

  const check = () =>
    api
      .get<Session>("/api/session")
      .then((s) => {
        if (s.signed_in) {
          // painted first from this browser's copy (index.html); the server's value wins
          setTheme(s.theme);
          followAccount(s.locale);
          setAccount(s.user ?? null);
          setTogether(s);
          setMe(s.user?.sub);
        }
        setAuth(s.signed_in ? "in" : "login");
      })
      .catch(() => setAuth("login"));
  useEffect(() => {
    if (location.pathname.startsWith("/s/")) return;
    check();
    const out = () => setAuth("login");
    window.addEventListener("photos:signed-out", out);
    return () => window.removeEventListener("photos:signed-out", out);
  }, []);

  // the unread count, and the browser alerts once the person turned them on
  useEffect(() => (auth === "in" ? startPolling() : undefined), [auth]);

  // live updates from the server (outside changes, finished thumbnails)
  useEffect(() => {
    if (auth !== "in") return;
    const loadStatus = () => api.get<Status>("/api/status").then(setStatus).catch(() => {});
    loadStatus();
    const es = new EventSource("/api/events");
    // the first event says where the library stands; only a different number is a change (a
    // reconnect after sleep or a network blip repeats the same number and refreshes nothing)
    let seen: string | null = null;
    let t = 0;
    es.addEventListener("change", (e) => {
      const g = (e as MessageEvent<string>).data;
      if (seen === null || g === seen) {
        seen = g;
        return;
      }
      seen = g;
      clearTimeout(t);
      t = window.setTimeout(() => {
        changed();
        loadStatus();
      }, 400);
    });
    return () => es.close();
  }, [auth]);

  if (path.startsWith("/s/")) return <><Suspense fallback={<div className="boot" />}><SharePage token={path.slice(3)} /></Suspense><Toaster position="bottom-center" toastOptions={{ className: "toast" }} /></>;
  if (auth === "loading") return <div className="boot" />;
  // not signed in: off to OwnWing, except right after signing out here
  if (auth !== "in") return <Login auto={auth === "login"} />;

  // Sign out = sign this browser out of OwnWing (like Google or Apple): Photos' session ends here,
  // then OwnWing's (OpenID Connect logout), which sends the browser back to Photos' front door
  const signOut = async () => {
    await api.post("/api/logout").catch(() => {});
    setAuth("signed-out");
    location.href = "/auth/logout";
  };
  // a shared album's photos come from its own routes
  setSharedAlbum(path.startsWith("/shared/") ? Number(path.split("/")[2]) || null : null);
  let page: ReactNode;
  if (path === "/" || path === "") page = <HomePage status={status} />;
  else if (path === "/notifications") page = <Notifications />;
  else if (path === "/settings") page = <SettingsPage account={account} onSignOut={signOut} />;
  else if (path === "/backup") page = (
    <>
      <PageHead title={t("photos.backup.title", "Backup")} note={t("photos.backup.note", "Phones that back up their camera roll here, from the OwnWing app on the iPhone (Photos › Backup). Pause, rename or forget one here.")}>
        <img className="head-bird" src="/flock/bill.svg" alt="" />
      </PageHead>
      <BackupSection />
    </>
  );
  else if (path === "/library") page = <LibraryPage status={status} />;
  else if (path === "/memories") page = <MemoriesPage />;
  else if (path.startsWith("/memories/")) {
    const sp = new URLSearchParams(loc.split("?")[1] ?? "");
    page = <PhotoList query={`view=range&from=${sp.get("from")}&to=${sp.get("to")}`} emptyBird="no-memories" head={<PageHead title={sp.get("title") ?? t("photos.memory.title", "Memory")} note={sp.get("note") ?? undefined} />} />;
  }
  else if (path === "/favorites") page = <PhotoList query="view=favorites" emptyBird="no-heart" head={<PageHead title={t("photos.favorites.title", "Favorites")} />} emptyText={t("photos.favorites.empty", "Tap the heart on a photo to keep it here.")} />;
  else if (path === "/videos") page = <PhotoList query="view=videos" emptyBird="no-videos" head={<PageHead title={t("photos.videos.title", "Videos")} />} />;
  else if (path === "/live") page = <PhotoList query="view=live" emptyBird="no-videos" head={<PageHead title={t("photos.live.title", "Live Photos")} note={t("photos.live.note", "Photos with their few seconds of motion. Hold LIVE in the viewer to play one.")} />} />;
  else if (path === "/archive") page = <PhotoList query="view=archive" emptyBird="folder-empty" head={<PageHead title={t("photos.archive.title", "Archive")} note={t("photos.archive.note", "Archived photos stay in their folders but leave the library timeline.")} />} emptyText={t("photos.archive.empty", "Nothing archived.")} />;
  else if (path === "/similar") page = <SimilarPage />;
  else if (path === "/pets") page = <PhotoList query="view=pets" emptyBird="no-pets" head={<PageHead title={t("photos.pets.title", "Pets")} note={t("photos.pets.note", "Cats and dogs, as the image model sees them in your photos.")} />} emptyText={t("photos.pets.empty", "No pets found yet.")} />;
  else if (path.startsWith("/like/")) page = <PhotoList query={`view=similar&id=${Number(path.split("/")[2])}`} emptyBird="nothing-found" flat head={<PageHead title={t("photos.like.title", "More like this")} note={t("photos.like.note", "The photos the image model finds closest to this one, closest first.")} />} />;
  else if (path === "/private") page = <PhotoList query="view=private" emptyBird="locked" head={<PageHead title={t("photos.private.title", "Private")} note={t("photos.private.note", "ID documents, cards and other photos found by Photos or marked by you: they stay in their folders, but never show on Home, in Memories or in a share link.")} />} emptyText={t("photos.private.empty", "Nothing private yet. Photos marks ID documents and cards it reads; you can mark any photo from its details.")} />;
  else if (path === "/trash") page = <PhotoList query="view=trash" trash emptyBird="trash-empty" head={<TrashHead />} emptyText={t("photos.trash.empty", "The trash is empty.")} />;
  else if (path.startsWith("/folders")) page = <Folders path={decodeURIComponent(path.slice("/folders".length).replace(/^\//, ""))} />;
  else if (path === "/albums") page = <Albums />;
  else if (path === "/search") {
    const sp = new URLSearchParams(loc.split("?")[1] ?? "");
    page = <SearchPage q={sp.get("q") ?? ""} sort={sp.get("sort") === "date" ? "date" : "relevance"} />;
  } else if (path === "/people") page = <PeoplePage />;
  else if (path === "/desk") page = <DeskPage />;
  else if (path === "/places" || path === "/places/area") {
    // one map for both: a place's photos rise over it in a sheet, so the map never reloads
    const sp = new URLSearchParams(loc.split("?")[1] ?? "");
    const area = path === "/places/area"
      ? { s: sp.get("s") ?? "", n: sp.get("n") ?? "", w: sp.get("w") ?? "", e: sp.get("e") ?? "", title: sp.get("title") ?? t("photos.places.here", "Photos here"), key: ["s", "n", "w", "e"].map((k) => sp.get(k)).join(",") }
      : null;
    page = <Suspense fallback={<div className="map-page" />}><MapPage area={area} /></Suspense>;
  }
  else if (path.startsWith("/people/")) page = <PersonPage id={Number(path.split("/")[2])} />;
  else if (path.startsWith("/albums/")) page = <AlbumPage id={Number(path.split("/")[2])} />;
  else if (path.startsWith("/shared/")) page = <SharedAlbumPage id={Number(path.split("/")[2])} />;
  else page = (
    <>
      <PageHead title={t("photos.notfound.title", "Not found")} />
      <Empty bird="lost" title={t("photos.notfound.note", "That page does not exist.")} />
    </>
  );

  const isPlaces = path === "/places" || path === "/places/area";
  return (
    <ActionsProvider>
      <TopBar path={path} status={status} />
      <SideColumn path={path} status={status} account={account} onSignOut={signOut} />
      <div className={`page-area${isPlaces ? " is-map" : ""}`}>
        <MobileTop path={path} account={account} onSignOut={signOut} />
        {status?.scan_guard && (
          <div className="guard" role="alert">
            <Warning size={18} weight="fill" /> {t("photos.guard", "A scan found {missing} of {present} photos gone at once, so Photos paused instead of removing them. Check that the drive holding the library is mounted.", { missing: num.format(status.scan_guard.would_miss), present: num.format(status.scan_guard.present) })}
          </div>
        )}
        <PageMain className={`page${isPlaces ? " page-map" : COLUMN.has(path) ? " settings" : path === "/notifications" ? " notif-page" : ""}`} key={isPlaces ? "/places" : path === "/search" ? searchKey(loc) : path}><Suspense fallback={<GridSkeleton />}>{page}</Suspense></PageMain>
      </div>
      <ToTop path={path} />
      <TabBar path={path} status={status} />
      <LanguageNotice app="Photos" chosen={chosen} speaks={speaks} />
      <Toaster position="bottom-center" offset={{ bottom: "calc(var(--safe-b) + 24px)" }} mobileOffset={{ bottom: "calc(var(--safe-b) + 92px)" }} toastOptions={{ className: "toast" }} />
    </ActionsProvider>
  );
}

/** Pages that read as one centred column. */
const COLUMN = new Set(["/settings", "/backup"]);

/** A search page is one page per query and order; the open photo (?photo=) is not part of it, so
 *  opening or closing a photo never rebuilds the results. */
const searchKey = (loc: string) => {
  const sp = new URLSearchParams(loc.split("?")[1] ?? "");
  return `/search?${sp.get("q") ?? ""}&${sp.get("sort") ?? ""}`;
};

/**
 * A page arriving: a short fade while its title and cards make their own entrances. Only opacity
 * moves here: a transform or filter on this element would re-anchor the fixed scrubber, selection
 * bar and viewer inside it for the duration.
 */
function PageMain({ className, children }: { className: string; children: ReactNode }) {
  const ref = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (!ref.current || isBooting() || reduced()) return;
    const tw = gsap.fromTo(ref.current, { opacity: 0 }, { opacity: 1, duration: 0.24, ease: "photos.out", clearProps: "opacity" });
    return () => void tw.kill();
  }, []);
  return <main ref={ref} className={className}>{children}</main>;
}

function TrashHead() {
  const days = useTrashDays();
  const empty = async () => {
    const ok = await ask({
      title: t("photos.trash.empty_title", "Empty the trash?"),
      body: (
        <>
          <p>{t("photos.trash.empty_body", "Everything in the trash is deleted from your server for good. Photos cannot restore it afterwards.")}</p>
          <p>{t("photos.trash.empty_snapshots", "If your server keeps snapshots of the library, they may still hold these files.")}</p>
        </>
      ),
      action: t("photos.trash.delete_for_good", "Delete for good"),
      danger: true,
      icon: <Trash size={22} />,
    });
    if (!ok) return;
    await api.post("/api/trash/empty");
    changed();
  };
  return (
    <PageHead title={t("photos.trash.title", "Trash")} note={t("photos.trash.note", "{days, plural, one {Files here are kept apart from the library and deleted for good after # day. Restore puts them back in their folder.} other {Files here are kept apart from the library and deleted for good after # days. Restore puts them back in their folder.}}", { days })}>
      <button className="btn danger" onClick={empty}>{t("photos.trash.empty_button", "Empty the trash")}</button>
    </PageHead>
  );
}


/** The library: your own photos, the family library's, or both (Personal, Family, Both). */
function LibraryPage({ status }: { status: Status | null }) {
  const space = useSpace();
  const query = space === "personal" ? "view=library" : `view=library&space=${space}`;
  return <PhotoList key={space} query={query} head={<LibraryHead status={status} space={space} />}
    emptyText={space === "family" ? t("photos.family.empty", "The family library is empty. Select photos in your library and choose Move to the family library, or let your phone's backup add them (Settings › Family library).") : t("photos.library.empty", "No photos yet. Turn on Backup on your iPhone, or add some to your library folder, and they appear here.")} />;
}

function LibraryHead({ status, space }: { status: Status | null; space: string }) {
  const total = status ? status.photos + status.videos : 0;
  const note = space === "family"
    ? t("photos.family.note", "Everyone in the family sees these photos and can add to them.")
    : space === "both"
      ? t("photos.family.both_note", "Your photos and the family library's, together.")
      : total ? <span className="lib-count figures">{t("photos.library.count", "{count, plural, one {# photo or video} other {# photos and videos}}", { count: total })}</span> : undefined;
  return <PageHead title={t("photos.library.title", "Library")} note={note}><SpaceSwitch /></PageHead>;
}

const hex = (c: number | null | undefined) => (c == null ? undefined : `rgb(${(c >> 16) & 255} ${(c >> 8) & 255} ${c & 255})`);

function Folders({ path }: { path: string }) {
  const [list] = useCached<FolderList>(`/api/folders?path=${encodeURIComponent(path)}`);
  const ref = useEnter<HTMLDivElement>([list?.folders.length ?? 0]);
  const href = folderHref;
  const subs = list?.folders.length ?? 0;
  const note = !path
    ? <>{t("photos.folders.note", "The real folders of your library, exactly as they are on your server.")}</>
    : list && <span className="figures">{[subs && t("photos.folders.subfolders", "{count, plural, one {# folder} other {# folders}}", { count: subs }), list.count && t("photos.folders.items_here", "{count, plural, one {# item here} other {# items here}}", { count: list.count })].filter(Boolean).join(" · ") || t("photos.folders.empty_folder", "Empty folder")}</span>;
  return (
    <>
      <PageHead title={path ? <FolderPath path={path} /> : t("photos.folders.title", "Folders")} note={note} />
      {!list && <CardsSkeleton count={6} />}
      {list && list.folders.length > 0 && (
        <div ref={ref} className="cards folders">
          {list.folders.map((f) => (
            <a key={f.path} data-enter className="card" href={href(f.path)} onClick={(e) => link(e, href(f.path))}>
              <span className="card-photo" style={f.cover ? { backgroundImage: `url(/t/${f.cover}/m)` } : undefined} />
              <span className="card-text">
                <span className="card-title" dir="auto">{f.name}</span>
                <span className="card-meta figures">{f.count ? `${num.format(f.count)} · ${shortDate(f.latest)}` : t("photos.folders.empty", "Empty")}</span>
              </span>
            </a>
          ))}
        </div>
      )}
      {list && list.count > 0 && <PhotoList query={`view=folder&folder=${encodeURIComponent(path)}`} emptyBird="folder-empty" />}
    </>
  );
}

const folderHref = (p: string) => (p ? `/folders/${p.split("/").map(encodeURIComponent).join("/")}` : "/folders");

/** The folder's full path as the page title, like a file manager: every parent is a link, the open
 *  folder is the last part. Deep paths fold their middle into a "…" menu. */
function FolderPath({ path }: { path: string }) {
  const parts = path.split("/");
  const at = (i: number) => parts.slice(0, i + 1).join("/");
  // the root, then up to the last three folders; anything between goes into the menu
  const hidden = parts.length > 4 ? parts.slice(0, parts.length - 3).map((name, i) => ({ name, to: at(i) })) : [];
  const shown = parts.map((name, i) => ({ name, i })).slice(hidden.length);
  const go = (e: React.MouseEvent, to: string) => link(e, folderHref(to));
  return (
    <h1 className="page-title folder-path">
      <nav aria-label={t("photos.folders.path", "Folder path")}>
        <ol>
          <li>
            <a className="fp-part" href="/folders" onClick={(e) => go(e, "")} title={t("photos.nav.library", "Library")}>
              <Folder size={22} weight="regular" className="fp-icon" /> {t("photos.folders.root", "Photos")}
            </a>
          </li>
          {hidden.length > 0 && (
            <li>
              <CaretRight size={18} className="fp-sep" aria-hidden />
              <Dropdown.Root modal={false}>
                <Dropdown.Trigger className="fp-part" aria-label={t("photos.folders.more", "{count, plural, one {# more folder} other {# more folders}}", { count: hidden.length })}><DotsThree size={22} weight="bold" /></Dropdown.Trigger>
                <Dropdown.Portal>
                  <Dropdown.Content className="menu" align="start" sideOffset={8} collisionPadding={12}>
                    {hidden.map((h, i) => (
                      <Dropdown.Item key={h.to} className="menu-item" style={{ paddingInlineStart: 12 + i * 14 }} onSelect={() => navigate(folderHref(h.to))}>
                        <Folder size={18} /> <span dir="auto">{h.name}</span>
                      </Dropdown.Item>
                    ))}
                  </Dropdown.Content>
                </Dropdown.Portal>
              </Dropdown.Root>
            </li>
          )}
          {shown.map(({ name, i }) => {
            const last = i === parts.length - 1;
            return (
              <li key={i}>
                <CaretRight size={18} className="fp-sep" aria-hidden />
                {last ? (
                  <span className="fp-part" aria-current="page" dir="auto"><FolderOpen size={22} weight="fill" className="fp-icon" /> <span className="fp-name">{name}</span></span>
                ) : (
                  <a className="fp-part" href={folderHref(at(i))} onClick={(e) => go(e, at(i))} dir="auto" title={name}><span className="fp-name">{name}</span></a>
                )}
              </li>
            );
          })}
        </ol>
      </nav>
    </h1>
  );
}

function Albums() {
  const [albums] = useCached<Album[]>("/api/albums");
  const ref = useEnter<HTMLDivElement>([albums?.length ?? 0]);
  const create = async () => {
    const name = prompt(t("photos.albums.new_prompt", "Name of the new album"));
    if (!name?.trim()) return;
    const r = await api.post<{ id: number }>("/api/albums", { name: name.trim() });
    navigate(`/albums/${r.id}`);
  };
  return (
    <>
      <PageHead title={t("photos.albums.title", "Albums")} note={t("photos.albums.note", "Albums gather photos from any folder; the files stay where they are.")}>
        <button className="btn primary" onClick={create}><Plus size={17} weight="bold" /> {t("photos.albums.new", "New album")}</button>
      </PageHead>
      {!albums && <CardsSkeleton count={3} className="albums" />}
      {albums && albums.length === 0 && <Empty bird="no-albums" title={t("photos.albums.none", "No albums yet")}><p>{t("photos.albums.empty_hint", "Select photos in the library and choose Add to an album.")}</p></Empty>}
      <div ref={ref} className="cards albums">
        {albums?.map((a) => (
          <a key={a.id} data-enter className="card" href={`/albums/${a.id}`} onClick={(e) => link(e, `/albums/${a.id}`)}>
            <span className="card-photo" style={{ backgroundImage: a.cover ? `url(/t/${a.cover}/l)` : undefined, backgroundColor: hex(a.color) }} />
            <span className="card-text">
              <span className="card-title" dir="auto">{a.name}</span>
              <span className="card-meta figures">{t("photos.albums.photos", "{count, plural, one {# photo} other {# photos}}", { count: a.count })}{a.from ? ` · ${shortDate(a.from)}` : ""}</span>
            </span>
          </a>
        ))}
      </div>
      <SharedAlbums />
    </>
  );
}

function AlbumPage({ id }: { id: number }) {
  const [album, reload] = useCached<{ id: number; name: string; description: string | null }>(`/api/albums/${id}`);
  const rename = async () => {
    const name = prompt(t("photos.albums.name_prompt", "Album name"), album?.name);
    if (!name?.trim()) return;
    await api.patch(`/api/albums/${id}`, { name: name.trim() });
    reload();
    changed();
  };
  const remove = async () => {
    const ok = await ask({
      title: t("photos.albums.delete_title", "Delete the album “{name}”?", { name: album?.name ?? t("photos.albums.default_name", "Album") }),
      body: <p>{t("photos.albums.delete_body", "The album goes away, along with any share links made for it. Its photos stay in your library and their folders; no file is touched.")}</p>,
      action: t("photos.albums.delete", "Delete album"),
      danger: true,
      icon: <Trash size={22} />,
    });
    if (!ok) return;
    await api.del(`/api/albums/${id}`);
    navigate("/albums");
  };
  return (
    <PhotoList query={`view=album&album=${id}`} emptyBird="no-albums" head={
      <PageHead title={album?.name ?? t("photos.albums.default_name", "Album")} note={album?.description ?? undefined}>
        <ShareAlbumButton id={id} title={album?.name} />
        <button className="btn" onClick={rename}>{t("photos.common.rename", "Rename")}</button>
        <button className="btn danger" onClick={remove}>{t("photos.albums.delete", "Delete album")}</button>
      </PageHead>
    } emptyText={t("photos.albums.empty_one", "This album is empty. Select photos in the library and choose Add to an album.")} />
  );
}

function ShareAlbumButton({ id, title }: { id: number; title?: string }) {
  const actions = useActions();
  return <button className="btn" onClick={() => actions.open({ kind: "share", albumId: id, title })}>{t("photos.common.share", "Share")}</button>;
}
