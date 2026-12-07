// A link's page (`/s/<token>`), for someone without an OwnWing account: what was shared (a file, or
// a folder to look through), or a file request to send files into. It works only at home and on
// the tailnet (the server checks the address); a password unlocks it for a day in this browser.
import { useEffect, useRef, useState } from "react";
import type { Node } from "./api";
import { FileIcon } from "./filelook";
import { bytes, when } from "./format";
import { ArrowLeft, Download, Inbox, Lock, Upload } from "./icons";
import { Mark } from "./shell";
import { uploadVia } from "./sharing";
import { t } from "./i18n";

interface Info {
  link: { kind: "view" | "request"; downloads: boolean; expiresAt: number | null; password: boolean };
  owner: { name: string };
  title: string | null;
  node: Node | null;
  locked: boolean;
}

interface Listing {
  folder: Node;
  path: { id: number; name: string }[];
  items: Node[];
}

class PubError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** The link's own client: no session, no trip to sign-in on a 401 (that is the password). */
async function call<T>(method: string, url: string, body?: unknown, init?: RequestInit): Promise<T> {
  const raw = body instanceof ArrayBuffer || body instanceof Blob;
  const res = await fetch(url, {
    method,
    credentials: "same-origin",
    headers: { "X-Files": "1", ...(body !== undefined && !raw ? { "Content-Type": "application/json" } : {}), ...(init?.headers as Record<string, string> | undefined) },
    body: body === undefined ? undefined : raw ? (body as BodyInit) : JSON.stringify(body),
  }).catch(() => {
    throw new PubError(0, t("files.error.offline", "The server isn't answering. Check your connection."));
  });
  if (!res.ok) {
    let msg = `${res.status}`;
    try {
      msg = (await res.json()).error ?? msg;
    } catch {
      /* not JSON */
    }
    throw new PubError(res.status, msg);
  }
  return (await res.json()) as T;
}
const pub = {
  post: <T,>(url: string, body?: unknown) => call<T>("POST", url, body ?? {}),
  put: <T,>(url: string, body: Blob | ArrayBuffer, init?: RequestInit) => call<T>("PUT", url, body, init),
};

export function PublicPage({ token }: { token: string }) {
  const base = `/api/public/${encodeURIComponent(token)}`;
  const [info, setInfo] = useState<Info | null>(null);
  const [err, setErr] = useState<PubError | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    call<Info>("GET", base).then(
      (r) => (setInfo(r), setErr(null)),
      (e) => setErr(e as PubError),
    );
  }, [base, tick]);
  useEffect(() => {
    document.title = info?.title ?? t("files.public.title", "Shared with you · Files");
  }, [info]);
  return (
    <main className="ow-moment public-page">
      <div className="ow-column public-column">
        <Mark size={52} />
        {err ? (
          <section className="ow-card ow-problem">
            <h1>{err.status === 403 ? t("files.public.home_only.title", "Open this at home") : err.status === 410 ? t("files.public.expired.title", "This link has expired") : t("files.public.gone.title", "This link doesn't work")}</h1>
            <p role="alert">{err.status === 403 ? t("files.public.home_only.text", "This link opens only on the home network or the tailnet of the server it comes from.") : err.message}</p>
          </section>
        ) : !info ? (
          <div className="activity-skel" />
        ) : info.locked ? (
          <Unlock base={base} owner={info.owner.name} onOpen={() => setTick((n) => n + 1)} />
        ) : info.link.kind === "request" ? (
          <Request base={base} info={info} />
        ) : (
          <View base={base} info={info} />
        )}
        <p className="ow-foot">
          <Mark size={18} />
          {t("files.foot", "Files · with OwnWing")}
        </p>
      </div>
    </main>
  );
}

