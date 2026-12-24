// Signing in, waiting for OwnWing, and what stops Contacts from opening: OwnWing's quiet pages (the ownwing-design
// skill, brand-moments.md): a bird on OwnWing's blue floor, a line, a way on.
import type { ReactNode } from "react";
import { signIn, stayHere } from "./api";
import { appName } from "./shell";
import { t } from "./i18n";

function Moment({ bird, children }: { bird: "owen" | "owen-sleep"; children: ReactNode }) {
  return (
    <main className="ow-moment">
      <div className="ow-sky">
        <span className="ow-logo">
          <img src="/ownwing.svg" alt="OwnWing" />
        </span>
        <img src={`/flock/${bird}.svg`} alt="" />
      </div>
      <div className="ow-column">{children}</div>
    </main>
  );
}

/** Signed out (after Sign out, or a cancelled trip): the button, never an automatic bounce. */
export function Login() {
  return (
    <Moment bird="owen">
      <h1 className="ow-title">{t("contacts.signin.title", "Sign in to {app}", { app: appName })}</h1>
      <p className="ow-text">{t("contacts.signin.intro", "Your people on your own server, shared with your family, synced with your phone, on OwnWing.")}</p>
      <button type="button" className="ow-btn" onClick={signIn}>
        {t("contacts.signin.continue", "Continue with OwnWing")}
      </button>
    </Moment>
  );
}

/** Off to OwnWing (signIn() already left); after 3 s, a way back to the button. */
export function Leaving({ onCancel }: { onCancel: () => void }) {
  return (
    <Moment bird="owen">
      <p className="ow-wait" role="status">
        <span className="ow-spin" aria-hidden />
        {t("contacts.signin.leaving", "Taking you to OwnWing to sign in…")}
      </p>
      <button
        type="button"
        className="ow-text-btn ow-later"
        onClick={() => {
          stayHere();
          onCancel();
        }}
      >
        {t("contacts.shell.cancel", "Cancel")}
      </button>
    </Moment>
  );
}

/** The app couldn't say who you are (the server, the network). */
export function CantOpen({ error }: { error: string }) {
  return (
    <Moment bird="owen-sleep">
      <h1 className="ow-title">{t("contacts.signin.cant_open", "{app} couldn''t open", { app: appName })}</h1>
      <p className="ow-text" role="alert">
        {error}
      </p>
      <button type="button" className="ow-btn" onClick={signIn}>
        {t("contacts.signin.try_again", "Try again")}
      </button>
    </Moment>
  );
}
