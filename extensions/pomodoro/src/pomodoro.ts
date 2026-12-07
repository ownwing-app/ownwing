import { randomBytes } from "node:crypto";
import { todayAndStreak, type Streak, type Today } from "./stats.js";
import { MAX_TASKS, Storage, type Data, type Task } from "./storage.js";
import { LIMITS, SOUNDS, apply, leftAt, nextPhase, resize, settle, type Op, type Phase, type Session, type Settings, type Timer } from "./timer.js";

/**
 * The service layer: every reader and writer of a person's Pomodoro goes through here (the JSON API
 * the screens call, the live document, the MCP tools), so the rules are the same for all. Each call
 * reads the person's file, settles the timer up to now (src/timer.ts), does its one thing, writes
 * the file back when anything changed, and says so (`onChange`: the screens' event stream, the
 * agents watching a task). One `setTimeout` per person wakes the server when a round ends, so an
 * open screen sees the next one begin without anyone asking, and `onEnded` tells the person
 * (OwnWing's notifications, src/app.ts).
 */

export type Change = { usr: string; task?: { id: string; op: "add" | "update" | "delete" } };

export type State = {
  now: number;
  settings: Settings;
  timer: Timer & { next: Phase };
  currentTask: Task | null;
  /** the active ones first (oldest first), then the completed ones (latest first) */
  tasks: Task[];
  today: Today;
  streak: Streak;
};

export class PomodoroError extends Error {
  constructor(public code: "not_found" | "invalid" | "full") {
    super(code);
  }
}

export type Clock = {
  now: () => number;
  /** run `fn` after `ms`; answers a function that cancels it */
  schedule: (fn: () => void, ms: number) => () => void;
};

export const systemClock: Clock = {
  now: () => Date.now(),
  schedule: (fn, ms) => {
    const h = setTimeout(fn, ms);
    h.unref?.();
    return () => clearTimeout(h);
  },
};

/** A round that ended longer ago than this (the server was stopped) is recorded, never announced. */
export const ANNOUNCE_MS = 5 * 60_000;

/** A round or a break that ran to its end: whose (their OwnWing `sub`, when known), what ended, what comes next. */
export type Ended = { usr: string; sub: string | null; ended: Session; next: Phase };

/** The longest a timeout can wait (Node's limit); a longer wait wakes early and arms again. */
const MAX_DELAY = 2 ** 31 - 1;

export class Pomodoro {
  private wakes = new Map<string, () => void>();
  /** A round or a break ran to its end just now (not a skip or a reset: those are the person's own doing). */
  public onEnded: (e: Ended) => void = () => undefined;

  constructor(
    private storage: Storage,
    public onChange: (change: Change) => void = () => undefined,
    private clock: Clock = systemClock,
  ) {}

  /** Who each person is at OwnWing (`sub`), from their sign-in: kept in their file with its next write. */
  private subs = new Map<string, string>();

  /** At sign-in: who `usr` is at OwnWing, so a round that ends while nobody looks can be told to them. A person
   * with a file has it noted now; anyone else with their first write (reading writes nothing). */
  remember(usr: string, sub: string) {
    this.subs.set(usr, sub);
    if (!this.storage.has(usr)) return;
    const data = this.storage.read(usr);
    if (data.sub !== sub) this.storage.write(usr, { ...data, sub });
  }

  now() {
    return this.clock.now();
  }

  /** Wake every timer that was running when the server stopped (each person with a file). */
  armAll() {
    for (const usr of this.storage.people()) this.load(usr);
  }

  /** The person's data, settled up to now (and written back when that moved the timer on). */
  load(usr: string): Data {
    const data = this.storage.read(usr);
    const before = JSON.stringify(data.timer);
    const step = settle(data.timer, data.settings, this.now());
    const next = { ...data, timer: step.timer };
    record(next, step.sessions);
    if (step.sessions.length || JSON.stringify(step.timer) !== before) {
      this.storage.write(usr, next);
      this.onChange({ usr });
    }
    this.arm(usr, next.timer);
    // settling only ends what ran its course; with auto-start several may have, and only the last one is told
    const last = step.sessions.filter((x) => x.completed).at(-1);
    if (last && this.now() - last.endedAt < ANNOUNCE_MS) this.onEnded({ usr, sub: next.sub, ended: last, next: next.timer.phase });
    return next;
  }