function Unlock({ base, owner, onOpen }: { base: string; owner: string; onOpen: () => void }) {
  const [pw, setPw] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  return (
    <section className="ow-card">
      <h1 className="public-head">
        <Lock size={20} /> {t("files.public.locked", "{owner} shared this with a password", { owner })}
      </h1>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          try {
            await pub.post(`${base}/unlock`, { password: pw });
            onOpen();
          } catch (x) {
            setErr((x as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <input className="field" type="password" value={pw} autoFocus autoComplete="current-password" onChange={(e) => setPw(e.target.value)} aria-label={t("files.public.password", "Password")} placeholder={t("files.public.password", "Password")} />
        {err && <p role="alert" className="public-error">{err}</p>}
        <button className="ow-btn" disabled={busy || !pw}>
          {t("files.public.open", "Open")}
        </button>
      </form>
    </section>
  );
}

const fileUrl = (base: string, n: Node, download = false) => `${base}/files/${n.id}?v=${n.ver}${download ? "&download=1" : ""}`;

function View({ base, info }: { base: string; info: Info }) {
  const root = info.node!;
  const [at, setAt] = useState<number | "root">("root");
  const [list, setList] = useState<Listing | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (!root.folder) return;
    call<Listing>("GET", `${base}/nodes/${at}/children`).then(
      (r) => (setList(r), setErr(null)),
      (e) => setErr((e as Error).message),
    );
  }, [base, at, root.folder]);
  const dl = info.link.downloads;
  return (
    <section className="ow-card public-card">
      <h1 className="public-head">
        <bdi>{list?.folder.name ?? info.title}</bdi>
      </h1>
      <p className="public-sub">
        {t("files.public.from", "Shared by {owner}", { owner: info.owner.name })}
        {!dl && ` · ${t("files.public.no_downloads", "previews only")}`}
      </p>
      {!root.folder ? (
        <div className="public-file">
          <FileIcon node={root} size={40} />
          <span>
            <strong>
              <bdi>{root.name}</bdi>
            </strong>
            <span className="muted">{bytes(root.size)}</span>
          </span>
          <a className="ow-btn" href={fileUrl(base, root)} target="_blank" rel="noopener">
            {t("files.public.preview", "Open")}
          </a>
          {dl && (
            <a className="ow-text-btn" href={fileUrl(base, root, true)} download>
              <Download size={16} /> {t("files.download", "Download")}
            </a>
          )}
        </div>
      ) : (
        <>
          {list && list.path.length > 1 && (
            <button className="ow-text-btn" onClick={() => setAt(list.path.length > 2 ? list.path[list.path.length - 2].id : "root")}>
              <ArrowLeft size={16} /> {list.path[list.path.length - 2].name}
            </button>
          )}
          {err && <p className="public-error">{err}</p>}
          <ul className="public-list">
            {list?.items.map((n) => (
              <li key={n.id}>
                {n.folder ? (
                  <button className="public-row" onClick={() => setAt(n.id)}>
                    <FileIcon node={n} size={22} />
                    <span className="public-name">
                      <bdi>{n.name}</bdi>
                    </span>
                    <span className="muted">{when(n.mtime)}</span>
                  </button>
                ) : (
                  <a className="public-row" href={fileUrl(base, n)} target="_blank" rel="noopener">
                    <FileIcon node={n} size={22} />
                    <span className="public-name">
                      <bdi>{n.name}</bdi>
                    </span>
                    <span className="muted">{bytes(n.size)}</span>
                  </a>
                )}
                {dl && !n.folder && (
                  <a className="icon-btn small" href={fileUrl(base, n, true)} download aria-label={t("files.download", "Download")}>
                    <Download size={16} />
                  </a>
                )}
              </li>
            ))}
          </ul>
          {list && list.items.length === 0 && <p className="muted">{t("files.empty.folder", "This folder is empty")}</p>}
          {dl && list && (
            <a className="ow-btn" href={`${base}/zip?ids=${list.folder.id}`} download>
              <Download size={16} /> {t("files.public.zip", "Download all (ZIP)")}
            </a>
          )}
        </>
      )}
    </section>
  );
}

function Request({ base, info }: { base: string; info: Info }) {
  const [from, setFrom] = useState("");
  const [sent, setSent] = useState<string[]>([]);
  const [busy, setBusy] = useState<{ name: string; part: number } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const send = async (files: FileList | null) => {
    if (!files) return;
    setErr(null);
    for (const f of Array.from(files)) {
      setBusy({ name: f.name, part: 0 });
      try {
        await uploadVia(base, f, { from: from.trim() || undefined }, (p) => setBusy({ name: f.name, part: p }), pub);
        setSent((s) => [...s, f.name]);
      } catch (e) {
        setErr((e as Error).message);
      }
    }
    setBusy(null);
  };
  return (
    <section className="ow-card public-card">
      <h1 className="public-head">
        <Inbox size={22} /> {t("files.public.request.title", "Send files to {owner}", { owner: info.owner.name })}
      </h1>
      <p className="public-sub">{t("files.public.request.text", "They land in “{folder}”. You won't see what's already there.", { folder: info.title ?? "" })}</p>
      <input className="field" value={from} maxLength={80} onChange={(e) => setFrom(e.target.value)} placeholder={t("files.public.request.from", "Your name (optional)")} aria-label={t("files.public.request.from", "Your name (optional)")} />
      <input ref={input} type="file" multiple hidden onChange={(e) => void send(e.target.files).then(() => (e.target.value = ""))} />
      <button className="ow-btn" disabled={!!busy} onClick={() => input.current?.click()}>
        <Upload size={17} /> {busy ? t("files.public.request.sending", "Sending {name}… {percent, number, percent}", { name: busy.name, percent: busy.part }) : t("files.public.request.choose", "Choose files")}
      </button>
      {err && <p role="alert" className="public-error">{err}</p>}
      {sent.length > 0 && (
        <ul className="public-sent">
          {sent.map((n, i) => (
            <li key={i}>{t("files.public.request.sent", "Sent {name}", { name: n })}</li>
          ))}
        </ul>
      )}
    </section>
  );
}
