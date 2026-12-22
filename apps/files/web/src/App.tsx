// Files' app: signed in through OwnWing, the frame, the pages, and what works everywhere (the
// keyboard, files dropped from the computer, the viewer, details, dialogs, uploads).
import { useEffect, useRef, useState } from "react";
import { Toaster } from "sonner";
import { api, ApiError, signIn, signedOut, type Me } from "./api";
import * as act from "./actions";
import { DetailsPane } from "./Details";
import { Dialogs } from "./Dialogs";
import { Upload } from "./icons";
import { applyTheme, toggleSidebar, useLook } from "./look";
import { markBooted } from "./motion";
import { navigate, useLocation } from "./router";
import { MobileTop, SideColumn, TabBar, TopBar, UploadInputs, pickFiles } from "./shell";
import { CantOpen, Leaving, Login, NoDrive } from "./SignIn";
import { listen, useStoreVersion } from "./store";
import { clipboard, dialog, here } from "./ui";
import { UploadTray } from "./UploadTray";
import { enqueue, fromDrop } from "./uploads";
import { followAccount, t, useLocale, speaks, useChosen } from "./i18n";
import { LanguageNotice } from "./i18n/LanguageNotice";
import { Viewer } from "./Viewer";
import { FolderPage } from "./pages/FolderPage";
import { Home } from "./pages/Home";
import { Recent, Search, Starred, TrashPage } from "./pages/Lists";
import { Settings } from "./pages/Settings";
import { Notifications } from "./pages/Notifications";
import { startPolling } from "./notifications";
import { VaultPage } from "./pages/Vault";
import { AskPage } from "./pages/Ask";
import { TidyPage } from "./pages/Tidy";
import { LinksPage, SharedFolder, SharedWithMe } from "./pages/Shared";
import { ShareSheet } from "./ShareSheet";

type Auth = { state: "loading" } | { state: "leaving" } | { state: "in"; me: Me } | { state: "out"; error?: string };