  /** What a screen draws: everything in one answer (GET /api/state; contract/pomodoro.json). */
  state(usr: string, tz: string, data = this.load(usr)): State {
    const now = this.now();
    const t = data.timer;
    const active = data.tasks.filter((x) => !x.completed);
    const done = data.tasks.filter((x) => x.completed).sort((a, b) => (b.completedAt ?? 0) - (a.completedAt ?? 0));
    return {
      now,
      settings: data.settings,
      timer: { ...t, remaining: leftAt(t, now), next: nextPhase(t, data.settings) },
      currentTask: data.tasks.find((x) => x.id === t.taskId) ?? null,
      tasks: [...active, ...done],
      ...todayAndStreak(data, tz, now),
    };
  }

  /** One timer operation. Throws PomodoroError: `invalid` (a bad minute count or phase), `not_found` (no such task). */
  timer(usr: string, op: Op): Data {
    return this.change(usr, (data) => {
      if (op.op === "task" && op.id !== null && !data.tasks.some((t) => t.id === op.id && !t.completed)) throw new PomodoroError("not_found");
      let step;
      try {
        step = apply(data.timer, data.settings, op, this.now());
      } catch {
        throw new PomodoroError("invalid");
      }
      data.timer = step.timer;
      record(data, step.sessions);
    });
  }

  /** Change some settings (already checked: `checkSettings`). An idle timer takes its new length. */
  settings(usr: string, patch: Partial<Settings>): Data {
    return this.change(usr, (data) => {
      data.settings = { ...data.settings, ...patch };
      data.timer = resize(data.timer, data.settings);
    });
  }

  task(usr: string, id: string): Task | null {
    return this.load(usr).tasks.find((t) => t.id === id) ?? null;
  }

  addTask(usr: string, input: { title: string; estimate?: number; notes?: string; current?: boolean }): { data: Data; task: Task } {
    let task!: Task;
    const data = this.change(usr, (d) => {
      if (d.tasks.length >= MAX_TASKS) throw new PomodoroError("full");
      task = { id: randomBytes(9).toString("base64url"), title: input.title, estimate: input.estimate ?? 1, done: 0, completed: false, notes: input.notes ?? "", createdAt: this.now(), completedAt: null };
      d.tasks.push(task);
      if (input.current) d.timer = { ...d.timer, taskId: task.id };
    }, () => ({ id: task.id, op: "add" }));
    return { data, task };
  }

  /** Change a task's title, estimate, notes, or complete it (`completed`); completing the current task leaves the timer without one. */
  updateTask(usr: string, id: string, patch: { title?: string; estimate?: number; notes?: string; completed?: boolean }): Data {
    return this.change(usr, (d) => {
      const t = d.tasks.find((x) => x.id === id);
      if (!t) throw new PomodoroError("not_found");
      if (patch.title !== undefined) t.title = patch.title;
      if (patch.estimate !== undefined) t.estimate = patch.estimate;
      if (patch.notes !== undefined) t.notes = patch.notes;
      if (patch.completed !== undefined && patch.completed !== t.completed) {
        t.completed = patch.completed;
        t.completedAt = patch.completed ? this.now() : null;
        if (patch.completed && d.timer.taskId === id) d.timer = { ...d.timer, taskId: null };
      }
    }, () => ({ id, op: "update" }));
  }

  deleteTask(usr: string, id: string): Data {
    return this.change(usr, (d) => {
      const i = d.tasks.findIndex((x) => x.id === id);
      if (i < 0) throw new PomodoroError("not_found");
      d.tasks.splice(i, 1);
      if (d.timer.taskId === id) d.timer = { ...d.timer, taskId: null };
    }, () => ({ id, op: "delete" }));
  }

  /** Remove every completed task; answers how many went. */
  clearCompleted(usr: string): { data: Data; removed: string[] } {
    let removed: string[] = [];
    const data = this.change(usr, (d) => {
      removed = d.tasks.filter((t) => t.completed).map((t) => t.id);
      d.tasks = d.tasks.filter((t) => !t.completed);
    });
    for (const id of removed) this.onChange({ usr, task: { id, op: "delete" } });
    return { data, removed };
  }

