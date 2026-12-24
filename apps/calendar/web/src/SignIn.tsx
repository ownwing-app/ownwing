// Signing in, waiting for OwnWing, and what stops the app from opening: OwnWing's quiet pages (a bird on
// OwnWing's blue floor, a line, a way on).
import type { ReactNode } from "react";
import { signIn, stayHere, type AppName } from "./api";
import { appName } from "./shell";
import { t } from "./i18n";

type Bird = "owen" | "owen-sleep";

function Moment({ bird, children }: { bird: Bird; children: ReactNode }) {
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
export function Login({ app }: { app: AppName }) {
  return (
    <Moment bird="owen">
      <h1 className="ow-title">{t("calendar.signin.title", "Sign in to {app}", { app: appName(app) })}</h1>
      <p className="ow-text">{app === "reminders" ? t("reminders.signin.intro", "Your lists on your own server, shared with your family, on OwnWing.") : t("calendar.signin.intro", "Your days on your own server, shared with your family, on OwnWing.")}</p>
      <button type="button" className="ow-btn" onClick={signIn}>
        {t("calendar.signin.continue", "Continue with OwnWing")}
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
        {t("calendar.signin.leaving", "Taking you to OwnWing to sign in…")}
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

/** The app couldn't say who you are (the server, the network). */
export function CantOpen({ app, error }: { app: AppName; error: string }) {
  return (
    <Moment bird="owen-sleep">
      <h1 className="ow-title">{t("calendar.signin.cant_open", "{app} couldn''t open", { app: appName(app) })}</h1>
      <p className="ow-text" role="alert">
        {error}
      </p>
      <button type="button" className="ow-btn" onClick={signIn}>
        {t("calendar.signin.try_again", "Try again")}
      </button>
    </Moment>
  );
}
