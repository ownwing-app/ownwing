import { useEffect, useState } from "react";
import { call, coreText, safeReturn, targetOf } from "./api";
import { Glyph } from "./marks";
import { Redirecting, TargetMark } from "./SignIn";
import { BrandPage, Loading, Spinner, WithOwnWing } from "./ui";
import { t } from "./i18n";

type Info = { app: { id: string; name: string; detail: string }; scopes: { id: string; label: string }[]; given: boolean };

/** `/consent?client=<id>&return=<the authorize request>`: the consent stage, for an application an
 * admin marked "ask first". Agree once; asked again only if the app would get more. */
export function Consent() {
  const q = new URLSearchParams(location.search);
  const client = q.get("client") ?? "";
  const back = safeReturn(q.get("return"));
  const [info, setInfo] = useState<Info | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [leaving, setLeaving] = useState<string | null>(null);

  useEffect(() => {
    document.title = t("consent.doc", "Allow access · OwnWing ID");
    void call<Info>("GET", `/api/consent?client=${encodeURIComponent(client)}`).then((r) => {
      if (!r.ok) {
        if (r.status === 401) return location.replace(`/signin?return=${encodeURIComponent(location.pathname + location.search)}`);
        return setError(r.error);
      }
      setInfo(r.data);
    });
  }, [client]);

  async function allow() {
    setBusy(true);
    const r = await call("POST", "/api/consent", { client });
    if (!r.ok) {
      setBusy(false);
      return setError(r.error);
    }
    setLeaving(back ?? "/");
  }

  if (!info) return <Loading error={error} />;
  if (leaving) return <Redirecting to={leaving} text={t("signin.returning", "Returning to {app}…", { app: info.app.name })} />;
  const target = targetOf(back) ?? { id: info.app.id, name: info.app.name, site: false, host: "" };
  return (
    <BrandPage>
      <header className="brand-head">
        <TargetMark target={{ ...target, name: info.app.name }} />
        <h1 className="large-title">{t("consent.title", "Open {app}?", { app: info.app.name })}</h1>
        <WithOwnWing />
        <p className="body">{t("consent.lede", "{app} will know your name and username, and may:", { app: info.app.name })}</p>
      </header>
      <ul className="cells">
        {info.scopes.map((s) => (
          <li key={s.id} className="with-chip">
            <div className="row"><span className="chip green"><Glyph kind="check" size={17} weight={2.4} /></span><span className="text"><span className="title">{coreText(s.label)}</span></span></div>
          </li>
        ))}
      </ul>
      <div className="brand-actions">
        <button className="btn primary block" disabled={busy} onClick={allow}>{busy ? <Spinner onAccent label={t("consent.allowing", "Allowing")} /> : t("consent.allow", "Allow")}</button>
        <a className="text-btn" href="/">{t("signin.not_now", "Not now")}</a>
        {error && <p className="message error" role="alert" style={{ width: "100%" }}>{error}</p>}
      </div>
    </BrandPage>
  );
}
