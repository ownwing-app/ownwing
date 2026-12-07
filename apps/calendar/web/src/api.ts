// The typed client for the Calendar and Reminders server (packages/contracts/calendar/README.md). Every change
// sends X-Calendar: 1 (the server refuses changes without it: a cross-site form can't add a header).
// A 401 means OwnWing must vouch again: the browser goes through /auth/login and comes back to the
// same page. Ids are "<owner>/<slug>" (a calendar or list) and "<owner>/<slug>/<name>" (an event or a
// reminder); each part is URL-encoded in paths.

import { t } from "./i18n";
import type { NoticeList } from "./notifications";

export type AppName = "calendar" | "reminders";
export type Role = "owner" | "editor" | "viewer";
export type Source = "local" | "family" | "subscription" | "holidays" | "birthdays";

export interface Person {
  sub: string;
  username: string;
  name: string;
}

export interface Settings {
  holidays: string | null;
  birthdays: boolean;
  weekStart: number | null;
}

export interface Me {
  person: Person & { scopes: string[] };
  scopes: string[];
  app: AppName;
  theme?: "system" | "light" | "dark";
  locale?: string | null;
  dav: { url: string; username: string };
  settings: Settings;
}

export interface Grant {
  grantee: { kind: "person" | "family"; sub: string };
  role: "viewer" | "editor";
}

export interface Calendar {
  id: string;
  owner: Person;
  slug: string;
  name: string;
  color: string;
  kind: "events" | "reminders";
  icon: string | null;
  source: Source;
  role: Role;
  readonly: boolean;
  hidden: boolean;
  family: boolean;
  url: string | null;
  grants: Grant[];
  ctag: string;
  count: number;
}

export type Freq = "daily" | "weekly" | "monthly" | "yearly";
export interface Repeat {
  freq: Freq;
  interval: number;
  byDay: string[];
  byMonthDay: number[] | null;
  byMonth: number[] | null;
  count: number | null;
  until: string | null;
}

export type Status = "needs-action" | "accepted" | "declined" | "tentative";

export interface CalEvent {
  id: string;
  uid: string;
  calendar: string;
  title: string;
  /** RFC 3339 in UTC, or YYYY-MM-DD when allDay */
  start: string;
  /** exclusive */
  end: string;
  allDay: boolean;
  timeZone: string | null;
  location: string;
  notes: string;
  url: string;
  repeat: Repeat | null;
  rrule: string | null;
  occurrence: string | null;
  alerts: { before: number }[];
  organizer: { sub: string; name: string } | null;
  attendees: { sub: string; name: string; status: Status }[];
  myStatus: Status | null;
  busy: boolean;
  readonly: boolean;
  etag: string;
  created: number;
  updated: number;
}

export interface Reminder {
  id: string;
  uid: string;
  list: string;
  title: string;
  notes: string;
  due: string | null;
  allDay: boolean;
  /** 0 none, 1 high, 5 medium, 9 low */
  priority: number;
  flagged: boolean;
  /** its place in its list when it was dragged there (1, 2, 3…), else null */
  order: number | null;
  completed: boolean;
  completedAt: number | null;
  parent: string | null;
  assignee: { sub: string; name: string } | null;
  repeat: Repeat | null;
  rrule: string | null;
  url: string;
  etag: string;
  created: number;
  updated: number;
}

export type Smart = "today" | "scheduled" | "flagged" | "completed" | "all";

export interface Counts {
  today: number;
  scheduled: number;
  flagged: number;
  completed: number;
  all: number;
  lists: Record<string, number>;
}

export interface SearchItem {
  id: string;
  title: string;
  subtitle: string;
  kind: "event" | "reminder";
  url: string;
  date: string | null;
}

export interface EventInput {
  calendar: string;
  title: string;
  start: string;
  end: string;
  allDay: boolean;
  timeZone?: string | null;
  location?: string;
  notes?: string;
  url?: string;
  rrule?: string | null;
  alerts?: { before: number }[];
  attendees?: string[];
  busy?: boolean;
}

