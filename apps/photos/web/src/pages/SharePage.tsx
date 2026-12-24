// What someone sees when they open a share link: the photos, a viewer, nothing else.
import { useEffect, useState, type FormEvent } from "react";
import { ApiError, api, setShareToken } from "../api";
import { PhotoList } from "./PhotoList";
import { ActionsProvider } from "../actions";
import { Mark, PageHead } from "../shell";
import { Moment } from "./Login";
import { t } from "../i18n";

export function SharePage({ token }: { token: string }) {
  setShareToken(token);
  const [info, setInfo] = useState<{ title?: string; allow_download?: boolean; locked: boolean } | null>(null);
  const [err, setErr] = useState<{ gone: boolean; message: string } | null>(null);
  const [pw, setPw] = useState("");
  const [wrong, setWrong] = useState("");
  const load = () => api.get<{ title?: string; allow_download?: boolean; locked: boolean }>(`/api/public/${token}`).then(setInfo).catch((e) => setErr({ gone: e instanceof ApiError && e.status === 404, message: (e as Error).message }));
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token]);
  const unlock = async (e: FormEvent) => {
    e.preventDefault();
    setWrong("");
    try {
      await api.post(`/api/public/${token}/unlock`, { password: pw });
      load();
    } catch (e2) {
      setWrong((e2 as Error).message);
    }
  };
  if (err) {
    return (
      <Moment bird={err.gone ? "gone" : "broken"}>
        <h1 className="ow-title">{err.gone ? t("photos.share.gone", "This link does not exist (any more).") : err.message}</h1>
      </Moment>
    );
  }
  if (!info) return <div className="boot" />;
  if (info.locked) {
    return (
      <Moment bird="locked">
        <h1 className="ow-title">{t("photos.share.locked", "These photos are protected by a password.")}</h1>
        <form className="ow-card" onSubmit={unlock}>
          <input className="field" type="password" autoFocus autoComplete="current-password" value={pw} onChange={(e) => setPw(e.target.value)} aria-label={t("photos.share.password", "Password")} placeholder={t("photos.share.password", "Password")} aria-invalid={!!wrong || undefined} />
          {wrong && <p role="alert" className="share-wrong">{wrong}</p>}
          <button className="ow-btn">{t("photos.common.open", "Open" /* verb */)}</button>
        </form>
      </Moment>
    );
  }
  return (
    <ActionsProvider>
      <header className="share-top">
        <Mark size={38} />
        <span className="wordmark">Photos</span>
      </header>
      <main className="page">
        <PhotoList query={`share:${token}`} readonly shareDownload={info.allow_download} head={<PageHead title={info.title || t("photos.share.title", "Shared photos")} />} emptyText={t("photos.share.empty", "Nothing here.")} />
      </main>
    </ActionsProvider>
  );
}
