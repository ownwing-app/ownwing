// Signing in, and the quiet pages around it: OwnWing's own (the ownwing-design skill), a bird on its blue floor. The
// shapes are shell.css's `.ow-moment`, the same as OwnWing's sign-in and the servers' error pages.
import { useEffect, useState, type ReactNode } from "react";
import { t } from "../i18n";

/** Sign-in goes through OwnWing; the server's /auth/login starts it and brings
 * the browser back to the page it was on. */
function signInWithOwnWing() {
  location.href = "/auth/login?next=" + encodeURIComponent(location.pathname + location.search);
}

const TRIED = "photos:ownwing-signin";
function recentlyTried() {
  try {
    return Date.now() - Number(sessionStorage.getItem(TRIED) ?? 0) < 30_000;
  } catch {
    return false;
  }
}

/** A quiet page: OwnWing's logo, a bird, a line and one thing to do. */
export function Moment({ bird, children }: { bird: "owen" | "owen-think" | "owen-sleep" | "luna"; children: ReactNode }) {
  return (
    <main className="ow-moment">
      <div className="ow-sky">
        <span className="ow-logo">
          <img src="/icons/ownwing.svg" alt="OwnWing" />
        </span>
        <img src={`/flock/${bird}.svg`} alt="" />
      </div>
      <div className="ow-column">{children}</div>
    </main>
  );
}

/** `auto`: go straight to OwnWing (first visit, expired session). After signing out the page
 * waits for the button, so signing out does not bounce straight back in. */
export function Login({ auto }: { auto: boolean }) {
  // a second automatic trip within 30 s means the session did not stick (a cookie problem):
  // stop there and wait for the button rather than loop through OwnWing
  const [go, setGo] = useState(() => auto && !recentlyTried());
  useEffect(() => {
    if (!go) return;
    try {
      sessionStorage.setItem(TRIED, String(Date.now()));
    } catch {
      /* storage off: no loop guard */
    }
    signInWithOwnWing();
  }, [go]);
  if (go) {
    return (
      <Moment bird="owen">
        <p className="ow-wait" role="status">
          <span className="ow-spin" aria-hidden />
          {t("photos.login.going", "Taking you to OwnWing to sign in…")}
        </p>
        {/* still here after 3 s (OwnWing slow or out of reach): a way back to the button */}
        <button
          type="button"
          className="ow-text-btn ow-later"
          onClick={() => {
            window.stop();
            setGo(false);
          }}
        >
          {t("photos.common.cancel", "Cancel")}
        </button>
      </Moment>
    );
  }
  return (
    <Moment bird="owen">
      <h1 className="ow-title">{t("photos.login.title", "Sign in to Photos")}</h1>
      <p className="ow-text">{t("photos.login.lede", "Your library on your own server. Sign in with a passkey (Face ID, Touch ID, Windows Hello or your phone) or your OwnWing passcode.")}</p>
      <button type="button" className="ow-btn" onClick={signInWithOwnWing} autoFocus>
        {t("photos.login.continue", "Continue with OwnWing")}
      </button>
    </Moment>
  );
}
