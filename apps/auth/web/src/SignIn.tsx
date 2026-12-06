import { useEffect, useRef, useState } from "react";
import { startAuthentication, startRegistration } from "@simplewebauthn/browser";
import { call, deviceKind, deviceName, lastUsername, safeReturn, targetOf, unlockMethod, type Challenge, type Me, type Result, type Target } from "./api";
import { AppMark, Glyph, Mark, unlockGlyph } from "./marks";
import { BrandPage, Spinner, Waiting, WithOwnWing } from "./ui";
import { t } from "./i18n";

type Done = Extract<Challenge, { stage: "done" }>;

/** The mark of where a sign-in is headed: the app's own, a protected site's padlock, or OwnWing's. */
export function TargetMark({ target, size = 64 }: { target: Target | null; size?: number }) {
  return target ? <AppMark id={target.id} size={size} site={target.site} /> : <Mark kind="home" size={size} />;
}

/** "Returning to Photos…", "Signing you in…": the moment between a finished sign-in and the app. */
export function Redirecting({ to, text }: { to: string; text?: string }) {
  const target = targetOf(to);
  useEffect(() => {
    location.replace(to);
  }, [to]);
  return (
    <Waiting
      mark={<TargetMark target={target} />}
      text={text ?? (target ? t("signin.returning", "Returning to {app}…", { app: target.name }) : t("signin.signing_in", "Signing you in…"))}
      onCancel={() => {
        window.stop();
        location.replace("/");
      }}
    />
  );
}

/** Sign in: the `authentication` flow (the server's `flows.rs`), one stage at a time. The device's
 * own unlock first (Touch ID, Face ID, …) when anyone has a passkey; a username and passcode
 * otherwise, then the 6-digit code for people who turned two-step codes on. Nothing on this page
 * says who has an account. When an app sent you here, it is named, with its mark. */
