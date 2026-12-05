import { useEffect, useState } from "react";
import { Mark } from "../shell";
import { t } from "../i18n";

/** Sign-in goes through OwnWing ID; the server's /auth/login starts it and brings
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

/** The activity indicator: eight spokes, the brightest leading (styles/app.css, `.ow-spin`). */
export function Spinner() {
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

/** `auto`: go straight to OwnWing ID (first visit, expired session). After signing out the page
 * waits for the button, so signing out does not bounce straight back in.
 *
 * Both are OwnWing's brand moments (the ownwing-design skill), not Photos' own look: OwnWing's
 * tokens, the system font and the blue accent (`.ow-moment` in styles/app.css), Photos' mark and
 * "with OwnWing". */
export function Login({ auto }: { auto: boolean }) {
  // a second automatic trip within 30 s means the session did not stick (a cookie problem):
  // stop there and wait for the button rather than loop through OwnWing ID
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
      <main className="ow-moment">
        <div className="ow-column">
          <Mark size={64} />
          <p className="ow-wait" role="status">
            <Spinner />
            {t("photos.login.going", "Taking you to OwnWing ID to sign in…")}
          </p>
          {/* still here after 3 s (OwnWing ID slow or out of reach): a way back to the button */}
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
        </div>
      </main>
    );
  }
  return (
    <main className="ow-moment">
      <div className="ow-column">
        <Mark size={64} />
        <h1 className="ow-title">{t("photos.login.title", "Sign in to Photos")}</h1>
        <p className="ow-with">
          <img src="/icons/ownwing.svg" alt="" width={18} height={18} />
          {t("photos.login.with_ownwing", "with OwnWing")}
        </p>
        <section className="ow-card">
          <p>{t("photos.login.lede", "Your library on your own server. Sign in with a passkey (Face ID, Touch ID, Windows Hello or your phone) or your OwnWing passcode.")}</p>
          <button type="button" className="ow-btn" onClick={signInWithOwnWing} autoFocus>
            {t("photos.login.continue", "Continue with OwnWing")}
          </button>
        </section>
        <p className="ow-foot">{t("photos.login.foot", "OwnWing ID · private to your server")}</p>
      </div>
    </main>
  );
}