export type EventPatch = Partial<EventInput> & { etag?: string; occurrence?: string | null; scope?: "this" | "all" };

export interface ReminderInput {
  list: string;
  title: string;
  notes?: string;
  due?: string | null;
  allDay?: boolean;
  priority?: number;
  flagged?: boolean;
  parent?: string | null;
  assignee?: string | null;
  rrule?: string | null;
  url?: string;
}

export type ReminderPatch = Partial<ReminderInput> & { completed?: boolean; etag?: string };

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** What OwnWing's logout hands back (`?state=signedout`) so the app shows its signed-out card. */
const SIGNED_OUT = "signedout";
let leaving = false;

/** Off to OwnWing, to come back here (silently when its session is still fresh). */
export function signIn() {
  if (leaving) return;
  leaving = true;
  const q = new URLSearchParams(location.search);
  if (q.get("state") === SIGNED_OUT) q.delete("state");
  const rest = q.toString();
  const back = location.pathname + (rest ? `?${rest}` : "");
  location.href = `/auth/login?next=${encodeURIComponent(back)}`;
}

/** Still here after leaving for OwnWing (it's slow or out of reach): stop, and let the button start again. */
export function stayHere() {
  window.stop();
  leaving = false;
}

export const signedOut = (search: string) => new URLSearchParams(search).get("state") === SIGNED_OUT;

async function request<T>(method: string, url: string, body?: unknown, contentType?: string): Promise<T> {
  const headers: Record<string, string> = {};
  if (method !== "GET") headers["X-Calendar"] = "1";
  if (body !== undefined) headers["Content-Type"] = contentType ?? "application/json";
  let res: Response;
  try {
    res = await fetch(url, {
      method,
      headers,
      body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body),
      credentials: "same-origin",
    });
  } catch {
    throw new ApiError(0, t("calendar.shell.offline", "The server isn't answering. Check your connection."));
  }
  if (res.status === 401 && !url.startsWith("/api/me")) signIn();
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    try {
      msg = (await res.json()).error ?? msg;
    } catch {
      /* not JSON */
    }
    throw new ApiError(res.status, msg);
  }
  return (await res.json()) as T;
}

const get = <T>(url: string) => request<T>("GET", url);
const post = <T>(url: string, body: unknown = {}) => request<T>("POST", url, body);
const patch = <T>(url: string, body: unknown) => request<T>("PATCH", url, body);
const put = <T>(url: string, body: unknown) => request<T>("PUT", url, body);
const del = <T>(url: string) => request<T>("DELETE", url);

/** "alex/home/abc" → "alex/home/abc" with each part URL-encoded. */
export const idPath = (id: string) => id.split("/").map(encodeURIComponent).join("/");
/** The calendar part of an event's or reminder's id. */
export const calendarOf = (id: string) => id.split("/").slice(0, -1).join("/");

/** OwnWing's account page and launcher, reached through this app's server (it knows the address). */
export const OWNWING_ID_ACCOUNT = "/auth/account";
export const OWNWING_ID_APPS = "/auth/apps";

/** End this app's session, then this browser's OwnWing sign-in, back to the signed-out card. */
export function signOut() {
  void post("/api/logout").finally(() => {
    location.href = "/auth/logout";
  });
}

const qs = (o: Record<string, string | number | undefined | null>) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(o)) if (v !== undefined && v !== null && v !== "") p.set(k, String(v));
  return p.toString();
};

