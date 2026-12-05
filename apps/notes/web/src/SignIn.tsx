// Signing in, waiting for OwnWing ID, and what stops Notes from opening: OwnWing's brand moments
// (the ownwing-design skill), not Notes' own look: OwnWing's tokens, the system font and the blue
// accent (`.ow-moment` in styles/app.css), Notes' mark and "with OwnWing".
import type { ReactNode } from "react";
import { signIn, signOut, stayHere, type Me } from "./api";
import { Mark } from "./shell";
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
export function Login() {
  return (
    <Moment>
      <Mark size={64} />
      <h1 className="ow-title">{t("notes.signin.title", "Sign in to Notes")}</h1>
      <p className="ow-with">
        <img src="/icons/ownwing.svg" alt="" width={18} height={18} />
        {t("notes.with_ownwing", "with OwnWing")}
      </p>
      <section className="ow-card">
        <p>{t("notes.signin.intro", "Your notes on your own server: write, share with your family, edit together, on OwnWing.")}</p>
        <button type="button" className="ow-btn" onClick={signIn}>
          {t("notes.signin.continue", "Continue with OwnWing")}
        </button>
      </section>
      <p className="ow-foot">{t("notes.signin.foot", "OwnWing ID · private to your server")}</p>
    </Moment>
  );
}

/** Off to OwnWing ID (signIn() already left); after 3 s, a way back to the button. */
export function Leaving({ onCancel }: { onCancel: () => void }) {
  return (
    <Moment>
      <Mark size={64} />
      <p className="ow-wait" role="status">
        <Spinner />
        {t("notes.signin.leaving", "Taking you to OwnWing ID to sign in…")}
      </p>
      <button
        type="button"
        className="ow-text-btn ow-later"
        onClick={() => {
          stayHere();
          onCancel();
        }}
      >
        {t("notes.cancel", "Cancel")}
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

/** What stops Notes from opening: a symbol in a soft circle, a title, one sentence, one button. */
function Problem({ symbol, title, text, action, onAction }: { symbol: keyof typeof SYMBOLS; title: string; text: string; action: string; onAction: () => void }) {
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
        <Mark size={18} />
        {t("notes.foot", "Notes · with OwnWing")}
      </p>
    </Moment>
  );
}

/** Notes couldn't say who you are (the server, the network). */
export function CantOpen({ error }: { error: string }) {
  return <Problem symbol="failed" title={t("notes.cant_open.title", "Notes couldn't open")} text={error} action={t("notes.try_again", "Try again")} onAction={signIn} />;
}

/** Signed in, but the OwnWing role has no notes of their own. */
export function NoNotes({ me }: { me: Me }) {
  const first = me.person.name.split(" ")[0];
  return (
    <Problem
      symbol="person"
      title={t("notes.no_notes.title", "No notes for you yet, {name}", { name: first })}
      text={t("notes.no_notes.text", "Your OwnWing role doesn't include Notes. Ask an admin for the “Own notes” role.")}
      action={t("notes.menu.sign_out", "Sign out")}
      onAction={signOut}
    />
  );
}
