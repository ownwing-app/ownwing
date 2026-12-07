#!/usr/bin/env node
// Demo data for screenshots: a person's pomodoro.json with a running focus round on a named task, a few
// tasks with their done/estimate counts, two weeks of history (so the Stats charts have bars) and a streak.
// Fictional and fixed; every instant is relative to now, so a screen taken right after shows the same thing.
//
//   node scripts/demo-data.mjs <users dir> [username…]      (default: alice)
//
// It writes <users dir>/<username>/Pomodoro/pomodoro.json for each name (`./ownwing ext preview` signs in as
// `preview`, so seed that name too for the preview). The round started 9 min 18 s ago and runs 25 min: take
// the screenshots within a quarter of an hour, or run this again.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [users, ...names] = process.argv.slice(2);
if (!users) {
  console.error("usage: node scripts/demo-data.mjs <users dir> [username…]");
  process.exit(2);
}
const MIN = 60_000;
const DAY = 24 * 60 * MIN;
const now = Date.now();

const tasks = [
  { id: "t-report", title: "Write the quarterly report", estimate: 6, done: 3, completed: false, notes: "Numbers first, then the summary", createdAt: now - 3 * DAY, completedAt: null },
  { id: "t-review", title: "Review the design proposal", estimate: 2, done: 1, completed: false, notes: "", createdAt: now - 2 * DAY, completedAt: null },
  { id: "t-offsite", title: "Plan the team offsite", estimate: 4, done: 0, completed: false, notes: "Venue, agenda, budget", createdAt: now - DAY, completedAt: null },
  { id: "t-chapter", title: "Read chapter 7", estimate: 3, done: 3, completed: true, notes: "", createdAt: now - 6 * DAY, completedAt: now - 2 * DAY },
  { id: "t-inbox", title: "Inbox zero", estimate: 1, done: 1, completed: true, notes: "", createdAt: now - 4 * DAY, completedAt: now - 3 * DAY },
];

// pomodoros finished per day, 13 days ago … yesterday (the goal is 8): a best streak of 6, then a gap, then 5 days
const perDay = [5, 8, 9, 8, 10, 8, 9, 3, 0, 8, 9, 11, 8, 10];
const sessions = [];
let n = 0;
const round = (start, done, taskId) => {
  sessions.push({ id: `s${++n}`, phase: "focus", startedAt: start, endedAt: start + 25 * MIN, focusMs: 25 * MIN, taskId, completed: done });
  sessions.push({ id: `s${++n}`, phase: "short", startedAt: start + 25 * MIN, endedAt: start + 30 * MIN, focusMs: 0, taskId, completed: true });
};
const ids = ["t-chapter", "t-inbox", "t-review", "t-report"];
perDay.forEach((count, i) => {
  const daysAgo = perDay.length - i;
  const day = new Date(now - daysAgo * DAY);
  day.setHours(9, 0, 0, 0);
  for (let k = 0; k < count; k++) round(day.getTime() + k * 35 * MIN, true, ids[(i + k) % ids.length]);
  if (count > 0 && i % 3 === 0) round(day.getTime() + count * 35 * MIN, false, null); // stopped early once in a while
});
// today: five rounds so far (5 of 8), ending a few minutes before the current one began
const started = now - (9 * MIN + 18_000);
for (let k = 5; k >= 1; k--) round(started - 5 * MIN - k * 30 * MIN, true, k > 2 ? "t-report" : "t-review");

const data = {
  version: 1,
  settings: { focus: 25, short: 5, long: 15, longEvery: 4, autoStartBreaks: false, autoStartFocus: false, dailyGoal: 8, focusSound: null, soundVolume: 0.5, endSound: true },
  // the third focus round of the set, running on the report
  timer: { phase: "focus", status: "running", startedAt: started, endsAt: started + 25 * MIN, remaining: 25 * MIN, total: 25 * MIN, round: 2, taskId: "t-report" },
  tasks,
  sessions: sessions.sort((a, b) => a.endedAt - b.endedAt),
};

for (const name of names.length ? names : ["alice"]) {
  const dir = join(users, name, "Pomodoro");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "pomodoro.json"), JSON.stringify(data, null, 2) + "\n");
  console.log(join(dir, "pomodoro.json"));
}
