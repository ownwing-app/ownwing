import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DEFAULT_SETTINGS, LIMITS, PHASES, SOUNDS, initialTimer, type Session, type Settings, type Timer } from "./timer.js";

/**
 * Where Pomodoro keeps things: one plain JSON file per person, in their own folder (manifest
 * `storage.perPerson`), that they can read, back up or move:
 *   <usersDir>/<username>/Pomodoro/pomodoro.json   {version, sub, settings, timer, tasks, sessions}
 * One process writes it, synchronously, so two requests never interleave a write; a write goes to a
 * temporary file renamed over the old one, so a crash never leaves half a file. Instants are epoch
 * milliseconds everywhere (the live document's unit too).
 */

export type Task = {
  id: string;
  title: string;
  /** pomodoros it should take (1–20) */
  estimate: number;
  /** focus rounds completed on it */
  done: number;
  completed: boolean;
  notes: string;
  createdAt: number;
  completedAt: number | null;
};

/** `sub`: who the file belongs to at OwnWing (`owner`, `u_…`), kept at sign-in, so a round that ends while nobody
 * is looking can still be told to them (OwnWing's notifications name people by it); null until they sign in. */
export type Data = { version: 1; sub: string | null; settings: Settings; timer: Timer; tasks: Task[]; sessions: Session[] };

/** OwnWing usernames: a lowercase letter, then letters, digits or dashes (2–24 in all). */
const USERNAME = /^[a-z][a-z0-9-]{1,23}$/;
/** History kept per person: the newest sessions. */
export const MAX_SESSIONS = 20_000;
export const MAX_TASKS = 1_000;
export const FILE = "pomodoro.json";

export const emptyData = (): Data => ({ version: 1, sub: null, settings: { ...DEFAULT_SETTINGS }, timer: initialTimer(DEFAULT_SETTINGS), tasks: [], sessions: [] });

export class Storage {
  constructor(private usersDir: string) {}

  /** The person's file. */
  file(usr: string): string {
    // the username comes from a verified token, but a path is a path: check it anyway
    if (!USERNAME.test(usr)) throw new Error("not an OwnWing username");
    return join(this.usersDir, usr, "Pomodoro", FILE);
  }

  /** Their data, every field checked (a file edited by hand never breaks the app); none yet: the defaults. */
  read(usr: string): Data {
    let raw: unknown;
    try {
      raw = JSON.parse(readFileSync(this.file(usr), "utf8"));
    } catch (e) {
      if ((e as Error).message === "not an OwnWing username") throw e;
      return emptyData(); // no file yet
    }
    return normalize(raw);
  }

  write(usr: string, data: Data) {
    const file = this.file(usr);
    mkdirSync(join(file, ".."), { recursive: true });
    const kept = data.sessions.length > MAX_SESSIONS ? { ...data, sessions: data.sessions.slice(-MAX_SESSIONS) } : data;
    writeFileSync(`${file}.tmp`, JSON.stringify(kept, null, 2) + "\n");
    renameSync(`${file}.tmp`, file);
  }

  /** Whether the person has a file yet. */
  has(usr: string): boolean {
    return existsSync(this.file(usr));
  }

  /** The people who have a file: their timers are armed again when the server starts. */
  people(): string[] {
    try {
      return readdirSync(this.usersDir).filter((u) => USERNAME.test(u) && existsSync(this.file(u)));
    } catch {
      return [];
    }
  }
}

// ───── Checking what was read

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
const int = (v: unknown, min: number, max: number, dflt: number) => (typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : dflt);
const num = (v: unknown, min: number, max: number, dflt: number) => (typeof v === "number" && Number.isFinite(v) && v >= min && v <= max ? v : dflt);
const bool = (v: unknown, dflt: boolean) => (typeof v === "boolean" ? v : dflt);
const str = (v: unknown, max: number, dflt = "") => (typeof v === "string" ? v.slice(0, max) : dflt);
const instant = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) && v >= 0 ? Math.trunc(v) : null);