export function App() {
  const [auth, setAuth] = useState<Auth>({ state: "loading" });
  const v = useStoreVersion();
  // the page draws again in a new language (the account's, once /api/me says it)
  const locale = useLocale();
  const last = useRef(0);
  // back to this tab: ask again (light or dark may have changed at OwnWing meanwhile)
  const [wake, setWake] = useState(0);
  useEffect(() => {
    const on = () => document.visibilityState === "visible" && setWake((n) => n + 1);
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  // who is signed in, and their light or dark; again (at most every few seconds) when the drive
  // changes, for the storage figures
  useEffect(() => {
    if (auth.state === "in" && Date.now() - last.current < 4000) return;
    last.current = Date.now();
    api.get<Me>("/api/me").then(
      (me) => {
        applyTheme(me.theme);
        followAccount(me.locale ?? null);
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
    if (auth.state === "in") {
      listen();
      requestAnimationFrame(markBooted);
    }
  }, [auth.state]);

  if (auth.state === "loading") return <div className="boot" />;
  if (auth.state === "leaving") return <Leaving onCancel={() => setAuth({ state: "out" })} />;
  if (auth.state === "out") return auth.error ? <CantOpen error={auth.error} /> : <Login />;
  // a role with only "shared": Shared with me is their Files (sharing, P2)
  if (!auth.me.drive && !auth.me.scopes.includes("shared")) return <NoDrive me={auth.me} />;
  return <Signed key={locale} me={auth.me} />;
}

function Signed({ me }: { me: Me }) {
  const chosen = useChosen();
  const path = useLocation();
  const route = path.split("?")[0];
  const { view, setView } = useLook();
  useEffect(startPolling, []);
  useKeys(view === "list" ? () => setView("grid") : () => setView("list"));
  const dropping = useDropZone();
  let page: React.ReactNode;
  if (route === "/") page = <Home me={me} />;
  else if (route === "/drive" || route === "/drive/") page = <FolderPage id={1} />;
  else if (route.startsWith("/drive/")) page = <FolderPage id={Number(route.slice(7)) || 1} />;
  else if (route === "/recent") page = <Recent />;
  else if (route === "/starred") page = <Starred />;
  else if (route === "/trash") page = <TrashPage days={me.trashDays ?? 30} />;
  else if (route === "/search") page = <Search />;
  else if (route === "/vault") page = <VaultPage />;
  else if (route === "/ask") page = <AskPage />;
  else if (route === "/tidy") page = <TidyPage />;
  else if (route === "/notifications") page = <Notifications />;
  else if (route === "/settings" || route === "/storage") page = <Settings me={me} />;
  else if (route === "/shared" || route === "/shared/") page = <SharedWithMe />;
  else if (route.startsWith("/shared/")) {
    const [key, id] = route.slice(8).split("/");
    page = <SharedFolder key={route} k={key} id={Number(id) || undefined} />;
  } else if (route === "/family" || route.startsWith("/family/")) page = <SharedFolder key={route} k="family" id={Number(route.slice(8)) || undefined} />;
  else if (route === "/links") page = <LinksPage />;
  else page = <FolderPage id={1} />;
  // no drive of their own: only what is shared with them
  if (!me.drive && !route.startsWith("/shared") && !route.startsWith("/family") && route !== "/notifications") page = <SharedWithMe />;
  return (
    <>
      <div className="frame-edge" aria-hidden />
      <TopBar />
      <SideColumn me={me} />
      <MobileTop me={me} />
      <main className="page-area">{page}</main>
      <TabBar />
      <LanguageNotice app="Files" chosen={chosen} speaks={speaks} />
      <UploadInputs />
      <UploadTray />
      <DetailsPane />
      <Viewer />
      <Dialogs />
      <ShareSheet />
      {dropping && (
        <div className="drop-zone" aria-hidden>
          <div className="drop-card">
            <Upload size={30} />
            <strong>{t("files.drop.title", "Drop to upload")}</strong>
            <span>{t("files.drop.into", "into {folder}", { folder: here.get()?.name ?? t("files.my_drive", "My Drive") })}</span>
          </div>
        </div>
      )}
      <Toaster position="bottom-center" toastOptions={{ className: "toast" }} offset={{ bottom: 24 }} mobileOffset={{ bottom: 96 }} />
    </>
  );
}

/** Files dragged in from the computer, anywhere on the page: into the folder on screen. */
function useDropZone() {
  const [on, setOn] = useState(false);
  useEffect(() => {
    let depth = 0;
    const external = (e: DragEvent) => !!e.dataTransfer && e.dataTransfer.types.includes("Files") && !e.dataTransfer.types.includes("application/x-files");
    const enter = (e: DragEvent) => {
      if (!external(e)) return;
      depth++;
      setOn(true);
    };
    const leave = (e: DragEvent) => {
      if (!external(e)) return;
      depth = Math.max(0, depth - 1);
      if (!depth) setOn(false);
    };
    const over = (e: DragEvent) => {
      if (!external(e)) return;
      e.preventDefault();
      e.dataTransfer!.dropEffect = "copy";
    };
    const drop = (e: DragEvent) => {
      if (!external(e)) return;
      e.preventDefault();
      depth = 0;
      setOn(false);
      if (act.lockedHere()) return;
      const to = here.get() ?? { id: 1, name: t("files.my_drive", "My Drive") };
      void fromDrop(e.dataTransfer!).then((picked) => enqueue(picked, to.id, to.name));
    };
    addEventListener("dragenter", enter);
    addEventListener("dragleave", leave);
    addEventListener("dragover", over);
    addEventListener("drop", drop);
    return () => {
      removeEventListener("dragenter", enter);
      removeEventListener("dragleave", leave);
      removeEventListener("dragover", over);
      removeEventListener("drop", drop);
    };
  }, []);
  return on;
}

/** Shortcuts that work on every page (the list's own are in Files.tsx). */
function useKeys(toggleView: () => void) {
  const toggle = useRef(toggleView);
  useEffect(() => {
    toggle.current = toggleView;
  });
  useEffect(() => {
    let g = 0;
    const on = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName))) return;
      if (document.querySelector("[data-overlay-open]") || dialog.get()) return;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key === "\\" && matchMedia("(min-width: 768px)").matches) {
        e.preventDefault();
        toggleSidebar();
        return;
      }
      if (mod && e.key.toLowerCase() === "v" && clipboard.get() && here.get()) {
        e.preventDefault();
        void act.paste(here.get()!.id);
        return;
      }
      if (mod || e.altKey) return;
      if (Date.now() - g < 900) {
        g = 0;
        const to = { h: "/", d: "/drive", r: "/recent", s: "/starred", t: "/trash", w: "/shared", f: "/family", a: "/ask", u: "/tidy" }[e.key.toLowerCase()];
        if (to) {
          e.preventDefault();
          navigate(to);
        }
        return;
      }
      switch (e.key) {
        case "/":
          e.preventDefault();
          dispatchEvent(new Event("files:search"));
          break;
        case "?":
          dialog.set({ kind: "shortcuts" });
          break;
        case "g":
          g = Date.now();
          break;
        case "n":
          e.preventDefault();
          act.newFolder();
          break;
        case "u":
          pickFiles();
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
