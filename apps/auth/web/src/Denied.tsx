import { useEffect, useState } from "react";
import { appName, call } from "./api";
import { AppMark, Glyph } from "./marks";
import { ErrorView } from "./ui";
import { t } from "./i18n";

/** `/denied?app=<id>&why=noaccess|notready`: signed in, but this app (or protected site) isn't
 * theirs (no token was made). Not a failure: the app's mark with a padlock, what to do. */
export function Denied() {
  const q = new URLSearchParams(location.search);
  const app = q.get("app") ?? "";
  // an extension's or a site's name: OwnWing ID knows it (they're signed in to be here)
  const [found, setFound] = useState<{ name: string; site: boolean } | null>(null);
  const name = appName(app) ?? found?.name ?? "this app";
  const notReady = q.get("why") === "notready";
  useEffect(() => {
    document.title = t("denied.doc", "Not available · OwnWing ID");
    if (!app || appName(app)) return;
    void call<{ app: { name: string; detail: string } }>("GET", `/api/consent?client=${encodeURIComponent(app)}`).then((r) => {
      // a protected site has no catalogue entry, so no line about what it is
      if (r.ok) setFound({ name: r.data.app.name, site: !r.data.app.detail });
    });
  }, [app]);
  return (
    <ErrorView
      art={
        <span className="badge-wrap">
          <AppMark id={app} size={64} site={found?.site} />
          <span className="badge"><Glyph kind={notReady ? "clock" : "lock"} size={16} weight={2.2} /></span>
        </span>
      }
      title={notReady ? t("denied.soon.title", "{app} is coming soon", { app: cap(name) }) : t("denied.title", "You don't have {app}", { app: name })}
      text={notReady ? t("denied.soon.text", "{app} doesn't keep everyone's things apart yet, so for now only the owner can open it.", { app: cap(name) }) : t("denied.text", "Ask your OwnWing admin to give you {app}.", { app: name })}
      action={{ label: t("denied.back", "Back to OwnWing"), href: "/" }}
    />
  );
}

const cap = (s: string) => s[0].toUpperCase() + s.slice(1);
