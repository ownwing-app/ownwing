// "just now", "5 minutes ago", "3 hours ago", then a day count or a date: in the page's language.
import { shortDate } from "../format";
import { t, tr } from "../i18n";

/** How long ago a Unix time (seconds) was. From a day on, `days` says "2 days ago"; else the date. */
export function ago(ts: number, days = false): string {
  const s = Date.now() / 1000 - ts;
  if (s < 90) return t("photos.ago.now", "just now");
  if (s < 3600) return tr().relative(-Math.round(s / 60), "minute");
  if (s < 86400) return tr().relative(-Math.round(s / 3600), "hour");
  return days ? tr().relative(-Math.round(s / 86400), "day") : shortDate(ts);
}
