// One web project, two apps: the server says which (`app` in /api/me, picked by host: calendar.<domain>
// or reminders.<domain>); `?app=reminders` overrides it in development. Signed in through OwnWing,
// then Calendar (src/calendar/) or Reminders (src/reminders/) in the shared frame.
import { useEffect, useState } from "react";
import { Toaster } from "sonner";
import { api, ApiError, signIn, signedOut, type AppName, type Me } from "./api";
import { CalendarApp } from "./calendar/CalendarApp";
import { RemindersApp } from "./reminders/RemindersApp";
import { setWeekStart } from "./format";
import { followAccount, useLocale, speaks, useChosen } from "./i18n";
import { LanguageNotice } from "./i18n/LanguageNotice";
import { applyTheme } from "./look";
import { markBooted } from "./motion";
import { CantOpen, Leaving, Login } from "./SignIn";
import { DialogHost } from "./ui";

type Auth = { state: "loading" } | { state: "leaving" } | { state: "in"; me: Me } | { state: "out"; error?: string };

/** Which app this page is before /api/me answers (public/theme.js read the host or `?app=`). */
const guessed = (): AppName => (document.documentElement.dataset.app === "reminders" ? "reminders" : "calendar");
/** Development: `?app=reminders` (or `?app=calendar`) picks the app on one dev server, for this tab. */
const override = (): AppName | null => {
  let a = new URLSearchParams(location.search).get("app");
  try {
    if (a) sessionStorage.setItem("ownwing-dev-app", a);
    else a = sessionStorage.getItem("ownwing-dev-app");
  } catch {
    /* storage blocked: the address only */
  }
  return a === "reminders" || a === "calendar" ? a : null;
};

export function App() {
  const [auth, setAuth] = useState<Auth>({ state: "loading" });
  const locale = useLocale();
  const chosen = useChosen();
  const [wake, setWake] = useState(0);
  useEffect(() => {
    const on = () => document.visibilityState === "visible" && setWake((n) => n + 1);
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  useEffect(() => {
    api.me().then(
      (me) => {
        applyTheme(me.theme);
        followAccount(me.locale ?? null);
        setWeekStart(me.settings?.weekStart ?? null);
        setAuth({ state: "in", me });
      },
      (e) => {
        if (e instanceof ApiError && e.status === 401) {
          if (signedOut(location.search)) setAuth({ state: "out" });
          else {
            setAuth({ state: "leaving" });
            signIn();
          }
        } else setAuth((a) => (a.state === "in" ? a : { state: "out", error: (e as Error).message }));
      },
    );
  }, [wake]);
  const app: AppName = override() ?? (auth.state === "in" ? auth.me.app : guessed());
  useEffect(() => {
    document.documentElement.dataset.app = app;
    const icon = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
    if (icon) icon.href = `/${app}.svg`;
  }, [app]);
  useEffect(() => {
    if (auth.state === "in") requestAnimationFrame(markBooted);
  }, [auth.state]);

  if (auth.state === "loading") return <div className="boot" />;
  if (auth.state === "leaving") return <Leaving app={app} onCancel={() => setAuth({ state: "out" })} />;
  if (auth.state === "out") return auth.error ? <CantOpen app={app} error={auth.error} /> : <Login app={app} />;
  return (
    <>
      {app === "reminders" ? <RemindersApp key={locale} me={auth.me} /> : <CalendarApp key={locale} me={auth.me} />}
      <LanguageNotice app={app === "reminders" ? "Reminders" : "Calendar"} chosen={chosen} speaks={speaks} />
      <DialogHost />
      <Toaster position="bottom-center" toastOptions={{ className: "toast" }} offset={{ bottom: 24 }} mobileOffset={{ bottom: 96 }} />
    </>
  );
}