export function SignIn() {
  const method = unlockMethod();
  const [target] = useState(() => safeReturn(new URLSearchParams(location.search).get("return")));
  const app = targetOf(target);
  const [me, setMe] = useState<Me | null>(null);
  const [flow, setFlow] = useState<Challenge | null>(null);
  const [usePasscode, setUsePasscode] = useState(false);
  const [username, setUsername] = useState(lastUsername.get());
  const [passcode, setPasscode] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState<"passkey" | "passcode" | "code" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [offer, setOffer] = useState<string | null>(null);
  const [leaving, setLeaving] = useState<string | null>(null);
  const codeRef = useRef<HTMLInputElement>(null);

  /** The flow's first challenge, after a fresh start. */
  function begin(r: Result<Challenge>) {
    if (!r.ok) {
      if (r.setupNeeded) location.replace("/setup");
      else setError(r.error);
      return;
    }
    setFlow(r.data);
    if (r.data.stage === "identification" && !r.data.passkey) setUsePasscode(true);
  }

  useEffect(() => {
    void call<Me>("GET", "/api/me").then(async (r) => {
      if (!r.ok) return setError(r.error);
      // signed in and nobody asked for a fresh check: nothing to do here
      if (r.data.signedIn && !target) return location.replace("/");
      // a new OwnWing ID: nobody to sign in yet, its owner is made on the setup page
      if (r.data.setupNeeded) return location.replace("/setup");
      setMe(r.data);
      const f = await startFlow(target);
      if (!f.ok) return f.setupNeeded ? location.replace("/setup") : setError(f.error);
      setFlow(f.data);
      if (f.data.stage === "identification" && !f.data.passkey) setUsePasscode(true);
    });
  }, [target]);

  useEffect(() => {
    document.title = me?.signedIn ? t("signin.doc.again", "Confirm it's you · OwnWing ID") : app ? t("signin.doc.app", "Sign in to {app} · OwnWing ID", { app: app.name }) : t("signin.doc.title", "Sign in · OwnWing ID");
  }, [me, app]);

  useEffect(() => {
    if (flow?.stage === "totp") codeRef.current?.focus();
  }, [flow?.stage]);

  /** One answer to the current stage; the next challenge, or null after an error (shown). */
  async function answer(body: Record<string, unknown>, from: Challenge): Promise<Challenge | null> {
    const r: Result<Challenge> = await call<Challenge>("POST", "/api/flows/authentication", { id: from.id, ...body });
    if (r.ok) {
      setFlow(r.data);
      return r.data;
    }
    if (r.restart) {
      // took too long, or too many wrong codes: a fresh flow, from the top
      setCode("");
      setPasscode("");
      begin(await startFlow(target));
    }
    setError(r.error);
    return null;
  }

  async function finished(d: Done) {
    lastUsername.set(d.user.username);
    // the device's unlock next time: offered right after a passcode, which is what allows adding one
    if (d.offerPasskey && (await canUsePlatformPasskey())) {
      setBusy(null);
      setOffer(d.redirect);
    } else {
      setLeaving(d.redirect);
    }
  }

  async function withPasskey() {
    if (!flow) return;
    setBusy("passkey");
    setError(null);
    const c = await answer({ stage: "passkey" }, flow);
    if (c?.stage !== "passkey") return setBusy(null);
    try {
      const response = await startAuthentication({ optionsJSON: c.options as Parameters<typeof startAuthentication>[0]["optionsJSON"] });
      const d = await answer({ stage: "passkey", response }, c);
      if (d?.stage === "done") return finished(d);
    } catch {
      setError(t("signin.passkey.cancelled", "{method} was cancelled. Try again, or use your passcode.", { method }));
    }
    setBusy(null);
  }

  async function withPasscode(e: React.FormEvent) {
    e.preventDefault();
    if (!flow) return;
    setBusy("passcode");
    setError(null);
    let c: Challenge | null = flow;
    // the username stage and the passcode stage, from one form
    if (c.stage !== "passcode" || c.username !== username.trim().toLowerCase()) {
      c = await answer({ stage: "identification", username: username.trim().toLowerCase() }, c);
    }
    if (c?.stage === "passcode") c = await answer({ stage: "passcode", passcode }, c);
    setBusy(null);
    if (!c) return;
    setPasscode("");
    if (c.stage === "done") return finished(c);
  }

  async function withCode(e: React.FormEvent) {
    e.preventDefault();
    if (flow?.stage !== "totp") return;
    setBusy("code");
    setError(null);
    const c = await answer({ stage: "totp", code: code.replace(/\s/g, "") }, flow);
    setBusy(null);
    setCode("");
    if (c?.stage === "done") return finished(c);
  }

  if (leaving) return <Redirecting to={leaving} />;
  if (offer) return <OfferPasskey onDone={() => setLeaving(offer)} />;
  const again = !!me?.signedIn;
  const passkeys = flow?.stage === "identification" ? flow.passkey : !!me?.hasPasskeys;

  const head = (title: string, lede?: string) => (
    <header className="brand-head">
      <TargetMark target={app} />
      <h1 className="large-title">{title}</h1>
      {app && <WithOwnWing />}
      {lede && <p className="body">{lede}</p>}
    </header>
  );

  if (flow?.stage === "totp") {
    return (
      <BrandPage>
        {head(t("signin.totp.title", "Enter your code"), t("signin.totp.lede", "The 6-digit code from your authenticator app for OwnWing."))}
        <form className="brand-card" onSubmit={withCode}>
          <div className={`input code`}>
            <input id="code" ref={codeRef} name="one-time-code" aria-label={t("signin.totp.code", "Code")} autoComplete="one-time-code" inputMode="numeric" pattern="[0-9 ]{6,7}" maxLength={7}
              placeholder="000000" value={code} onChange={(e) => setCode(e.target.value)} required />
          </div>
          <button className="btn primary block" disabled={busy !== null || code.replace(/\s/g, "").length !== 6}>{busy ? <Spinner onAccent label={t("signin.checking", "Checking")} /> : t("signin.continue", "Continue")}</button>
          {error && <p className="message error" role="alert">{error}</p>}
        </form>
        <p className="footnote" style={{ textAlign: "center" }}>{t("signin.totp.lost", "Lost it? Your OwnWing admin can turn two-step codes off for you.")}</p>
      </BrandPage>
    );
  }

  const title = again ? t("signin.again", "Confirm it's you") : app ? t("signin.title.app", "Sign in to {app}", { app: app.name }) : t("signin.title", "Sign in to OwnWing");
  const lede = again ? (app ? t("signin.again.lede.app", "{app} needs a fresh sign-in.", { app: app.name }) : t("signin.again.lede", "This needs a fresh sign-in.")) : undefined;

  return (
    <BrandPage>
      {head(title, lede)}
      {!flow && !error && (
        <div className="waiting" style={{ padding: 12 }}><Spinner /></div>
      )}
      {flow && passkeys && !usePasscode && (
        <div className="brand-actions">
          <button className="btn primary block" disabled={busy !== null} onClick={withPasskey}>
            {busy === "passkey" ? <><Spinner onAccent label="" /> {t("signin.waiting_for", "Waiting for {method}…", { method })}</> : <><Glyph kind={unlockGlyph(method)} size={22} weight={2} /> {t("signin.with", "Sign in with {method}", { method })}</>}
          </button>
          {error && <p className="message error" role="alert">{error}</p>}
        </div>
      )}
      {flow && usePasscode && (
        <form onSubmit={withPasscode} className="brand-card">
          <div className="field">
            <label htmlFor="username">{t("signin.username", "Username")}</label>
            <div className="input">
              <input id="username" name="username" autoComplete="username" autoCapitalize="none" autoCorrect="off" spellCheck={false} value={username}
                onChange={(e) => setUsername(e.target.value)} autoFocus={!username} required />
            </div>
          </div>
          <div className="field">
            <label htmlFor="passcode">{t("signin.passcode", "Passcode")}</label>
            <div className="input">
              <input id="passcode" name="password" type="password" autoComplete="current-password" value={passcode}
                onChange={(e) => setPasscode(e.target.value)} autoFocus={!!username} required />
            </div>
          </div>
          <button className="btn primary block" disabled={busy !== null || !passcode || !username.trim()}>
            {busy === "passcode" ? <Spinner onAccent label={t("signin.signing", "Signing in")} /> : t("signin.continue", "Continue")}
          </button>
          {error && <p className="message error" role="alert">{error}</p>}
        </form>
      )}
      {!flow && error && <p className="message error" role="alert">{error}</p>}
      <div className="brand-actions">
        {flow && passkeys && !usePasscode && <button className="text-btn" disabled={busy !== null} onClick={() => setUsePasscode(true)}>{t("signin.use_passcode", "Use a passcode instead")}</button>}
        {flow && passkeys && usePasscode && <button className="text-btn" disabled={busy !== null} onClick={() => { setUsePasscode(false); setError(null); }}>{t("signin.with_instead", "Sign in with {method} instead", { method })}</button>}
        {!again && <p className="footnote" style={{ textAlign: "center", paddingTop: 4 }}>{t("signin.new_here", "New here? Open the invite link you were sent.")}</p>}
      </div>
    </BrandPage>
  );
}

