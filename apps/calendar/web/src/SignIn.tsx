// Signing in, waiting for OwnWing ID, and what stops the app from opening: OwnWing's brand moments
// (the ownwing-design skill), not the app's own look: OwnWing's tokens and the blue accent
// (`.ow-moment` in styles/app.css), the app's mark and "with OwnWing" (as in Files).
import type { ReactNode } from "react";
import { signIn, stayHere, type AppName } from "./api";
import { Mark, appName } from "./shell";
import { t } from "./i18n";

function Moment({ children }: { children: ReactNode }) {
  return (
    <main className="ow-moment">
      <div className="ow-column">{children}</div>
    </main>
  );
}

/** The activity indicator: eight spokes, the brightest leading. */
function Spinner() {
  return (
    <svg className="ow-spin" viewBox="0 0 20 20" aria-hidden>
      <g stroke="currentColor" strokeWidth="2" strokeLinecap="round">
        {[1, 0.24, 0.3, 0.38, 0.48, 0.6, 0.72, 0.86].map((o, i) => (
          <path key={i} d="M10 1.75v3.5" opacity={o} transform={`rotate(${i * 45} 10 10)`} />
        ))}
      </g>
    </svg>
  );
}

/** Signed out (after Sign out, or a cancelled trip): the button, never an automatic bounce. */
export function Login({ app }: { app: AppName }) {
  return (
    <Moment>
      <Mark app={app} size={64} />
      <h1 className="ow-title">{t("calendar.signin.title", "Sign in to {app}", { app: appName(app) })}</h1>
      <p className="ow-with">
        <img src="/ownwing.svg" alt="" width={18} height={18} />
        {t("calendar.signin.with_ownwing", "with OwnWing")}
      </p>
      <section className="ow-card">
        <p>{app === "reminders" ? t("reminders.signin.intro", "Your lists on your own server, shared with your family, on OwnWing.") : t("calendar.signin.intro", "Your days on your own server, shared with your family, on OwnWing.")}</p>
        <button type="button" className="ow-btn" onClick={signIn}>
          {t("calendar.signin.continue", "Continue with OwnWing")}
        </button>
      </section>
      <p className="ow-foot">{t("calendar.signin.foot", "OwnWing ID · private to your server")}</p>
    </Moment>
  );
}

/** Off to OwnWing ID (signIn() already left); after 3 s, a way back to the button. */
export function Leaving({ app, onCancel }: { app: AppName; onCancel: () => void }) {
  return (
    <Moment>
      <Mark app={app} size={64} />
      <p className="ow-wait" role="status">
        <Spinner />
        {t("calendar.signin.leaving", "Taking you to OwnWing ID to sign in…")}
      </p>
      <button
        type="button"
        className="ow-text-btn ow-later"
        onClick={() => {
          stayHere();
          onCancel();
        }}
      >
        {t("calendar.shell.cancel", "Cancel")}
      </button>
    </Moment>
  );
}

const SYMBOLS = {
  failed: (
    <>
      <circle cx="15" cy="15" r="12" />
      <path d="M15 8.5v8" />
      <circle cx="15" cy="21.5" r=".6" fill="currentColor" />
    </>
  ),
  person: (
    <>
      <circle cx="15" cy="10.5" r="4.5" />
      <path d="M6.5 25a8.5 8.5 0 0 1 17 0" />
    </>
  ),
} as const;

/** What stops the app from opening: a symbol in a soft circle, a title, one sentence, one button. */
function Problem({ app, symbol, title, text, action, onAction }: { app: AppName; symbol: keyof typeof SYMBOLS; title: string; text: string; action: string; onAction: () => void }) {
  return (
    <Moment>
      <section className="ow-card ow-problem">
        <div className={symbol === "failed" ? "ow-symbol danger" : "ow-symbol"}>
          <svg viewBox="0 0 30 30" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
            {SYMBOLS[symbol]}
          </svg>
        </div>
        <h1>{title}</h1>
        <p role="alert">{text}</p>
        <button type="button" className="ow-btn" onClick={onAction}>
          {action}
        </button>
      </section>
      <p className="ow-foot">
        <Mark app={app} size={18} />
        {t("calendar.signin.app_foot", "{app} · with OwnWing", { app: appName(app) })}
      </p>
    </Moment>
  );
}

/** The app couldn't say who you are (the server, the network). */
export function CantOpen({ app, error }: { app: AppName; error: string }) {
  return <Problem app={app} symbol="failed" title={t("calendar.signin.cant_open", "{app} couldn''t open", { app: appName(app) })} text={error} action={t("calendar.signin.try_again", "Try again")} onAction={signIn} />;
}