  /** Read, settle, change, write, tell. */
  private change(usr: string, fn: (data: Data) => void, task?: () => Change["task"]): Data {
    const data = structuredClone(this.load(usr));
    fn(data);
    data.sub = this.subs.get(usr) ?? data.sub;
    this.storage.write(usr, data);
    this.arm(usr, data.timer);
    this.onChange({ usr, ...(task ? { task: task() } : {}) });
    return data;
  }

  /** One wake per person, at the end of the running segment. */
  private arm(usr: string, t: Timer) {
    this.wakes.get(usr)?.();
    this.wakes.delete(usr);
    if (t.status !== "running" || t.endsAt === null) return;
    const delay = Math.min(MAX_DELAY, Math.max(0, t.endsAt - this.now()) + 20);
    this.wakes.set(usr, this.clock.schedule(() => {
      this.wakes.delete(usr);
      try {
        this.load(usr); // settles, writes, tells the screens, arms the next
      } catch (e) {
        console.warn(`[pomodoro] couldn't move ${usr}'s timer on: ${(e as Error).message}`);
      }
    }, delay));
  }

  /** Stop every wake (tests, shutdown). */
  close() {
    for (const cancel of this.wakes.values()) cancel();
    this.wakes.clear();
  }
}

/** Sessions that ended go into the history; a completed focus round counts for its task. */
function record(data: Data, sessions: Session[]) {
  for (const s of sessions) {
    data.sessions.push(s);
    if (s.phase === "focus" && s.completed && s.taskId) {
      const t = data.tasks.find((x) => x.id === s.taskId);
      if (t) data.tasks = data.tasks.map((x) => (x === t ? { ...x, done: x.done + 1 } : x));
    }
  }
}

// ───── Checking what people send (the API and the MCP tools share these)

/** A partial settings object, checked: the changes, or the name of the first wrong field. */
export function checkSettings(body: unknown): { ok: true; patch: Partial<Settings> } | { ok: false; field: string } {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return { ok: false, field: "body" };
  const patch: Partial<Settings> = {};
  for (const [k, v] of Object.entries(body)) {
    switch (k) {
      case "focus":
      case "short":
      case "long":
      case "longEvery":
      case "dailyGoal": {
        const { min, max } = LIMITS[k];
        if (typeof v !== "number" || !Number.isInteger(v) || v < min || v > max) return { ok: false, field: k };
        patch[k] = v;
        break;
      }
      case "autoStartBreaks":
      case "autoStartFocus":
      case "endSound":
        if (typeof v !== "boolean") return { ok: false, field: k };
        patch[k] = v;
        break;
      case "focusSound":
        if (v !== null && !SOUNDS.includes(v as never)) return { ok: false, field: k };
        patch.focusSound = v as Settings["focusSound"];
        break;
      case "soundVolume":
        if (typeof v !== "number" || !Number.isFinite(v) || v < 0 || v > 1) return { ok: false, field: k };
        patch.soundVolume = v;
        break;
      default:
        return { ok: false, field: k };
    }
  }
  return { ok: true, patch };
}

/** A task's fields, checked: title 1–200 characters (trimmed), estimate 1–20, notes at most 2000. `partial`: each is optional. */
export function checkTask(body: unknown, partial: boolean): { title?: string; estimate?: number; notes?: string; completed?: boolean } | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return null;
  const b = body as Record<string, unknown>;
  const out: { title?: string; estimate?: number; notes?: string; completed?: boolean } = {};
  if (b.title !== undefined || !partial) {
    if (typeof b.title !== "string" || !b.title.trim() || b.title.trim().length > 200) return null;
    out.title = b.title.trim();
  }
  if (b.estimate !== undefined && b.estimate !== null) {
    if (typeof b.estimate !== "number" || !Number.isInteger(b.estimate) || b.estimate < 1 || b.estimate > 20) return null;
    out.estimate = b.estimate;
  }
  if (b.notes !== undefined && b.notes !== null) {
    if (typeof b.notes !== "string" || b.notes.length > 2000) return null;
    out.notes = b.notes.trim();
  }
  if (b.completed !== undefined) {
    if (typeof b.completed !== "boolean") return null;
    out.completed = b.completed;
  }
  return out;
}
