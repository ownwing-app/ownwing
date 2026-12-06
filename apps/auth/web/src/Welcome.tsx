import { useEffect, useState } from "react";
import { call, deviceKind, lastUsername, type User } from "./api";
import { OfferPasskey, Redirecting, canUsePlatformPasskey } from "./SignIn";
import { Avatar, BrandPage, ErrorView, Loading, Spinner, WithOwnWing } from "./ui";
import { t } from "./i18n";

type Info = { user: User; purpose: "invite" | "reset"; expiresAt: number };

/** `/welcome#<code>`: an invite (choose your passcode) or a reset (choose a new one). The code stays
 * in the fragment, so it never reaches a server log. */
export function Welcome() {
  const code = location.hash.slice(1);
  const [info, setInfo] = useState<Info | null>(null);
  const [error, setError] = useState<string | null>(code ? null : t("welcome.incomplete", "This link is incomplete. Open the whole link you were sent."));
  const [passcode, setPasscode] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [offer, setOffer] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    document.title = t("welcome.doc", "Welcome · OwnWing ID");
    if (!code) return;
    void call<Info>("GET", `/api/welcome?code=${encodeURIComponent(code)}`).then((r) => (r.ok ? setInfo(r.data) : setError(r.error)));
  }, [code]);

  async function choose(e: React.FormEvent) {
    e.preventDefault();
    if (passcode !== again) return setError(t("passcode.mismatch", "The two passcodes are different."));
    setBusy(true);
    setError(null);
    const r = await call<{ user: User }>("POST", "/api/welcome", { code, passcode, device: deviceKind() });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    lastUsername.set(r.data.user.username);
    history.replaceState(null, "", "/welcome");
    if (await canUsePlatformPasskey()) setOffer(true);
    else setLeaving(true);
  }

  if (leaving) return <Redirecting to="/" text={t("welcome.opening", "Opening your OwnWing…")} />;
  if (offer) return <OfferPasskey onDone={() => setLeaving(true)} />;
  if (!info) {
    if (!error) return <Loading />;
    return <ErrorView symbol="link" title={t("welcome.broken", "This link doesn't work")} text={error} action={{ label: t("welcome.to_signin", "Go to sign-in"), href: "/signin" }} />;
  }
  const first = info.user.name.split(" ")[0];
  const invite = info.purpose === "invite";

  return (
    <BrandPage>
      <header className="brand-head">
        <Avatar name={info.user.name} seed={info.user.sub} size={72} />
        <h1 className="large-title">{invite ? t("welcome.title.invite", "Welcome, {name}", { name: first }) : t("welcome.title.reset", "Hi {name}", { name: first })}</h1>
        <WithOwnWing />
        <p className="body">{invite ? t("welcome.lede.invite", "You have an OwnWing account. Choose a passcode to sign in with.") : t("welcome.lede.reset", "Choose a new passcode for your OwnWing account.")}</p>
      </header>
      <form className="brand-card" onSubmit={choose}>
        <div className="field">
          <span className="label">{t("welcome.username", "Your username")}</span>
          <div className="input"><span className="prefix">@</span><input value={info.user.username} readOnly autoComplete="username" name="username" aria-label={t("welcome.username", "Your username")} /></div>
          <span className="hint">{t("welcome.username.hint", "You'll type it with your passcode, on a new device.")}</span>
        </div>
        <div className="field">
          <label htmlFor="new">{invite ? t("signin.passcode", "Passcode") : t("welcome.new_passcode", "New passcode")}</label>
          <div className="input"><input id="new" type="password" autoComplete="new-password" value={passcode} onChange={(e) => setPasscode(e.target.value)} autoFocus required minLength={8} /></div>
          <span className="hint">{t("passcode.hint", "At least 8 characters. A short sentence is easy to remember.")}</span>
        </div>
        <div className="field">
          <label htmlFor="again">{t("passcode.again", "Passcode again")}</label>
          <div className="input"><input id="again" type="password" autoComplete="new-password" value={again} onChange={(e) => setAgain(e.target.value)} required /></div>
        </div>
        <button className="btn primary block" disabled={busy || passcode.length < 8 || !again}>{busy ? <Spinner onAccent label={t("welcome.saving", "Saving")} /> : invite ? t("welcome.create", "Create my account") : t("welcome.save", "Save my passcode")}</button>
        {error && <p className="message error" role="alert">{error}</p>}
      </form>
    </BrandPage>
  );
}
