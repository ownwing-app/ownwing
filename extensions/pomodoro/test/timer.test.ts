import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, MAX_CHAIN, MINUTE, apply, initialTimer, leftAt, nextPhase, resize, settle, upcoming, type Op, type Settings, type Timer } from "../src/timer.js";

// The timer's rules, with no clock: every instant is written out. T0 is a round minute.
const T0 = Date.UTC(2026, 11, 6, 9, 0, 0);
const S: Settings = { ...DEFAULT_SETTINGS }; // 25 / 5 / 15, a long break after 4
const at = (min: number, sec = 0) => T0 + min * MINUTE + sec * 1000;
const run = (t: Timer, op: Op, now: number, s = S) => apply(t, s, op, now);

describe("the timer", () => {
  it("starts idle, at the focus length", () => {
    const t = initialTimer(S);
    expect(t).toEqual({ phase: "focus", status: "idle", startedAt: null, endsAt: null, remaining: 25 * MINUTE, total: 25 * MINUTE, round: 0, taskId: null });
    expect(nextPhase(t, S)).toBe("short");
  });

  it("starts, pauses and resumes, keeping what is left", () => {
    let t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    expect(t).toMatchObject({ status: "running", startedAt: at(0), endsAt: at(25) });
    expect(leftAt(t, at(10))).toBe(15 * MINUTE);
    t = run(t, { op: "pause" }, at(10)).timer;
    expect(t).toMatchObject({ status: "paused", remaining: 15 * MINUTE, endsAt: null, startedAt: at(0) });
    // a paused timer doesn't move, however long it waits
    expect(settle(t, S, at(500)).timer).toEqual(t);
    t = run(t, { op: "resume" }, at(40)).timer;
    expect(t).toMatchObject({ status: "running", endsAt: at(55), startedAt: at(0) });
    // toggling twice is a pause and a start
    const paused = run(t, { op: "toggle" }, at(41)).timer;
    expect(paused.status).toBe("paused");
    expect(run(paused, { op: "toggle" }, at(42)).timer).toMatchObject({ status: "running", endsAt: at(56) });
    // start on a running one, pause on an idle one: nothing changes
    expect(run(t, { op: "start" }, at(41)).timer).toEqual(t);
    expect(run(initialTimer(S), { op: "pause" }, at(0)).timer).toEqual(initialTimer(S));
  });

  it("completes a focus round at its end, records it and goes to a short break, idle", () => {
    const t = { ...run(initialTimer(S), { op: "start" }, at(0)).timer, taskId: "task1" };
    const { timer, sessions } = settle(t, S, at(30));
    expect(sessions).toEqual([{ id: `f${at(0).toString(36)}`, phase: "focus", startedAt: at(0), endedAt: at(25), focusMs: 25 * MINUTE, taskId: "task1", completed: true }]);
    expect(timer).toEqual({ phase: "short", status: "idle", startedAt: null, endsAt: null, remaining: 5 * MINUTE, total: 5 * MINUTE, round: 1, taskId: "task1" });
    // before the end, nothing
    expect(settle(t, S, at(24, 59)).sessions).toEqual([]);
    // exactly at the end, it completes
    expect(settle(t, S, at(25)).sessions).toHaveLength(1);
  });

  it("chains rounds while the auto-starts are on, each starting at the end of the one before", () => {
    const s = { ...S, autoStartBreaks: true, autoStartFocus: true };
    const t = run(initialTimer(s), { op: "start" }, at(0), s).timer;
    // 0–25 focus, 25–30 short, 30–55 focus, 55–60 short, 60–85 focus (running at 70)
    const { timer, sessions } = settle(t, s, at(70));
    expect(sessions.map((x) => [x.phase, (x.startedAt - T0) / MINUTE, (x.endedAt - T0) / MINUTE])).toEqual([
      ["focus", 0, 25],
      ["short", 25, 30],
      ["focus", 30, 55],
      ["short", 55, 60],
    ]);
    expect(sessions.every((x) => x.completed)).toBe(true);
    expect(sessions.filter((x) => x.phase === "short").every((x) => x.focusMs === 0)).toBe(true);
    expect(timer).toMatchObject({ phase: "focus", status: "running", startedAt: at(60), endsAt: at(85), round: 2 });
  });

  it("auto-starts breaks only: the focus after the break waits", () => {
    const s = { ...S, autoStartBreaks: true };
    const t = run(initialTimer(s), { op: "start" }, at(0), s).timer;
    const { timer, sessions } = settle(t, s, at(100));
    expect(sessions.map((x) => x.phase)).toEqual(["focus", "short"]);
    expect(timer).toMatchObject({ phase: "focus", status: "idle", remaining: 25 * MINUTE, round: 1 });
  });

  it("gives the long break after the fourth round, with every dot full, and starts a new set after it", () => {
    const s = { ...S, autoStartBreaks: true, autoStartFocus: true };
    let t: Timer = { ...run(initialTimer(s), { op: "start" }, at(0), s).timer, round: 3 };
    expect(nextPhase(t, s)).toBe("long");
    t = settle(t, s, at(26)).timer;
    expect(t).toMatchObject({ phase: "long", status: "running", startedAt: at(25), endsAt: at(40), round: 4 });
    expect(nextPhase(t, s)).toBe("focus");
    t = settle(t, s, at(41)).timer;
    expect(t).toMatchObject({ phase: "focus", status: "running", startedAt: at(40), round: 0 });
    // longEvery 2: after the second round
    const two = { ...S, longEvery: 2 };
    const r1 = settle(run(initialTimer(two), { op: "start" }, at(0), two).timer, two, at(30)).timer;
    expect(r1.phase).toBe("short");
    const r2 = settle(run(run(r1, { op: "skip" }, at(30), two).timer, { op: "start" }, at(30), two).timer, two, at(60)).timer;
    expect(r2).toMatchObject({ phase: "long", round: 2 });
  });

  it("skips: a focus round is recorded with its real time, never counted, and the break follows", () => {
    let t: Timer = { ...run(initialTimer(S), { op: "start" }, at(0)).timer, round: 1 };
    t = run(t, { op: "pause" }, at(10)).timer;
    t = run(t, { op: "resume" }, at(20)).timer; // 15 minutes left, ends at 35
    const r = run(t, { op: "skip" }, at(22));
    expect(r.sessions).toEqual([{ id: `f${at(0).toString(36)}`, phase: "focus", startedAt: at(0), endedAt: at(22), focusMs: 12 * MINUTE, taskId: null, completed: false }]);
    expect(r.timer).toMatchObject({ phase: "short", status: "idle", round: 1, remaining: 5 * MINUTE });
    // skipping a focus round that never started records nothing
    const fresh = run(initialTimer(S), { op: "skip" }, at(0));
    expect(fresh.sessions).toEqual([]);
    expect(fresh.timer.phase).toBe("short");
    // skipping a break goes back to focus; with focus auto-start, it runs from now
    const s = { ...S, autoStartFocus: true };
    const brk = run(run(fresh.timer, { op: "start" }, at(1), s).timer, { op: "skip" }, at(3), s);
    expect(brk.sessions).toMatchObject([{ phase: "short", completed: false, focusMs: 0 }]);
    expect(brk.timer).toMatchObject({ phase: "focus", status: "running", startedAt: at(3), endsAt: at(28) });
    // skipping the long break starts a new set
    const long: Timer = { ...initialTimer(S), phase: "long", round: 4, remaining: 15 * MINUTE, total: 15 * MINUTE };
    expect(run(long, { op: "skip" }, at(0)).timer).toMatchObject({ phase: "focus", round: 0 });
  });

  it("resets to the full length, idle, keeping focus time from a minute on", () => {
    const t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    const short = run(t, { op: "reset" }, at(0, 59));
    expect(short.sessions).toEqual([]);
    expect(short.timer).toEqual(initialTimer(S));
    const long = run(t, { op: "reset" }, at(7));
    expect(long.sessions).toMatchObject([{ phase: "focus", focusMs: 7 * MINUTE, completed: false }]);
    expect(long.timer).toMatchObject({ phase: "focus", status: "idle", remaining: 25 * MINUTE, total: 25 * MINUTE, startedAt: null });
    // a break's reset records nothing
    const brk: Timer = { ...initialTimer(S), phase: "short", remaining: 5 * MINUTE, total: 5 * MINUTE };
    expect(run(run(brk, { op: "start" }, at(0)).timer, { op: "reset" }, at(3)).sessions).toEqual([]);
  });

  it("extends a running, a paused and an idle timer, within bounds", () => {
    const t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    expect(run(t, { op: "extend" }, at(1)).timer).toMatchObject({ endsAt: at(30), total: 30 * MINUTE });
    expect(run(t, { op: "extend", minutes: 15 }, at(1)).timer).toMatchObject({ endsAt: at(40), total: 40 * MINUTE });
    const paused = run(t, { op: "pause" }, at(5)).timer;
    expect(run(paused, { op: "extend", minutes: 2 }, at(6)).timer).toMatchObject({ status: "paused", remaining: 22 * MINUTE, total: 27 * MINUTE });
    expect(run(initialTimer(S), { op: "extend", minutes: 1 }, at(0)).timer).toMatchObject({ status: "idle", remaining: 26 * MINUTE, total: 26 * MINUTE });
    for (const minutes of [0, 16, 1.5, -1]) expect(() => run(t, { op: "extend", minutes }, at(1))).toThrow();
    // an extended round completes at its new end, with its full time
    const ext = run(t, { op: "extend", minutes: 5 }, at(1)).timer;
    expect(settle(ext, S, at(29)).sessions).toEqual([]);
    expect(settle(ext, S, at(30)).sessions).toMatchObject([{ focusMs: 30 * MINUTE, completed: true }]);
  });

  it("switches phase: idle at the new full length, a focus round's time kept", () => {
    const t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    const r = run(t, { op: "phase", phase: "long" }, at(10));
    expect(r.timer).toMatchObject({ phase: "long", status: "idle", remaining: 15 * MINUTE, total: 15 * MINUTE, round: 0 });
    expect(r.sessions).toMatchObject([{ phase: "focus", focusMs: 10 * MINUTE, completed: false }]);
    expect(run(r.timer, { op: "phase", phase: "focus" }, at(11)).timer).toMatchObject({ phase: "focus", remaining: 25 * MINUTE, round: 0 });
    expect(() => run(t, { op: "phase", phase: "nap" as never }, at(1))).toThrow();
  });

  it("sets and clears the task without touching the time", () => {
    const t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    const withTask = run(t, { op: "task", id: "abc" }, at(3)).timer;
    expect(withTask).toEqual({ ...t, taskId: "abc" });
    expect(run(withTask, { op: "task", id: null }, at(4)).timer.taskId).toBeNull();
  });

  it("settles a timer read from a stale file (a restart days later), in a bounded loop", () => {
    // stopped with auto-breaks only: one round and its break, then it waits
    const s = { ...S, autoStartBreaks: true };
    const stale = run(initialTimer(s), { op: "start" }, at(0), s).timer;
    const later = settle(JSON.parse(JSON.stringify(stale)) as Timer, s, at(3 * 24 * 60));
    expect(later.sessions).toHaveLength(2);
    expect(later.timer).toMatchObject({ phase: "focus", status: "idle" });
    // both auto-starts: it would chain forever; it stops after MAX_CHAIN segments, idle
    const both = { ...S, autoStartBreaks: true, autoStartFocus: true };
    const forever = settle(run(initialTimer(both), { op: "start" }, at(0), both).timer, both, at(365 * 24 * 60));
    expect(forever.sessions).toHaveLength(MAX_CHAIN);
    expect(forever.timer.status).toBe("idle");
  });

  it("resizes an idle timer when the settings change, never a running one", () => {
    const s = { ...S, focus: 50 };
    expect(resize(initialTimer(S), s)).toMatchObject({ remaining: 50 * MINUTE, total: 50 * MINUTE });
    const t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    expect(resize(t, s)).toEqual(t);
  });

  it("lists the ends to come while rounds chain (the live document's alerts)", () => {
    expect(upcoming(initialTimer(S), S)).toEqual([]);
    const t = run(initialTimer(S), { op: "start" }, at(0)).timer;
    expect(upcoming(t, S)).toEqual([{ at: at(25), ended: "focus", next: "short" }]);
    const both = { ...S, autoStartBreaks: true, autoStartFocus: true };
    const chain = upcoming(run(initialTimer(both), { op: "start" }, at(0), both).timer, both);
    expect(chain).toHaveLength(8);
    expect(chain.map((e) => (e.at - T0) / MINUTE)).toEqual([25, 30, 55, 60, 85, 90, 115, 130]);
    expect(chain[6]).toEqual({ at: at(115), ended: "focus", next: "long" });
  });
});
