// Signed in through OwnWing, then Contacts in the shared frame.
import { useEffect, useState } from "react";
import { Toaster } from "sonner";
import { api, ApiError, signIn, signedOut, type Me } from "./api";
import { ContactsApp } from "./ContactsApp";
import { followAccount, useLocale, speaks, useChosen } from "./i18n";
import { LanguageNotice } from "./i18n/LanguageNotice";
import { applyTheme } from "./look";
import { markBooted } from "./motion";
import { CantOpen, Leaving, Login } from "./SignIn";
import { DialogHost } from "./ui";

type Auth = { state: "loading" } | { state: "leaving" } | { state: "in"; me: Me } | { state: "out"; error?: string };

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
  useEffect(() => {
    if (auth.state === "in") requestAnimationFrame(markBooted);
  }, [auth.state]);

  if (auth.state === "loading") return <div className="boot" />;
  if (auth.state === "leaving") return <Leaving onCancel={() => setAuth({ state: "out" })} />;
  if (auth.state === "out") return auth.error ? <CantOpen error={auth.error} /> : <Login />;
  return (
    <>
      <ContactsApp key={locale} me={auth.me} />
      <LanguageNotice app="Contacts" chosen={chosen} speaks={speaks} />
      <DialogHost />
      <Toaster position="bottom-center" toastOptions={{ className: "toast" }} offset={{ bottom: 24 }} mobileOffset={{ bottom: 92 }} />
    </>
  );
}