function startFlow(target: string | null): Promise<Result<Challenge>> {
  return call<Challenge>("POST", "/api/flows/authentication", { return: target ?? "/", device: deviceKind() });
}

export async function canUsePlatformPasskey(): Promise<boolean> {
  return !!window.PublicKeyCredential && (await PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable().catch(() => false));
}

/** "Use Face ID next time?", right after a passcode (which is what allows adding a passkey). */
export function OfferPasskey({ onDone }: { onDone: () => void }) {
  const method = unlockMethod();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function turnOn() {
    setBusy(true);
    setError(null);
    const opts = await call<{ options: Parameters<typeof startRegistration>[0]["optionsJSON"] }>("POST", "/api/passkeys/options");
    if (!opts.ok) {
      setBusy(false);
      return setError(opts.error);
    }
    try {
      const response = await startRegistration({ optionsJSON: opts.data.options });
      const r = await call("POST", "/api/passkeys", { response, name: deviceName(), device: deviceKind() });
      if (!r.ok) {
        setBusy(false);
        return setError(r.error);
      }
      onDone();
    } catch {
      setBusy(false);
      setError(t("signin.offer.failed", "{method} wasn't turned on. You can do it later from your account.", { method }));
    }
  }
  return (
    <BrandPage>
      <header className="brand-head">
        <span className="symbol accent"><Glyph kind={unlockGlyph(method)} size={40} weight={1.9} /></span>
        <h1 className="large-title">{t("signin.offer.title", "Use {method} next time?", { method })}</h1>
        <p className="body">{t("signin.offer.lede", "Sign in to every OwnWing app with it, instead of typing your passcode.")}</p>
      </header>
      <div className="brand-actions">
        <button className="btn primary block" disabled={busy} onClick={turnOn}>
          {busy ? <><Spinner onAccent label="" /> {t("signin.waiting_for", "Waiting for {method}…", { method })}</> : t("signin.offer.turn_on", "Turn on {method}", { method })}
        </button>
        <button className="text-btn" disabled={busy} onClick={onDone}>{t("signin.not_now", "Not now")}</button>
        {error && <p className="message error" role="alert" style={{ width: "100%" }}>{error}</p>}
      </div>
    </BrandPage>
  );
}
