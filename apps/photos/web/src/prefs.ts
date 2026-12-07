// Preferences kept on this device (the NAS-wide ones live in /api/settings): the page Photos opens
// on and the default view of photo lists. Light or dark and motion are
// not Photos': light or dark is the person's OwnWing setting, motion follows the system.
import { useSyncExternalStore } from "react";
import { t } from "./i18n";

export interface Prefs {
  start: "home" | "library";
}

const KEY = "photos-prefs";
const DEFAULTS: Prefs = { start: "home" };
const listeners = new Set<() => void>();

let prefs: Prefs = (() => {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Prefs>;
    return { start: saved.start === "library" ? "library" : DEFAULTS.start };
  } catch {
    return DEFAULTS;
  }
})();

export function setPrefs(patch: Partial<Prefs>) {
  prefs = { ...prefs, ...patch };
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    /* private mode: for this visit only */
  }
  listeners.forEach((l) => l());
}

export const getPrefs = () => prefs;

export function usePrefs() {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => prefs,
  );
}

/** How long the trash keeps files (a NAS setting, read once after sign-in and on change). */
let trashDays = 30;
const trashListeners = new Set<() => void>();
export const getTrashDays = () => trashDays;
export const setTrashDays = (d: number) => {
  if (d === trashDays) return;
  trashDays = d;
  trashListeners.forEach((l) => l());
};
export function useTrashDays() {
  return useSyncExternalStore(
    (l) => {
      trashListeners.add(l);
      return () => trashListeners.delete(l);
    },
    () => trashDays,
  );
}

/** "Good evening", "Good morning" or "Good afternoon" by the hour, in the page's language. */
export function greeting() {
  const h = new Date().getHours();
  if (h < 5 || h >= 18) return t("photos.home.good_evening", "Good evening");
  return h < 12 ? t("photos.home.good_morning", "Good morning") : t("photos.home.good_afternoon", "Good afternoon");
}