export function normalizeSettings(v: unknown): Settings {
  const o = isObj(v) ? v : {};
  const d = DEFAULT_SETTINGS;
  return {
    focus: int(o.focus, LIMITS.focus.min, LIMITS.focus.max, d.focus),
    short: int(o.short, LIMITS.short.min, LIMITS.short.max, d.short),
    long: int(o.long, LIMITS.long.min, LIMITS.long.max, d.long),
    longEvery: int(o.longEvery, LIMITS.longEvery.min, LIMITS.longEvery.max, d.longEvery),
    autoStartBreaks: bool(o.autoStartBreaks, d.autoStartBreaks),
    autoStartFocus: bool(o.autoStartFocus, d.autoStartFocus),
    dailyGoal: int(o.dailyGoal, LIMITS.dailyGoal.min, LIMITS.dailyGoal.max, d.dailyGoal),
    focusSound: SOUNDS.includes(o.focusSound as never) ? (o.focusSound as Settings["focusSound"]) : null,
    soundVolume: num(o.soundVolume, 0, 1, d.soundVolume),
    endSound: bool(o.endSound, d.endSound),
  };
}

function normalizeTimer(v: unknown, s: Settings): Timer {
  if (!isObj(v) || !PHASES.includes(v.phase as never) || !["idle", "running", "paused"].includes(v.status as string)) return initialTimer(s);
  const total = instant(v.total) || s[v.phase as Timer["phase"]] * 60_000;
  const t: Timer = {
    phase: v.phase as Timer["phase"],
    status: v.status as Timer["status"],
    startedAt: instant(v.startedAt),
    endsAt: instant(v.endsAt),
    remaining: instant(v.remaining) ?? total,
    total,
    round: int(v.round, 0, 1000, 0),
    taskId: typeof v.taskId === "string" ? v.taskId : null,
  };
  if (t.status === "running" && (t.endsAt === null || t.startedAt === null)) return { ...t, status: "idle", startedAt: null, endsAt: null, remaining: total };
  if (t.status !== "running") t.endsAt = null;
  return t;
}

function normalizeTask(v: unknown): Task | null {
  if (!isObj(v) || typeof v.id !== "string" || !v.id || typeof v.title !== "string") return null;
  return {
    id: v.id.slice(0, 64),
    title: v.title.slice(0, 200),
    estimate: int(v.estimate, 1, 20, 1),
    done: int(v.done, 0, 1_000_000, 0),
    completed: bool(v.completed, false),
    notes: str(v.notes, 2000),
    createdAt: instant(v.createdAt) ?? 0,
    completedAt: instant(v.completedAt),
  };
}

function normalizeSession(v: unknown): Session | null {
  if (!isObj(v) || typeof v.id !== "string" || !PHASES.includes(v.phase as never)) return null;
  const startedAt = instant(v.startedAt);
  const endedAt = instant(v.endedAt);
  if (startedAt === null || endedAt === null) return null;
  return {
    id: v.id.slice(0, 64),
    phase: v.phase as Session["phase"],
    startedAt,
    endedAt,
    focusMs: instant(v.focusMs) ?? 0,
    taskId: typeof v.taskId === "string" ? v.taskId : null,
    completed: bool(v.completed, false),
  };
}

export function normalize(raw: unknown): Data {
  const o = isObj(raw) ? raw : {};
  const settings = normalizeSettings(o.settings);
  const tasks = (Array.isArray(o.tasks) ? o.tasks : []).map(normalizeTask).filter((t): t is Task => t !== null).slice(0, MAX_TASKS);
  const sessions = (Array.isArray(o.sessions) ? o.sessions : []).map(normalizeSession).filter((s): s is Session => s !== null).slice(-MAX_SESSIONS);
  const timer = normalizeTimer(o.timer, settings);
  if (timer.taskId && !tasks.some((t) => t.id === timer.taskId)) timer.taskId = null;
  const sub = typeof o.sub === "string" && /^[A-Za-z0-9_-]{1,64}$/.test(o.sub) ? o.sub : null;
  return { version: 1, sub, settings, timer, tasks, sessions };
}