export const api = {
  me: () => get<Me>("/api/me"),
  people: () => get<{ people: Person[] }>("/api/people").then((r) => r.people),
  settings: () => get<Settings>("/api/settings"),
  saveSettings: (s: Partial<Settings>) => put<Settings>("/api/settings", s),
  countries: () => get<{ countries: { code: string; name: string }[] }>("/api/countries").then((r) => r.countries),

  calendars: () => get<{ calendars: Calendar[] }>("/api/calendars").then((r) => r.calendars),
  createCalendar: (b: { name: string; color: string; kind: "events" | "reminders"; icon?: string | null; family?: boolean }) => post<Calendar>("/api/calendars", b),
  updateCalendar: (id: string, b: { name?: string; color?: string; icon?: string | null; hidden?: boolean }) => patch<Calendar>(`/api/calendars/${idPath(id)}`, b),
  deleteCalendar: (id: string) => del<{ ok: boolean }>(`/api/calendars/${idPath(id)}`),
  setGrants: (id: string, grants: Grant[]) => put<Calendar>(`/api/calendars/${idPath(id)}/grants`, { grants }),
  exportUrl: (id: string) => `/api/calendars/${idPath(id)}/export`,
  importIcs: (id: string, text: string) => request<{ imported: number; skipped: number }>("POST", `/api/calendars/${idPath(id)}/import`, text, "text/calendar"),
  subscribe: (b: { url: string; name?: string; color?: string }) => post<Calendar>("/api/subscriptions", b),
  refresh: (id: string) => post<Calendar>(`/api/calendars/${idPath(id)}/refresh`),

  events: (from: string, to: string, calendars?: string[]) =>
    get<{ from: string; to: string; events: CalEvent[] }>(`/api/events?${qs({ from, to, calendars: calendars?.join(",") })}`).then((r) => r.events),
  event: (id: string) => get<CalEvent>(`/api/events/${idPath(id)}`),
  createEvent: (b: EventInput) => post<CalEvent>("/api/events", b),
  updateEvent: (id: string, b: EventPatch) => patch<CalEvent>(`/api/events/${idPath(id)}`, b),
  deleteEvent: (id: string, occurrence?: string | null, scope?: "this" | "all") => del<{ ok: boolean }>(`/api/events/${idPath(id)}?${qs({ occurrence, scope })}`),
  freeBusy: (from: string, to: string, people: string[]) =>
    get<{ people: { sub: string; name: string; busy: { start: string; end: string }[] }[] }>(`/api/freebusy?${qs({ from, to, people: people.join(",") })}`).then((r) => r.people),
  invitations: () => get<{ invitations: CalEvent[] }>("/api/invitations").then((r) => r.invitations),
  answer: (id: string, status: "accepted" | "declined" | "tentative") => post<CalEvent>(`/api/invitations/${idPath(id)}`, { status }),

  reminders: (q: { list: string } | { smart: Smart }) => {
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
    return get<{ reminders: Reminder[] }>(`/api/reminders?${qs({ ...q, tz })}`).then((r) => r.reminders);
  },
  counts: () => get<Counts>(`/api/reminders/counts?${qs({ tz: Intl.DateTimeFormat().resolvedOptions().timeZone })}`),
  createReminder: (b: ReminderInput) => post<Reminder>("/api/reminders", b),
  updateReminder: (id: string, b: ReminderPatch) => patch<Reminder>(`/api/reminders/${idPath(id)}`, b),
  reorderReminders: (ids: string[]) => post<{ ok: boolean; changed: number }>("/api/reminders/reorder", { ids }),
  deleteReminder: (id: string) => del<{ ok: boolean }>(`/api/reminders/${idPath(id)}`),

  notifications: (q: { since?: number; before?: number; limit?: number }) => get<NoticeList>(`/api/notifications?${qs(q)}`),
  readNotifications: (ids?: string[]) => post<{ unread: number }>("/api/notifications/read", ids ? { ids } : {}),
  clearNotifications: (ids?: string[]) => post<{ unread: number }>("/api/notifications/clear", ids ? { ids } : {}),

  search: (q: string, limit = 30) => get<{ app: AppName; items: SearchItem[] }>(`/api/search?${qs({ q, limit })}`).then((r) => r.items),
};
