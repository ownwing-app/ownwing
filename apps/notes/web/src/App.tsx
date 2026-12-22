// Notes' app: signed in through OwnWing, the frame, the pages, the keyboard and the dialogs.
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Toaster } from "sonner";
import { api, ApiError, signIn, signedOut, type Me } from "./api";
import * as act from "./actions";
import { Dialogs } from "./Dialogs";
import { applyTheme, toggleSidebar, useLook } from "./look";
import { markBooted } from "./motion";
import { navigate, useLocation } from "./router";
import { MobileTop, SideColumn, TabBar, TopBar } from "./shell";
import { CantOpen, Leaving, Login, NoNotes } from "./SignIn";
import { dialog, me as meStore, useVersion } from "./store";
import { followAccount, useLocale, speaks, useChosen } from "./i18n";
import { LanguageNotice } from "./i18n/LanguageNotice";
import { FolderPage, FoldersPage, Place, SearchPage, TagPage } from "./pages/Lists";
import { Settings } from "./pages/Settings";
import { Notifications } from "./pages/Notifications";
import { startPolling } from "./notifications";

// the editor (TipTap, Yjs) loads with the first note opened, not with the lists
const NotePage = lazy(() => import("./pages/NotePage").then((m) => ({ default: m.NotePage })));

type Auth = { state: "loading" } | { state: "leaving" } | { state: "in"; me: Me } | { state: "out"; error?: string };

export function App() {
  const [auth, setAuth] = useState<Auth>({ state: "loading" });
  const v = useVersion();
  const locale = useLocale();
  const last = useRef(0);
  const [wake, setWake] = useState(0);
  useEffect(() => {
    const on = () => document.visibilityState === "visible" && setWake((n) => n + 1);
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  // who is signed in, their light or dark and language; again (at most every few seconds) after
  // changes, for the storage figures
  useEffect(() => {
    if (auth.state === "in" && Date.now() - last.current < 4000) return;
    last.current = Date.now();
    api.get<Me>("/api/me").then(
      (me) => {
        applyTheme(me.theme);
        followAccount(me.locale ?? null);
        meStore.set(me);
        setAuth({ state: "in", me });
      },
      (e) => {
        if (e instanceof ApiError && e.status === 401) {
          if (signedOut(location.search)) setAuth({ state: "out" });
          else {
            setAuth({ state: "leaving" });
            signIn();
          }
        } else if (auth.state !== "in") setAuth({ state: "out", error: (e as Error).message });
      },
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [v, wake]);
  useEffect(() => {
    if (auth.state === "in") requestAnimationFrame(markBooted);
  }, [auth.state]);

  if (auth.state === "loading") return <div className="boot" />;
  if (auth.state === "leaving") return <Leaving onCancel={() => setAuth({ state: "out" })} />;
  if (auth.state === "out") return auth.error ? <CantOpen error={auth.error} /> : <Login />;
  if (!auth.me.scopes.includes("notes") && !auth.me.scopes.includes("shared")) return <NoNotes me={auth.me} />;
  return <Signed key={locale} me={auth.me} />;
}

/** `/new` (the hub's quick note): a new empty note, opened in place of this address. */
function NewNote() {
  const once = useRef(false);
  useEffect(() => {
    if (once.current) return;
    once.current = true;
    void act.newNote(null, true);
  }, []);
  return <div className="page note-page" aria-busy />;
}

function Signed({ me }: { me: Me }) {
  const chosen = useChosen();
  const path = useLocation();
  const route = path.split("?")[0];
  const { view, setView } = useLook();
  useKeys(view === "list" ? () => setView("grid") : () => setView("list"));
  const days = me.trashDays ?? 30;
  useEffect(startPolling, []);
  let page: React.ReactNode;
  if (route === "/") page = <Place view="all" trashDays={days} />;
  else if (route === "/pinned") page = <Place view="pinned" trashDays={days} />;
  else if (route === "/recent") page = <Place view="recent" trashDays={days} />;
  else if (route === "/shared") page = <Place view="shared" trashDays={days} />;
  else if (route === "/locked") page = <Place view="locked" trashDays={days} />;
  else if (route === "/trash") page = <Place view="trash" trashDays={days} />;
  else if (route === "/folders") page = <FoldersPage />;
  else if (route.startsWith("/folder/")) page = <FolderPage key={route} id={decodeURIComponent(route.slice(8))} />;
  else if (route.startsWith("/note/")) page = <NotePage key={route} id={decodeURIComponent(route.slice(6))} me={me} />;
  else if (route.startsWith("/tag/")) page = <TagPage key={route} tag={decodeURIComponent(route.slice(5))} />;
  else if (route === "/search") page = <SearchPage />;
  else if (route === "/new") page = <NewNote />;
  else if (route === "/notifications") page = <Notifications />;
  else if (route === "/settings") page = <Settings me={me} />;
  else page = <Place view="all" trashDays={days} />;
  return (
    <>
      <div className="frame-edge" aria-hidden />
      <TopBar />
      <SideColumn me={me} />
      <MobileTop me={me} />
      <main className="page-area">
        <Suspense fallback={<div className="page note-page" aria-busy />}>{page}</Suspense>
      </main>
      <TabBar />
      <LanguageNotice app="Notes" chosen={chosen} speaks={speaks} />
      <Dialogs />
      <Toaster position="bottom-center" toastOptions={{ className: "toast" }} offset={{ bottom: 24 }} mobileOffset={{ bottom: 96 }} />
    </>
  );
}

/** Shortcuts on every page: / search, N a new note, V list or gallery, g then a place, ⌘\ the sidebar. */
function useKeys(toggleView: () => void) {
  const toggle = useRef(toggleView);
  useEffect(() => {
    toggle.current = toggleView;
  });
  useEffect(() => {
    let g = 0;
    const on = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))) return;
      if (document.querySelector("[data-overlay-open]") || dialog.get()) return;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key === "\\" && matchMedia("(min-width: 768px)").matches) {
        e.preventDefault();
        toggleSidebar();
        return;
      }
      if (mod || e.altKey) return;
      if (Date.now() - g < 900) {
        g = 0;
        const to = { a: "/", p: "/pinned", r: "/recent", s: "/shared", l: "/locked", t: "/trash" }[e.key.toLowerCase()];
        if (to) {
          e.preventDefault();
          navigate(to);
        }
        return;
      }
      switch (e.key) {
        case "/":
          e.preventDefault();
          dispatchEvent(new Event("notes:search"));
          break;
        case "g":
          g = Date.now();
          break;
        case "n":
          e.preventDefault();
          void act.newNote();
          break;
        case "v":
          toggle.current();
          break;
      }
    };
    addEventListener("keydown", on);
    return () => removeEventListener("keydown", on);
  }, []);
}
