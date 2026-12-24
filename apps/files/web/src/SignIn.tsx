// Signing in, waiting for OwnWing, and what stops Files from opening: OwnWing's quiet pages (the ownwing-design
// skill, brand-moments.md): a bird on OwnWing's blue floor, a line, a way on. The servers draw the same (page.rs).
import type { ReactNode } from "react";
import { signIn, signOut, stayHere, type Me } from "./api";
import { t } from "./i18n";

type Bird = "owen" | "owen-think" | "owen-sleep" | "luna" | "bill";

export function Moment({ bird, children }: { bird: Bird; children: ReactNode }) {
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

/** Signed out (after Sign out, or a cancelled trip): the button, never an automatic bounce. */
export function Login() {
  return (
    <Moment bird="owen">
      <h1 className="ow-title">{t("files.signin.title", "Sign in to Files")}</h1>
      <p className="ow-text">{t("files.signin.intro", "Your files on your own server: one drive for you, on OwnWing.")}</p>
      <button type="button" className="ow-btn" onClick={signIn}>
        {t("files.signin.continue", "Continue with OwnWing")}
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
        {t("files.signin.leaving", "Taking you to OwnWing to sign in…")}
      </p>
      <button
        type="button"
        className="ow-text-btn ow-later"
        onClick={() => {
          stayHere();
          onCancel();
        }}
      >
        {t("files.cancel", "Cancel")}
      </button>
    </Moment>
  );
}

/** What stops Files from opening: a bird, a title, one sentence, one button. */
function Problem({ bird, title, text, action, onAction }: { bird: Bird; title: string; text: string; action: string; onAction: () => void }) {
  return (
    <Moment bird={bird}>
      <h1 className="ow-title">{title}</h1>
      <p className="ow-text" role="alert">
        {text}
      </p>
      <button type="button" className="ow-btn" onClick={onAction}>
        {action}
      </button>
    </Moment>
  );
}

/** Files couldn't say who you are (the server, the network). */
export function CantOpen({ error }: { error: string }) {
  return <Problem bird="owen-sleep" title={t("files.cant_open.title", "Files couldn't open")} text={error} action={t("files.try_again", "Try again")} onAction={signIn} />;
}

/** Signed in, but the OwnWing role has no drive of their own. */
export function NoDrive({ me }: { me: Me }) {
  const first = me.person.name.split(" ")[0];
  return (
    <Problem
      bird="luna"
      title={t("files.no_drive.title", "No drive for you yet, {name}", { name: first })}
      text={t("files.no_drive.text", "Your OwnWing role doesn't include a drive of your own, and sharing comes in a later version of Files. Ask an admin for the “Own drive” role.")}
      action={t("files.menu.sign_out", "Sign out")}
      onAction={signOut}
    />
  );
}
