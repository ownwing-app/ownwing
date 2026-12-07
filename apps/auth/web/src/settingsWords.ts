// Settings' small semantic search: the words people use for each place in Settings, beyond what its
// row says ("animation" finds Appearance, "2FA" two-step codes, "logout" devices), and a match that
// forgives a typo. The iPhone (SettingsSearch.swift) and Android (SettingsAccount.kt) keep the same
// words, in the same English, and the same match (SettingsSearchRules): one search on every system.
import { t } from "./i18n";

/** The words that find the Settings place or row `id` (the same ids on the three systems). */
export function settingsWords(id: string): string {
  switch (id) {
    case "account":
      return t("settings.words.account", "profile, name, photo, avatar, email, me, my account");
    case "passcode":
      return t("settings.words.passcode", "password, PIN, change password, sign in, log in");
    case "two-step":
      return t("settings.words.two_step", "2FA, two-factor, authenticator, one-time code, OTP, verification");
    case "passkeys":
      return t("settings.words.passkeys", "Face ID, Touch ID, fingerprint, Windows Hello, biometrics, security key");
    case "devices":
      return t("settings.words.devices", "phones, computers, sessions, signed in, sign out, log out, logout");
    case "app-passwords":
      return t("settings.words.app_passwords", "CalDAV, CardDAV, WebDAV, Thunderbird, DAVx5, sync, API key, token");
    case "agents":
      return t("settings.words.agents", "AI, MCP, Claude, Codex, coding agent, assistant, LLM");
    case "notifications":
    case "alerts":
      return t("settings.words.notifications", "alerts, bell, badge, push, unread, inbox, notify");
    case "appearance":
      return t("settings.words.appearance", "theme, dark mode, light mode, colours, animation, motion, display, look");
    case "language":
      return t("settings.words.language", "translation, locale, region, English, French, Arabic");
    case "activity":
      return t("settings.words.activity", "history, log, audit, sign-ins, events");
    case "storage":
      return t("settings.words.storage", "space, quota, disk, usage, full, size");
    case "sync":
      return t("settings.words.sync", "calendar, contacts, reminders, CalDAV, CardDAV, phone sync");
    case "people":
      return t("settings.words.people", "users, family, members, accounts, invite, add someone");
    case "groups":
      return t("settings.words.groups", "teams, family, roles");
    case "applications":
      return t("settings.words.applications", "SSO, single sign-on, OpenID, OAuth, clients");
    case "sites":
      return t("settings.words.sites", "proxy, forward auth, protected sites");
    case "server":
      return t("settings.words.server", "address, URL, certificate, version, about");
    case "apps":
      return t("settings.words.apps", "applications, launcher, open an app");
    default:
      return "";
  }
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
const words = (s: string) => fold(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean);

/** At most one letter added, dropped, changed or two swapped (Damerau). */
function near(a: string, b: string): boolean {
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  if (i === a.length || i === b.length) return Math.abs(a.length - b.length) <= 1;
  const swap = a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2);
  return swap || a.slice(i + 1) === b.slice(i + 1) || a.slice(i) === b.slice(i + 1) || a.slice(i + 1) === b.slice(i);
}

/**
 * Whether every word of `query` is in `text`: a word that starts one of its words or (from 3 letters) is inside one, or (from 4 letters) is one
 * typo away from one of them or from the start of one. Case and accents never count.
 */
export function settingsMatch(query: string, text: string): boolean {
  const want = words(query);
  if (!want.length) return false;
  const have = words(text);
  return want.every((w) => have.some((h) => h.startsWith(w) || (w.length >= 3 && h.includes(w)) || (w.length >= 4 && (near(w, h) || near(w, h.slice(0, w.length))))));
}
