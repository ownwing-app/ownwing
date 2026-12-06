/**
 * The timer, as a pure state machine: no clock, no files, no randomness. Every function takes the
 * timer, the person's settings and `now` (epoch milliseconds) and answers the next timer and the
 * sessions that ended on the way. The server is the truth (src/pomodoro.ts reads, settles, writes);
 * every device only draws what it says, so a phone, a laptop and the Lock Screen agree.
 *
 * A segment is one focus round or one break. While it runs, `endsAt` is when it ends; paused or
 * idle, `remaining` is what is left. `total` is its full length (extensions included), so the ring
 * can say how far along it is. `round` counts the focus rounds done since the last long break: it
 * reaches `longEvery`, the long break comes, and it starts again at 0 when the long break is over
 * (so the dots stay full during the long break).
 */

export type Phase = "focus" | "short" | "long";
export type Status = "idle" | "running" | "paused";
export type FocusSound = "white" | "pink" | "brown" | "tick";

export const PHASES: readonly Phase[] = ["focus", "short", "long"];
export const SOUNDS: readonly FocusSound[] = ["white", "pink", "brown", "tick"];

export type Settings = {
  /** minutes: focus 1–120, short break 1–60, long break 1–90 */
  focus: number;
  short: number;
  long: number;
  /** a long break after this many focus rounds (2–12) */
  longEvery: number;
  autoStartBreaks: boolean;
  autoStartFocus: boolean;
  /** focus rounds a day (1–24): the streak counts the days that reach it */
  dailyGoal: number;
  /** a sound the devices make while focusing, or none */
  focusSound: FocusSound | null;
  /** 0–1 */
  soundVolume: number;
  /** the alert at the end of a round plays a sound */
  endSound: boolean;
};

export const DEFAULT_SETTINGS: Settings = {
  focus: 25,
  short: 5,
  long: 15,
  longEvery: 4,
  autoStartBreaks: false,
  autoStartFocus: false,
  dailyGoal: 8,
  focusSound: null,
  soundVolume: 0.5,
  endSound: true,
};

/** Each setting's bounds (integers) or kind: the API, the MCP tools and the screens' steppers read these. */
export const LIMITS = {
  focus: { min: 1, max: 120 },
  short: { min: 1, max: 60 },
  long: { min: 1, max: 90 },
  longEvery: { min: 2, max: 12 },
  dailyGoal: { min: 1, max: 24 },
} as const;

export type Timer = {
  phase: Phase;
  status: Status;
  /** when this segment first ran (kept through pauses); null until it starts */
  startedAt: number | null;
  /** when it ends, while running; null otherwise */
  endsAt: number | null;
  /** what is left while paused or idle (ms); while running it is `endsAt - now` */
  remaining: number;
  /** the segment's full length (ms), extensions included */
  total: number;
  /** focus rounds done since the last long break */
  round: number;
  /** the task being worked on, or none */
  taskId: string | null;
};

/** One segment that ended: completed (it ran to its end) or not (skipped, reset, switched away). */
export type Session = {
  id: string;
  phase: Phase;
  startedAt: number;
  endedAt: number;
  /** the real focus time (0 for a break) */
  focusMs: number;
  taskId: string | null;
  completed: boolean;
};

export type Step = { timer: Timer; sessions: Session[] };

export const MINUTE = 60_000;
/** At most this many segments are settled at once (auto-start chaining while nobody looked); then it waits, idle. */
export const MAX_CHAIN = 500;
/** A reset or a switch records the focus time so far when it is at least this long. */
export const KEEP_PARTIAL_MS = MINUTE;
/** A segment is never longer than this, however often it is extended. */
export const MAX_TOTAL_MS = 12 * 60 * MINUTE;

export class TimerError extends Error {
  constructor(public code: "invalid") {
    super(code);
  }
}

/** A phase's full length in this person's settings (ms). */
export const lengthOf = (phase: Phase, s: Settings): number => s[phase] * MINUTE;

/** The first timer: focus, idle, at full length. */
export const initialTimer = (s: Settings = DEFAULT_SETTINGS): Timer => enter("focus", s, 0, null, 0, false);

/** What is left at `now` (ms). */
export function leftAt(t: Timer, now: number): number {
  return t.status === "running" && t.endsAt !== null ? Math.max(0, t.endsAt - now) : Math.max(0, t.remaining);
}

/** How long this segment has run at `now` (ms). */
export const ranAt = (t: Timer, now: number): number => (t.startedAt === null ? 0 : Math.max(0, t.total - leftAt(t, now)));

/** The phase after this one, when this one runs to its end. */
export function nextPhase(t: Timer, s: Settings, counted = true): Phase {
  if (t.phase !== "focus") return "focus";
  return t.round + (counted ? 1 : 0) >= s.longEvery ? "long" : "short";
}

/** A segment of `phase` that begins at `at`: running when `run`, else idle at full length. */
function enter(phase: Phase, s: Settings, round: number, taskId: string | null, at: number, run: boolean): Timer {
  const total = lengthOf(phase, s);
  return run
    ? { phase, status: "running", startedAt: at, endsAt: at + total, remaining: total, total, round, taskId }
    : { phase, status: "idle", startedAt: null, endsAt: null, remaining: total, total, round, taskId };
}

/** Whether the settings start `phase` on their own when the one before ends. */
const autoStarts = (phase: Phase, s: Settings) => (phase === "focus" ? s.autoStartFocus : s.autoStartBreaks);

