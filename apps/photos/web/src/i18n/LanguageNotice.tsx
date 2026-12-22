// "Sample Notes isn't in French yet. Showing English.": what an app says, once, to someone who chose a language
// it doesn't speak (decision 0024). One quiet pill at the foot of the page, in every web app's frame:
// closing it keeps it closed in this browser until they choose another language. Automatic is no
// choice, so it says nothing then.
// The canonical copy is packages/sdk/react/src/i18n/LanguageNotice.tsx, with its .css; `tools/scripts/i18n/i18n
// build` copies both next to each app's own ./index (tools/i18n/apps.json `notice`). Edit it only here.
import { useState } from "react";
import { t, tr } from "./index";
import { languageName, unspoken, type Speaks } from "./runtime";
import "./LanguageNotice.css";

const KEY = "ownwing-language-notice";

function closedFor(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

/** `app`: its name as people see it; `chosen`: the person's language (a BCP 47 tag; none: automatic);
 * `speaks`: the languages the app has. */
export function LanguageNotice({ app, chosen, speaks }: { app: string; chosen: string | null | undefined; speaks: Speaks }) {
  const [closed, setClosed] = useState(closedFor);
  const lacks = unspoken(chosen, speaks);
  if (!lacks || closed === lacks.bcp47) return null;
  const close = () => {
    try {
      localStorage.setItem(KEY, lacks.bcp47);
    } catch {
      /* private browsing: this page only */
    }
    setClosed(lacks.bcp47);
  };
  return (
    <div className="language-notice" role="status">
      <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden>
        <circle cx="12" cy="12" r="9" />
        <path d="M3 12h18M12 3c2.6 2.5 3.9 5.5 3.9 9s-1.3 6.5-3.9 9c-2.6-2.5-3.9-5.5-3.9-9S9.4 5.5 12 3Z" />
      </svg>
      <span>{t("language.notice", "{app} isn’t in {language} yet. Showing English.", { app, language: languageName(lacks.bcp47, tr().lang) })}</span>
      <button type="button" onClick={close} aria-label={t("language.notice.close", "Dismiss")} title={t("language.notice.close", "Dismiss")}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden>
          <path d="M6 6l12 12M18 6L6 18" />
        </svg>
      </button>
    </div>
  );
}
