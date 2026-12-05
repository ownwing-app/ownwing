// What someone sees when they open a share link: the photos, a viewer, nothing else.
import { useEffect, useState } from "react";
import { ApiError, api, setShareToken } from "../api";
import { PhotoList } from "./PhotoList";
import { ActionsProvider } from "../actions";
import { Mark } from "../shell";
import { t } from "../i18n";

export function SharePage({ token }: { token: string }) {
  setShareToken(token);
  const [info, setInfo] = useState<{ title?: string; allow_download?: boolean; locked: boolean } | null>(null);
  const [err, setErr] = useState<{ gone: boolean; message: string } | null>(null);
  const [pw, setPw] = useState("");
  const load = () => api.get<{ title?: string; allow_download?: boolean; locked: boolean }>(`/api/public/${token}`).then(setInfo).catch((e) => setErr({ gone: e instanceof ApiError && e.status === 404, message: (e as Error).message }));
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token]);
  if (err) return <main className="login"><div className="login-card"><h1 className="wordmark"><Mark size={44} />Photos</h1><p className="login-lede">{err.gone ? t("photos.share.gone", "This link does not exist (any more).") : err.message}</p></div></main>;
  if (!info) return <div className="boot" />;
  if (info.locked) {
    return (
      <main className="login">
        <form className="login-card" onSubmit={async (e) => { e.preventDefault(); try { await api.post(`/api/public/${token}/unlock`, { password: pw }); load(); } catch (e2) { setErr(null); alert((e2 as Error).message); } }}>
          <h1 className="wordmark"><Mark size={44} />Photos</h1>
          <p className="login-lede">{t("photos.share.locked", "These photos are protected by a password.")}</p>
          <label className="field"><span>{t("photos.share.password", "Password")}</span><input type="password" autoFocus value={pw} onChange={(e) => setPw(e.target.value)} /></label>
          <button className="btn primary wide">{t("photos.common.open", "Open" /* verb */)}</button>
        </form>
      </main>
    );
  }
  return (
    <ActionsProvider>
      <div className="share-page"><header className="mast share-mast"><span className="wordmark"><Mark size={36} />Photos</span><span className="share-title" dir="auto">{info.title}</span></header>
      <main className="page">
        <PhotoList query={`share:${token}`} readonly shareDownload={info.allow_download} emptyText={t("photos.share.empty", "Nothing here.")} />
      </main>
      </div>
    </ActionsProvider>
  );
}