/** The record of the segment `t`, ending at `end` after running `ran` ms. */
function record(t: Timer, end: number, ran: number, completed: boolean): Session {
  const startedAt = t.startedAt ?? end - ran;
  return {
    id: `${t.phase[0]}${startedAt.toString(36)}`,
    phase: t.phase,
    startedAt,
    endedAt: end,
    focusMs: t.phase === "focus" ? ran : 0,
    taskId: t.taskId,
    completed,
  };
}

/** Leave `t` for the phase that follows it, at `at` (`counted`: a focus round that ran to its end). */
function advance(t: Timer, s: Settings, at: number, counted: boolean): Timer {
  const next = nextPhase(t, s, counted);
  let round = t.round + (t.phase === "focus" && counted ? 1 : 0);
  if (t.phase === "long") round = 0; // the long break is over: a new set of rounds
  return enter(next, s, round, t.taskId, at, autoStarts(next, s));
}

/**
 * Bring the timer up to `now`: while it runs and its end has passed, the segment completes at
 * `endsAt` (recorded; a focus round counts), the next phase begins there (running when its
 * auto-start is on, else idle at full length), and so on, at most `MAX_CHAIN` times.
 */
export function settle(timer: Timer, s: Settings, now: number): Step {
  let t = timer;
  const sessions: Session[] = [];
  for (let i = 0; t.status === "running" && t.endsAt !== null && now >= t.endsAt; i++) {
    if (i >= MAX_CHAIN) {
      // nobody has looked for a long time: stop chaining, wait at the start of the phase reached
      t = enter(t.phase, s, t.round, t.taskId, now, false);
      break;
    }
    const end = t.endsAt;
    sessions.push(record(t, end, t.total, true));
    t = advance(t, s, end, true);
  }
  return { timer: t, sessions };
}

/** An operation on the timer (the API's `POST /api/timer/<op>`, the MCP tools, the live controls). */
export type Op =
  | { op: "start" }
  | { op: "pause" }
  | { op: "resume" }
  | { op: "toggle" }
  | { op: "skip" }
  | { op: "reset" }
  | { op: "extend"; minutes?: number }
  | { op: "phase"; phase: Phase }
  | { op: "task"; id: string | null };

/** Settle, then run `op` at `now`. Throws `TimerError` for a bad argument. */
export function apply(timer: Timer, s: Settings, op: Op, now: number): Step {
  const settled = settle(timer, s, now);
  const t = settled.timer;
  const step = (next: Timer, sessions: Session[] = []): Step => ({ timer: next, sessions: [...settled.sessions, ...sessions] });
  switch (op.op) {
    case "start":
      if (t.status === "running") return step(t);
      return step({ ...t, status: "running", startedAt: t.startedAt ?? now, endsAt: now + leftAt(t, now) });
    case "resume":
      return t.status === "paused" ? step({ ...t, status: "running", endsAt: now + t.remaining }) : step(t);
    case "pause":
      return t.status === "running" ? step({ ...t, status: "paused", remaining: leftAt(t, now), endsAt: null }) : step(t);
    case "toggle": {
      const r = apply(t, s, { op: t.status === "running" ? "pause" : "start" }, now);
      return step(r.timer, r.sessions);
    }
    case "skip": {
      // it ends now: recorded when it ran at all, never counted as a pomodoro; the next phase follows
      const ran = ranAt(t, now);
      const sessions = t.startedAt !== null && ran > 0 ? [record(t, now, ran, false)] : [];
      return step(advance(t, s, now, false), sessions);
    }
    case "reset":
      return step(enter(t.phase, s, t.round, t.taskId, now, false), partial(t, now));
    case "extend": {
      const minutes = op.minutes ?? 5;
      if (!Number.isInteger(minutes) || minutes < 1 || minutes > 15) throw new TimerError("invalid");
      const add = Math.min(minutes * MINUTE, Math.max(0, MAX_TOTAL_MS - t.total));
      if (t.status === "running") return step({ ...t, endsAt: t.endsAt! + add, total: t.total + add });
      return step({ ...t, remaining: t.remaining + add, total: t.total + add });
    }
    case "phase": {
      if (!PHASES.includes(op.phase)) throw new TimerError("invalid");
      const round = t.phase === "long" && op.phase === "focus" ? 0 : t.round;
      return step(enter(op.phase, s, round, t.taskId, now, false), partial(t, now));
    }
    case "task":
      return step({ ...t, taskId: op.id });
  }
}

/** A focus round given up on (reset, another phase): its time is kept when it is worth keeping. */
function partial(t: Timer, now: number): Session[] {
  const ran = ranAt(t, now);
  return t.phase === "focus" && t.startedAt !== null && ran >= KEEP_PARTIAL_MS ? [record(t, now, ran, false)] : [];
}

/** The settings changed: an idle timer takes its phase's new length (a running or paused one keeps its own). */
export function resize(t: Timer, s: Settings): Timer {
  if (t.status !== "idle") return t;
  const total = lengthOf(t.phase, s);
  return { ...t, startedAt: null, endsAt: null, remaining: total, total };
}

/** The ends to come while auto-start chains rounds: the current one, then each that starts on its own (at most `n`). */
export function upcoming(timer: Timer, s: Settings, n = 8): { at: number; ended: Phase; next: Phase }[] {
  const out: { at: number; ended: Phase; next: Phase }[] = [];
  let t = timer;
  while (out.length < n && t.status === "running" && t.endsAt !== null) {
    const at = t.endsAt;
    const next = settle(t, s, at).timer;
    out.push({ at, ended: t.phase, next: next.phase });
    t = next;
  }
  return out;
}
