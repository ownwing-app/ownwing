import { useEffect, useState } from "react";
import { call, deviceKind, lastUsername, type User } from "./api";
import { Mark } from "./marks";
import { OfferPasskey, Redirecting, canUsePlatformPasskey } from "./SignIn";
import { BrandPage, ErrorView, FullLogo, Loading, Spinner } from "./ui";
import { t } from "./i18n";

/** `/setup#<code>`: the first start of a new OwnWing ID. The owner's account is made here, from the
 * one-time link the server printed in its log; no passcode sits in any file. The code stays in the
 * fragment, so it never reaches a log. Once the owner exists this page only points to sign-in. The
 * one sign-in page with the full logo: it is OwnWing's welcome. */
export function Setup() {
  const code = location.hash.slice(1);
  const [needed, setNeeded] = useState<boolean | null>(null);
  const [name, setName] = useState("");
  const [username, setUsername] = useState("");
  const [passcode, setPasscode] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [offer, setOffer] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    document.title = t("setup.doc", "Set up OwnWing · OwnWing ID");
    void call<{ needed: boolean }>("GET", "/api/setup").then((r) => setNeeded(r.ok ? r.data.needed : false));
    // the link pasted into a tab already on /setup
    const reload = () => location.reload();
    window.addEventListener("hashchange", reload);
    return () => window.removeEventListener("hashchange", reload);
  }, []);

  async function create(e: React.FormEvent) {
    e.preventDefault();
    if (passcode !== again) return setError(t("passcode.mismatch", "The two passcodes are different."));
    setBusy(true);
    setError(null);
    const r = await call<{ user: User }>("POST", "/api/setup", { code, name, username: username.trim().toLowerCase(), passcode, device: deviceKind() });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    lastUsername.set(r.data.user.username);
    history.replaceState(null, "", "/setup");
    if (await canUsePlatformPasskey()) setOffer(true);
    else setLeaving(true);
  }

  if (leaving) return <Redirecting to="/" text={t("welcome.opening", "Opening your OwnWing…")} />;
  if (offer) return <OfferPasskey onDone={() => setLeaving(true)} />;
  if (needed === null) return <Loading />;
  if (!needed) {
    return (
      <ErrorView
        art={<Mark kind="home" size={64} />}
        title={t("setup.done.title", "OwnWing is set up")}
        text={t("setup.done.text", "Its owner already has an account. Sign in, or ask your OwnWing admin for an invite.")}
        action={{ label: t("welcome.to_signin", "Go to sign-in"), href: "/signin" }}
      />
    );
  }

  return (
    <BrandPage>
      <header className="brand-head">
        <FullLogo />
        <h1 className="large-title">{t("setup.title", "Welcome to OwnWing")}</h1>
        <p className="body">{t("setup.lede", "Your agentic private cloud. Make the owner's account first; you'll add the rest of your family from People afterwards.")}</p>
      </header>
      {!code ? (
        <>
          <div className="brand-card">
            <p className="body">{t("setup.link", "Open the setup link from the server: {command} prints it. For a new one:", { command: "./ownwing up" })}</p>
            <code className="well cmd">./ownwing setup-link</code>
          </div>
          <p className="hint">{t("setup.link.hint", "It works once, for 15 minutes. OwnWing ID running on its own:")} <code>docker compose exec id ownwing-id setup-link</code></p>
        </>
      ) : (
        <form className="brand-card" onSubmit={create}>
          <div className="field">
            <label htmlFor="name">{t("setup.name", "Your name")}</label>
            <div className="input"><input id="name" autoComplete="name" value={name} onChange={(e) => setName(e.target.value)} required autoFocus /></div>
          </div>
          <div className="field">
            <label htmlFor="user">{t("signin.username", "Username")}</label>
            <div className="input"><span className="prefix">@</span><input id="user" autoComplete="username" autoCapitalize="none" spellCheck={false} value={username} onChange={(e) => setUsername(e.target.value)} required /></div>
            <span className="hint">{t("setup.username.hint", "Lowercase letters, digits or hyphens. You'll type it with your passcode on a new device.")}</span>
          </div>
          <div className="field">
            <label htmlFor="new">{t("signin.passcode", "Passcode")}</label>
            <div className="input"><input id="new" type="password" autoComplete="new-password" value={passcode} onChange={(e) => setPasscode(e.target.value)} required minLength={8} /></div>
            <span className="hint">{t("passcode.hint", "At least 8 characters. A short sentence is easy to remember.")}</span>
          </div>
          <div className="field">
            <label htmlFor="again">{t("passcode.again", "Passcode again")}</label>
            <div className="input"><input id="again" type="password" autoComplete="new-password" value={again} onChange={(e) => setAgain(e.target.value)} required /></div>
          </div>
          <button className="btn primary block" disabled={busy || !name.trim() || !username.trim() || passcode.length < 8 || !again}>{busy ? <Spinner onAccent label={t("setup.creating", "Creating")} /> : t("setup.create", "Create the owner's account")}</button>
          {error && <p className="message error" role="alert">{error}</p>}
        </form>
      )}
    </BrandPage>
  );
}
