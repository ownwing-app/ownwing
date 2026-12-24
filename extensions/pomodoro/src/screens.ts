import {
  absolute, accessory, act, button, chart, empty, expr, field, form, hstack, icon, list, path, repeat, row, scroll, screen, section, settings, shape, spacer, switchOn, tabs, text, timer, vstack, when,
  type AccessoryDocument, type Action, type Block, type Expr, type ScreenDocument,
} from "@ownwing/sdk/ui";
import type { Translator } from "@ownwing/sdk/i18n";
import { phaseName } from "./live.js";
import type { Task } from "./storage.js";
import { LIMITS, type Phase } from "./timer.js";

/**
 * Pomodoro's screens, as data (packages/contracts/ui/README.md): the web, the iPhone and Android draw them with
 * their own native controls, so Pomodoro has no UI code of its own. Built with the SDK's builders
 * (`@ownwing/sdk/ui`) and answered by `GET /api/ui/...` in src/app.ts, which checks each one with
 * the validator before it leaves. Every word goes through `t.t(id, English)` in the person's
 * language (src/i18n.ts; the ownwing-i18n skill): a document is built per request.
 *
 * The server is the truth: every screen reads `GET /api/state` (the timer settled up to now, the
 * tasks, today and the streak), every control calls the API and reads it again, and `events`
 * refreshes every open screen, on every device, when anything changes (a round ending included).
 * The `timer` block counts on the device between two answers.
 */

/** A string as an expression literal: translated text goes into expressions through this, never by hand. */
const lit = (s: string) => JSON.stringify(s);

/** The one source every screen reads, in the person's time zone (today and the streak are days there). */
const STATE = { url: "='/api/state?tz=' + urlEncode(coalesce(env.timeZone, 'UTC'))", on: ["changed"] };
const EVENTS = { url: "/api/ui/events" };
const T = "data.s.timer";
/** A page's column (ownwing-design tokens.md § Pages): 760 at most and centred, the page gutter inside it (16 on a
 * phone, 28 from 600 points), so its cards start on the title's edge. */
const PAGE_PADDING = { horizontal: "=if(env.sizeClass == 'regular', 28, 16)", vertical: "lg" } as const;

/** A timer call, then the state again. */
const call = (path: string, body?: Record<string, unknown>, more: Action[] = []): Action =>
  act.http({ method: "POST", path, ...(body ? { body: body as never } : {}), refresh: ["s"], ...(more.length ? { then: more } : {}) });

/** An expression giving a phase's name in the person's language. */
const phaseExpr = (t: Translator, of: string) =>
  `if(${of} == 'short', ${lit(phaseName(t, "short"))}, if(${of} == 'long', ${lit(phaseName(t, "long"))}, ${lit(phaseName(t, "focus"))}))`;

/** The round the person is in: the one being focused on, the one just done during a short break, all of them during the long one. */
const ROUND = `if(${T}.phase == 'focus', min(${T}.round + 1, data.s.settings.longEvery), if(${T}.phase == 'long', data.s.settings.longEvery, max(${T}.round, 1)))`;

/** "Round 2 of 4", numbers in the person's digits. */
const roundText = (t: Translator): Expr =>
  `=replace(replace(${lit(t.t("pomodoro.round_of", "Round {round} of {rounds}", { round: "{round}", rounds: "{rounds}" }))}, "{round}", formatNumber(${ROUND})), "{rounds}", formatNumber(data.s.settings.longEvery))`;

/** One puzzle piece of the row, `w` by PIECE: a tab on its end side unless it is the last, a hole on its start side
 * unless it is the first (the brand's joined pieces, docs/brand/system/draw.mjs `steps`). */
const PIECE = 44;
const SHOWN = 0.6;
const piece = (w: number, hole: boolean, tab: boolean): string => {
  const r = Math.min(6, w / 6);
  const [a, b] = [PIECE / 2 - r * 0.6, PIECE / 2 + r * 0.6];
  return `M0 0H${w}${tab ? `V${a}A${r} ${r} 0 1 1 ${w} ${b}` : ""}V${PIECE}H0${hole ? `V${b}A${r} ${r} 0 1 0 0 ${a}` : ""}Z`;
};

/** The set's rounds as joined pieces, filled when done: 187 across for 4, 6 or 12 rounds. */
function pieces(): Block {
  const n = "coalesce(data.s.settings.longEvery, 4)";
  // drawn on a 44-high grid, shown at 0.6 of it
  const wide = `if(${n} <= 4, 78, if(${n} <= 6, 52, 26)) * ${SHOWN}`;
  const d = (w: number) => `if(part == 0, ${lit(piece(w, false, true))}, if(part == ${n} - 1, ${lit(piece(w, true, false))}, ${lit(piece(w, true, true))}))`;
  return absolute(
    [
      repeat({
        items: expr(`range(${n})`),
        key: expr("part"),
        as: "part",
        template: path({
          d: `=if(${n} <= 4, ${d(78)}, if(${n} <= 6, ${d(52)}, ${d(26)}))`,
          viewBox: [78, PIECE],
          fill: `=if(part < min(${T}.round, ${n}), 'accent', 'canvas')`,
          stroke: "ink",
          strokeWidth: 3,
          frame: { x: `=part * ${wide}`, y: 0, width: 78 * SHOWN, height: PIECE * SHOWN },
        }),
      }),
    ],
    { width: `=${n} * ${wide}`, height: PIECE * SHOWN, a11y: { hidden: true } },
  );
}

/** One dot per round of the set: filled when done (the idle screen's, where nothing is bright). */
const dots = (size: number): Block =>
  hstack(
    [
      repeat({
        items: expr("range(coalesce(data.s.settings.longEvery, 4))"),
        key: expr("dot"),
        as: "dot",
        template: shape({ shape: "circle", width: size, height: size, fill: `=if(dot < min(${T}.round, data.s.settings.longEvery), 'accent', 'surface3')` }),
      }),
    ],
    { spacing: "xs", a11y: { hidden: true } },
  );

const running = `${T}.status == 'running'`;
const paused = `${T}.status == 'paused'`;

/** Every keyboard shortcut of the timer (README § 4.4): single keys, so the screen has no text field. */
function shortcuts(t: Translator): NonNullable<ScreenDocument["shortcuts"]> {
  return [
    { keys: "space", label: t.t("pomodoro.key.toggle", "Start or pause"), action: call("/api/timer/toggle") },
    { keys: "s", label: t.t("pomodoro.skip", "Skip"), action: call("/api/timer/skip") },
    { keys: "r", label: t.t("pomodoro.reset", "Reset"), action: call("/api/timer/reset") },
    { keys: "e", label: t.t("pomodoro.extend", "+5 min"), action: call("/api/timer/extend", { minutes: 5 }) },
    { keys: "i", label: t.t("pomodoro.idle", "Idle mode"), action: act.navigate("/api/ui/idle", "fullScreen") },
    { keys: "n", label: t.t("pomodoro.task.new", "New task"), action: act.navigate("/api/ui/tasks/new", "sheet") },
    ...(["focus", "short", "long"] as Phase[]).map((p, i) => ({ keys: String(i + 1), label: phaseName(t, p), action: call("/api/timer/phase", { phase: p }) })),
  ];
}

// ───── The first screen: four tabs

/** The tabs, in order; `/api/ui/home?tab=stats` opens on one of them (a link to it). */
export const TABS = ["timer", "tasks", "stats", "settings"] as const;
export type Tab = (typeof TABS)[number];

export function homeScreen(t: Translator, tab: Tab = "timer"): ScreenDocument {
  // the open place names the page (the top bar and the phones' app already say Pomodoro)
  const place = (id: Tab, label: string, rest: string) => `if(state.tab == '${id}', ${lit(label)}, ${rest})`;
  const title = `=${place("tasks", t.t("pomodoro.tab.tasks", "Tasks"), place("stats", t.t("pomodoro.tab.stats", "Stats"), place("settings", t.t("pomodoro.tab.settings", "Settings"), lit(t.t("pomodoro.tab.timer", "Timer")))))}`;
  return screen({
    title,
    largeTitle: true,
    state: { tab, by: "focusMinutes", span: "days", focus: 25, short: 5, long: 15, longEvery: 4, autoStartBreaks: false, autoStartFocus: false, dailyGoal: 8, focusSound: "none", soundVolume: 0.5, endSound: true },
    persist: { tab: "screen", by: "app", span: "app" },
    data: {
      s: STATE,
      // only while the Stats tab is open
      stats: { url: "=if(state.tab == 'stats', '/api/stats?tz=' + urlEncode(coalesce(env.timeZone, 'UTC')), null)", on: ["changed"] },
    },
    events: EVENTS,
    onAppear: settingsFromData(),
    toolbar: [
      { id: "add", label: t.t("pomodoro.task.new", "New task"), icon: "add", placement: "primary", if: "=state.tab == 'tasks'", action: act.navigate("/api/ui/tasks/new", "sheet") },
      { id: "idle", label: t.t("pomodoro.idle", "Idle mode"), icon: "fullscreen", placement: "primary", action: act.navigate("/api/ui/idle", "fullScreen") },
      { id: "extend", label: t.t("pomodoro.extend", "+5 min"), icon: "add", placement: "secondary", if: "=state.tab == 'timer'", action: call("/api/timer/extend", { minutes: 5 }) },
    ],
    shortcuts: shortcuts(t),
    body: tabs({
      bind: "tab",
      tabs: [
        { id: "timer", label: t.t("pomodoro.tab.timer", "Timer"), icon: "timer", body: timerTab(t) },
        { id: "tasks", label: t.t("pomodoro.tab.tasks", "Tasks"), icon: "checklist", body: tasksTab(t) },
        { id: "stats", label: t.t("pomodoro.tab.stats", "Stats"), icon: "chart", body: statsTab(t) },
        { id: "settings", label: t.t("pomodoro.tab.settings", "Settings"), icon: "settings", body: settingsTab(t) },
      ],
    }),
  });
}

/** The ring and its digits, `size` points across. */
function ring(t: Translator, size: Expr | number, digits: Expr | number, width: number): Block {
  return timer({
    until: `=coalesce(${T}.endsAt, 0)`,
    running: `=${running}`,
    base: `=coalesce(${T}.remaining, 0)`,
    format: "ms",
    size: digits,
    weight: "semibold",
    align: "center",
    width: size,
    height: size,
    ring: { total: `=coalesce(${T}.total, 0)`, width, color: `=if(${T}.phase == 'focus', 'accent', 'teal')`, track: "surface3" },
    a11y: { label: `=${phaseExpr(t, `${T}.phase`)}` },
    fallback: text(`=formatDuration(coalesce(${T}.remaining, 0), 'ms')`, { style: "largeTitle", monospacedDigits: true }),
  });
}

/** Focus, Short break, Long break: the choice reads the timer itself, so a round that ends moves it on every device. */
function phasePicker(t: Translator): Block {
  const option = (p: Phase): Block => {
    const on = `${T}.phase == '${p}'`;
    return hstack([text(phaseName(t, p), { style: "subheadline", weight: "semibold", color: `=if(${on}, 'ink', 'ink2')`, align: "center", lines: 1, width: "fill" })], {
      grow: 1,
      align: "center",
      height: 36,
      padding: { horizontal: "xs" },
      background: `=if(${on}, 'accent', 'clear')`,
      cornerRadius: "pill",
      a11y: { label: phaseName(t, p), role: "button", value: `=if(${on}, ${lit(t.t("pomodoro.selected", "Selected"))}, "")` },
      onTap: { ...call("/api/timer/phase", { phase: p }), if: `=not (${on})` } as Action,
    });
  };
  return hstack([option("focus"), option("short"), option("long")], { padding: "xs", background: "surface2", cornerRadius: "pill", width: "fill", maxWidth: 420 });
}

/** Reset, Start / Pause / Resume, Skip: one line, the middle one with its word. */
function controls(t: Translator): Block {
  const main = `=if(${running}, ${lit(t.t("pomodoro.pause", "Pause"))}, if(${paused}, ${lit(t.t("pomodoro.resume", "Resume"))}, ${lit(t.t("pomodoro.start", "Start"))}))`;
  const more = { size: "large", background: "surface2", iconOnly: true } as const;
  return hstack(
    [
      button(t.t("pomodoro.reset", "Reset"), call("/api/timer/reset"), { icon: "replay", ...more, disabled: `=${T}.status == 'idle' and ${T}.remaining == ${T}.total` }),
      button(main, [call("/api/timer/toggle"), act.haptic("light")], { icon: `=if(${running}, 'pause', 'play')`, style: "primary", size: "large", minWidth: 168 }),
      button(t.t("pomodoro.skip", "Skip"), call("/api/timer/skip"), { icon: "skip", ...more }),
    ],
    { spacing: "md", align: "center" },
  );
}

/** A polite line asking for notifications, only while the platform hasn't asked yet (never on its own: a button). */
function notificationsAsk(t: Translator): Block {
  return when("=env.notifications == 'default'", button(t.t("pomodoro.notify.ask", "Get a notification when a round ends"), act.allowNotifications(), { style: "plain", icon: "bell" }));
}

const card = (children: Block[], props: Record<string, unknown> = {}): Block => vstack(children, { spacing: "md", align: "stretch", padding: "lg", background: "surface", cornerRadius: "card", ...props });
const minutesText = (m: string) => `formatDuration(${m} * 60000, 'compact')`;

/** A window wide enough for two columns (a laptop's, a tablet on its side). */
const WIDE = "coalesce(env.width, 360) >= 900";
/** Two columns in a wide window, `ratio` of 12 each; one after the other below. */
const split = (first: Block[], second: Block[], ratio: [number, number]): Block => {
  const col = (children: Block[], span: number) => vstack(children, { spacing: "lg", align: "stretch", span: `=if(${WIDE}, ${span}, 12)` } as never);
  return { type: "grid", columns: 12, spacing: "lg", rowSpacing: "lg", children: [col(first, ratio[0]), col(second, ratio[1])] } as Block;
};
/** A page of cards: 1,160 at most in a wide window, else the 760 column. */
const page = (children: Block[], refresh: string[]): Block =>
  scroll([vstack([vstack(children, { spacing: "lg", align: "stretch", padding: PAGE_PADDING, maxWidth: `=if(${WIDE}, 1160, 760)`, width: "fill", alignSelf: "center" })], { align: "center" })], { onRefresh: act.refresh(refresh) });

/** The day in three numbers: rounds of the goal, focus time, the streak. */
function dayNumbers(t: Translator, of: string): Block {
  const number = (label: string, value: string): Block =>
    vstack([text(`=${value}`, { style: "title2", weight: "bold", monospacedDigits: true, lines: 1 }), text(label, { style: "caption", color: "ink2", lines: 1 })], { spacing: "xxs", align: "start", grow: 1, a11y: { label, value: `=${value}` } });
  return hstack(
    [
      number(t.t("pomodoro.stats.pomodoros", "Pomodoros"), `formatNumber(coalesce(${of}.today.pomodoros, 0)) + ' / ' + formatNumber(coalesce(${of}.today.goal, 8))`),
      number(t.t("pomodoro.stats.minutes", "Focus time"), minutesText(`coalesce(${of}.today.focusMinutes, 0)`)),
      number(t.t("pomodoro.streak", "Day streak"), `formatNumber(coalesce(${of}.streak.current, 0))`),
    ],
    { spacing: "md", align: "top" },
  );
}

/** The day against its goal, with a bar. */
function todayCard(t: Translator): Block {
  return card([
    text(t.t("pomodoro.today", "Today"), { style: "headline" }),
    dayNumbers(t, "data.s"),
    { type: "progress", style: "bar", value: "=min(coalesce(data.s.today.pomodoros, 0) / max(coalesce(data.s.today.goal, 8), 1), 1)", a11y: { hidden: true } } as Block,
  ]);
}

function timerTab(t: Translator): Block {
  // the ring: 280 across at most, and small enough that the phase, the rounds and the controls stay on the first page
  const across = "max(168, min(280, coalesce(env.width, 360) - 96, coalesce(env.height, 800) - 300))";
  const status = vstack([pieces(), text(roundText(t), { style: "footnote", color: "ink2" })], { spacing: "sm", align: "center" });
  const upright = card([phasePicker(t), ring(t, `=${across}`, `=(${across}) / 4.4`, 12), status, controls(t), notificationsAsk(t)], { spacing: "lg", align: "center", padding: { horizontal: "lg", vertical: "xl" } });
  // a phone on its side (wider than tall, under 500 points tall): the ring on the leading side, the rest beside it
  const sideways = "min(240, max(120, coalesce(env.height, 400) - 136))";
  const side = card(
    [hstack([ring(t, `=${sideways}`, `=(${sideways}) / 4.4`, 10), vstack([phasePicker(t), status, controls(t)], { spacing: "md", align: "center", grow: 1 })], { spacing: "xl", align: "center" })],
    {},
  );
  const onItsSide = "coalesce(env.orientation, 'portrait') == 'landscape' and coalesce(env.height, 800) < 500";
  const pick = act.navigate("/api/ui/tasks/pick", "sheet");
  const working = section(
    [
      row({
        title: `=coalesce(data.s.currentTask.title, ${lit(t.t("pomodoro.task.pick", "Pick a task"))})`,
        subtitle: "=if(coalesce(data.s.currentTask.notes, '') == '', null, data.s.currentTask.notes)",
        value: "=if(data.s.currentTask == null, null, formatNumber(data.s.currentTask.done) + ' / ' + formatNumber(data.s.currentTask.estimate))",
        icon: "target",
        iconColor: "accent",
        accessory: "chevron",
        a11y: { label: t.t("pomodoro.task.current", "Current task"), value: `=coalesce(data.s.currentTask.title, ${lit(t.t("pomodoro.task.none", "No task"))})`, role: "button" },
        onTap: pick,
      }),
    ],
    { header: t.t("pomodoro.task.working", "Working on") },
  );
  // the others still to do: a tap makes one the current task
  const others = "filter(coalesce(data.s.tasks, []), x => not x.completed and x.id != data.s.timer.taskId)";
  const next = section(
    [
      repeat({
        items: expr(`slice(${others}, 0, 4)`),
        key: expr("task.id"),
        as: "task",
        template: row({ title: "=task.title", value: "=formatNumber(task.done) + ' / ' + formatNumber(task.estimate)", icon: "circle", iconColor: "ink3", onTap: makeCurrent(t, "task") }),
      }),
      row({ title: t.t("pomodoro.task.new", "New task"), icon: "add", iconColor: "accent", onTap: act.navigate("/api/ui/tasks/new", "sheet") }),
    ],
    { header: t.t("pomodoro.task.next", "Up next") },
  );
  return page([split([switchOn(`=if(${onItsSide}, 'side', 'upright')`, { side }, { default: upright })], [todayCard(t), list([working, next], { style: "insetGrouped" })], [7, 5])], ["s"]);
}

/** Make a task the current one. */
const makeCurrent = (t: Translator, task: string): Action =>
  act.http({ method: "POST", path: "/api/timer/task", body: { id: `=${task}.id` }, refresh: ["s"], then: act.toast(t.t("pomodoro.task.now_current", "Now the current task"), "success") });

// ───── Tasks

function tasksTab(t: Translator): Block {
  const open = (task: string) => act.navigate(`='/api/ui/tasks/' + ${task}.id`, "sheet");
  const del = (task: string): Action =>
    act.confirm({
      title: t.t("pomodoro.task.delete.confirm", "Delete this task?"),
      message: `=${task}.title`,
      confirm: t.t("pomodoro.delete", "Delete"),
      role: "destructive",
      then: act.http({ method: "DELETE", path: `='/api/tasks/' + ${task}.id`, refresh: ["s"] }),
    });
  const active = repeat({
    items: expr("filter(data.s.tasks, x => not x.completed)"),
    key: expr("task.id"),
    as: "task",
    template: row({
      title: "=task.title",
      subtitle: "=if(task.notes == '', null, task.notes)",
      value: "=formatNumber(task.done) + ' / ' + formatNumber(task.estimate)",
      icon: "=if(task.id == data.s.timer.taskId, 'target', 'circle')",
      iconColor: "=if(task.id == data.s.timer.taskId, 'accent', 'ink3')",
      accessory: "chevron",
      onTap: open("task"),
      leadingSwipe: [{ label: t.t("pomodoro.task.complete", "Complete"), icon: "check", tint: "green", action: act.http({ method: "POST", path: "='/api/tasks/' + task.id + '/complete'", refresh: ["s"], then: act.haptic("success") }) }],
      swipe: [
        { label: t.t("pomodoro.delete", "Delete"), icon: "trash", role: "destructive", action: del("task") },
        { label: t.t("pomodoro.task.set_current", "Set as current"), icon: "target", tint: "accent", if: "=task.id != data.s.timer.taskId", action: makeCurrent(t, "task") },
      ],
      menu: [
        { label: t.t("pomodoro.task.set_current", "Set as current"), icon: "target", if: "=task.id != data.s.timer.taskId", action: makeCurrent(t, "task") },
        { label: t.t("pomodoro.task.complete", "Complete"), icon: "check", action: act.http({ method: "POST", path: "='/api/tasks/' + task.id + '/complete'", refresh: ["s"] }) },
        { divider: true },
        { label: t.t("pomodoro.delete", "Delete"), icon: "trash", role: "destructive", action: del("task") },
      ],
    }),
  });
  const done = repeat({
    items: expr("filter(data.s.tasks, x => x.completed)"),
    key: expr("task.id"),
    as: "task",
    template: row({
      title: "=task.title",
      value: "=formatNumber(task.done) + ' / ' + formatNumber(task.estimate)",
      icon: "checkCircle",
      iconColor: "green",
      onTap: open("task"),
      leadingSwipe: [{ label: t.t("pomodoro.task.reopen", "Reopen"), icon: "undo", tint: "accent", action: act.http({ method: "POST", path: "='/api/tasks/' + task.id + '/uncomplete'", refresh: ["s"] }) }],
      swipe: [{ label: t.t("pomodoro.delete", "Delete"), icon: "trash", role: "destructive", action: del("task") }],
    }),
  });
  const anyDone = "some(data.s.tasks, x => x.completed)";
  return when(
    "=data.s != null and isEmpty(data.s.tasks)",
    empty({
      icon: "checklist",
      title: t.t("pomodoro.tasks.empty", "No tasks yet"),
      message: t.t("pomodoro.tasks.empty.text", "Add what you want to work on, and how many rounds it should take."),
      button: { label: t.t("pomodoro.task.new", "New task"), action: act.navigate("/api/ui/tasks/new", "sheet") },
    }),
    page(
      [
        split(
          [
            list(
              [
                section([row({ title: t.t("pomodoro.task.new", "New task"), icon: "add", iconColor: "accent", onTap: act.navigate("/api/ui/tasks/new", "sheet") }), active], {
                  header: t.t("pomodoro.tasks.active", "To do"),
                  footer: t.t("pomodoro.tasks.footer", "Pomodoros done / estimated. Swipe to complete, delete or work on a task."),
                }),
              ],
              { style: "insetGrouped" },
            ),
          ],
          [
            todayCard(t),
            list(
              [
                section([done], { header: t.t("pomodoro.tasks.done", "Completed"), if: `=${anyDone}` }),
                section(
                  [
                    button(t.t("pomodoro.tasks.clear", "Clear completed"), act.confirm({
                      title: t.t("pomodoro.tasks.clear.confirm", "Clear every completed task?"),
                      message: t.t("pomodoro.tasks.clear.text", "Their focus time stays in your history."),
                      confirm: t.t("pomodoro.tasks.clear", "Clear completed"),
                      role: "destructive",
                      then: act.http({ method: "POST", path: "/api/tasks/clear", refresh: ["s"] }),
                    }), { style: "destructive", icon: "trash" }),
                  ],
                  { if: `=${anyDone}` },
                ),
              ],
              { style: "insetGrouped" },
            ),
          ],
          [7, 5],
        ),
      ],
      ["s"],
    ),
  );
}

// ───── Stats

function statsTab(t: Translator): Block {
  const metric = `=if(state.by == 'pomodoros', item.pomodoros, item.focusMinutes)`;
  const today = card([
    text(t.t("pomodoro.today", "Today"), { style: "headline" }),
    chart({
      kind: "gauge",
      arc: 270,
      value: "=coalesce(data.stats.today.pomodoros, 0)",
      min: 0,
      max: "=coalesce(data.stats.today.goal, 8)",
      color: "accent",
      centerText: "=formatNumber(coalesce(data.stats.today.pomodoros, 0)) + ' / ' + formatNumber(coalesce(data.stats.today.goal, 8))",
      label: `=${minutesText("coalesce(data.stats.today.focusMinutes, 0)")}`,
      height: 180,
      a11y: { label: `=replace(replace(${lit(t.t("pomodoro.stats.today.a11y", "Today: {done} of {goal} pomodoros"))}, "{done}", formatNumber(coalesce(data.stats.today.pomodoros, 0))), "{goal}", formatNumber(coalesce(data.stats.today.goal, 8)))` },
    }),
    hstack(
      [
        vstack([text("=formatNumber(coalesce(data.stats.streak.current, 0))", { style: "title2", weight: "bold" }), text(t.t("pomodoro.streak", "Day streak"), { style: "caption", color: "ink2" })], { spacing: "xxs", align: "center", grow: 1 }),
        vstack([text("=formatNumber(coalesce(data.stats.streak.best, 0))", { style: "title2", weight: "bold" }), text(t.t("pomodoro.streak.best", "Best streak"), { style: "caption", color: "ink2" })], { spacing: "xxs", align: "center", grow: 1 }),
      ],
      { spacing: "md" },
    ),
  ]);
  // `grow` shares a row's width; in a column the pickers stretch instead
  const pickers = (grow?: number): Block[] => [
    { type: "segmented", bind: "by", options: [{ value: "focusMinutes", label: t.t("pomodoro.stats.minutes", "Focus time") }, { value: "pomodoros", label: t.t("pomodoro.stats.pomodoros", "Pomodoros") }], ...(grow ? { grow } : {}) } as Block,
    { type: "segmented", bind: "span", options: [{ value: "days", label: t.t("pomodoro.stats.days", "14 days") }, { value: "weeks", label: t.t("pomodoro.stats.weeks", "12 weeks") }], ...(grow ? { grow } : {}) } as Block,
  ];
  const byTime = card([
    hstack([text(t.t("pomodoro.stats.history", "Over time"), { style: "headline", grow: 1 })]),
    // side by side when there is room, one above the other on a phone held upright
    switchOn(
      "=if(coalesce(env.width, 400) >= 560, 'wide', 'narrow')",
      { wide: hstack(pickers(1), { spacing: "sm" }) },
      { default: vstack(pickers(), { spacing: "sm", align: "stretch" }) },
    ),
    chart({
      kind: "bar",
      data: "=if(state.span == 'weeks', data.stats.weeks, data.stats.days)",
      x: "=if(state.span == 'weeks', item.week, item.day)",
      y: metric,
      xType: "date",
      color: "accent",
      height: 220,
      a11y: { label: `=if(state.by == 'pomodoros', ${lit(t.t("pomodoro.stats.chart.pomodoros", "Pomodoros per day or week"))}, ${lit(t.t("pomodoro.stats.chart.minutes", "Focus minutes per day or week"))})` },
    }),
  ]);
  const byTask = section(
    [
      repeat({
        items: expr("coalesce(data.stats.tasks, [])"),
        key: expr("task.id"),
        as: "task",
        template: row({ title: "=task.title", value: `=${minutesText("task.focusMinutes")}`, icon: "target", iconColor: "accent" }),
      }),
    ],
    { header: t.t("pomodoro.stats.by_task", "Focus time by task"), if: "=not isEmpty(data.stats.tasks)" },
  );
  const totals = section(
    [
      row({ title: t.t("pomodoro.stats.total.pomodoros", "Pomodoros"), icon: "timer", iconColor: "accent", value: "=formatNumber(coalesce(data.stats.totals.pomodoros, 0))" }),
      row({ title: t.t("pomodoro.stats.total.minutes", "Focus time"), icon: "hourglass", iconColor: "teal", value: `=${minutesText("coalesce(data.stats.totals.focusMinutes, 0)")}` }),
      row({ title: t.t("pomodoro.stats.total.tasks", "Tasks completed"), icon: "checkCircle", iconColor: "green", value: "=formatNumber(coalesce(data.stats.totals.tasksCompleted, 0))" }),
      row({ title: t.t("pomodoro.history", "History"), icon: "clock", iconColor: "gray", accessory: "chevron", onTap: act.navigate("/api/ui/history") }),
    ],
    { header: t.t("pomodoro.stats.totals", "All time") },
  );
  return page([split([today], [byTime], [5, 7]), split([list([totals], { style: "insetGrouped" })], [list([byTask], { style: "insetGrouped" })], [5, 7])], ["s", "stats"]);
}

// ───── Settings

/** The settings' state from the server's answer (`from`: where the settings are). */
function settingsFromData(from = "data.s.settings"): Action {
  const keys = ["focus", "short", "long", "longEvery", "autoStartBreaks", "autoStartFocus", "dailyGoal", "soundVolume", "endSound"];
  return act.set({ ...Object.fromEntries(keys.map((k) => [k, `=coalesce(${from}.${k}, state.${k})`])), focusSound: `=coalesce(${from}.focusSound, 'none')` }, undefined, { if: `=${from} != null` });
}

/** Save one setting, then take what the server answers (it is the truth). */
const save = (key: string, value: string): Action =>
  act.http({ method: "PUT", path: "/api/settings", body: { [key]: value }, refresh: ["s"], then: settingsFromData("result.body.settings") });

function settingsTab(t: Translator): Block {
  const minutes = (key: "focus" | "short" | "long", label: string): Block =>
    field({
      kind: "stepper",
      bind: key,
      label: `=replace(replace(${lit(t.t("pomodoro.settings.minutes", "{name}: {minutes} min", { name: "{name}", minutes: "{minutes}" }))}, "{name}", ${lit(label)}), "{minutes}", formatNumber(state.${key}))`,
      min: LIMITS[key].min,
      max: LIMITS[key].max,
      step: 1,
      onChange: save(key, "=event.value"),
    });
  const notifications = `if(env.notifications == 'granted', ${lit(t.t("pomodoro.notify.on", "On"))}, if(env.notifications == 'denied', ${lit(t.t("pomodoro.notify.denied", "Off (in the system's settings)"))}, if(env.notifications == 'default', ${lit(t.t("pomodoro.notify.default", "Not asked yet"))}, ${lit(t.t("pomodoro.notify.unsupported", "Not available here"))})))`;
  return settings([
    section(
      [
        minutes("focus", phaseName(t, "focus")),
        minutes("short", phaseName(t, "short")),
        minutes("long", phaseName(t, "long")),
        field({
          kind: "stepper",
          bind: "longEvery",
          label: `=replace(${lit(t.t("pomodoro.settings.long_every", "Long break after {rounds} rounds", { rounds: "{rounds}" }))}, "{rounds}", formatNumber(state.longEvery))`,
          min: LIMITS.longEvery.min,
          max: LIMITS.longEvery.max,
          step: 1,
          onChange: save("longEvery", "=event.value"),
        }),
      ],
      { header: t.t("pomodoro.tab.timer", "Timer") },
    ),
    section(
      [
        field({ kind: "toggle", bind: "autoStartBreaks", label: t.t("pomodoro.settings.auto_breaks", "Start breaks on their own"), onChange: save("autoStartBreaks", "=event.value") }),
        field({ kind: "toggle", bind: "autoStartFocus", label: t.t("pomodoro.settings.auto_focus", "Start focus rounds on their own"), onChange: save("autoStartFocus", "=event.value") }),
      ],
      { header: t.t("pomodoro.settings.auto", "Auto-start"), footer: t.t("pomodoro.settings.auto.footer", "With both on, rounds and breaks follow each other until you pause.") },
    ),
    section(
      [
        field({
          kind: "stepper",
          bind: "dailyGoal",
          label: `=replace(${lit(t.t("pomodoro.settings.goal", "Daily goal: {count}", { count: "{count}" }))}, "{count}", formatNumber(state.dailyGoal))`,
          min: LIMITS.dailyGoal.min,
          max: LIMITS.dailyGoal.max,
          step: 1,
          onChange: save("dailyGoal", "=event.value"),
        }),
      ],
      { header: t.t("pomodoro.settings.goal.header", "Daily goal"), footer: t.t("pomodoro.settings.goal.footer", "Pomodoros a day. Your streak counts the days you reach it.") },
    ),
    section(
      [
        field({
          kind: "picker",
          bind: "focusSound",
          label: t.t("pomodoro.settings.sound", "Focus sound"),
          pickerStyle: "menu",
          options: [
            { value: "none", label: t.t("pomodoro.sound.none", "None") },
            { value: "white", label: t.t("pomodoro.sound.white", "White noise") },
            { value: "pink", label: t.t("pomodoro.sound.pink", "Pink noise") },
            { value: "brown", label: t.t("pomodoro.sound.brown", "Brown noise") },
            { value: "tick", label: t.t("pomodoro.sound.tick", "Ticking") },
          ],
          onChange: save("focusSound", "=if(event.value == 'none', null, event.value)"),
        }),
        field({ kind: "slider", bind: "soundVolume", label: t.t("pomodoro.settings.volume", "Volume"), min: 0, max: 1, step: 0.05, if: "=state.focusSound != 'none'", onChange: save("soundVolume", "=event.value") }),
        field({ kind: "toggle", bind: "endSound", label: t.t("pomodoro.settings.end_sound", "Sound at the end of a round"), onChange: save("endSound", "=event.value") }),
      ],
      { header: t.t("pomodoro.settings.sounds", "Sounds"), footer: t.t("pomodoro.settings.sounds.footer", "The focus sound plays while a focus round runs, on the device that shows it.") },
    ),
    section(
      [
        row({ title: t.t("pomodoro.settings.notifications", "Notifications"), icon: "bell", iconColor: "red", value: `=${notifications}` }),
        when(
          "=env.notifications == 'default'",
          button(t.t("pomodoro.notify.allow_long", "Allow notifications"), act.allowNotifications(), { style: "plain", icon: "bell" }),
        ),
      ],
      { header: t.t("pomodoro.settings.notifications", "Notifications"), footer: t.t("pomodoro.settings.notifications.footer", "A notification tells you when a round ends, even when Pomodoro isn't open.") },
    ),
  ]);
}

// ───── The idle screen: a desk clock

export function idleScreen(t: Translator): ScreenDocument {
  const next = `=replace(${lit(t.t("pomodoro.next", "Next: {phase}", { phase: "{phase}" }))}, "{phase}", ${phaseExpr(t, `${T}.next`)})`;
  const words = (align: "center" | "start"): Block =>
    vstack(
      [
        vstack(
          [
            text(`=${phaseExpr(t, `${T}.phase`)}`, { style: "title2", weight: "semibold", color: "ink2", align }),
            when("=data.s.currentTask != null", text("=data.s.currentTask.title", { style: "title3", color: "ink", align, lines: 2 })),
          ],
          { spacing: "xs", align },
        ),
        dots(10),
        vstack([text(roundText(t), { style: "subheadline", color: "ink2", align }), text(next, { style: "subheadline", color: "ink2", align })], { spacing: "xxs", align }),
      ],
      { spacing: "lg", align },
    );
  const portraitSide = "=min(coalesce(env.width, 360) * 0.8, coalesce(env.height, 640) * 0.55)";
  const landscapeSide = "=min(coalesce(env.height, 400) * 0.8, coalesce(env.width, 800) * 0.5)";
  const thin = 6;
  return screen({
    title: "Pomodoro",
    ambient: { keepAwake: true, dim: 0, shift: true },
    data: { s: STATE },
    events: EVENTS,
    shortcuts: [{ keys: "space", label: t.t("pomodoro.key.toggle", "Start or pause"), action: call("/api/timer/toggle") }],
    body: switchOn(
      "=coalesce(env.orientation, 'portrait')",
      {
        // the clock and its words as one group, in the middle of the screen
        landscape: hstack([spacer(), ring(t, landscapeSide, "=min(coalesce(env.height, 400) * 0.8, coalesce(env.width, 800) * 0.5) / 4.2", thin), words("start"), spacer()], {
          spacing: "xxl",
          align: "center",
          padding: "xl",
          width: "fill",
          height: "fill",
        }),
      },
      {
        default: vstack([spacer(), ring(t, portraitSide, "=min(coalesce(env.width, 360) * 0.8, coalesce(env.height, 640) * 0.55) / 4.2", thin), words("center"), spacer()], {
          spacing: "xl",
          align: "center",
          padding: "xl",
          width: "fill",
          height: "fill",
        }),
      },
    ),
  });
}

// ───── The accessory: one line on every screen while a round runs or waits

export function accessoryScreen(t: Translator): AccessoryDocument {
  return accessory({
    data: { s: STATE },
    events: EVENTS,
    body: hstack(
      [
        shape({ shape: "circle", width: 8, height: 8, fill: `=if(${T}.phase == 'focus', 'accent', 'teal')` }),
        text(`=${phaseExpr(t, `${T}.phase`)}`, { style: "subheadline", weight: "semibold", lines: 1 }),
        when("=data.s.currentTask != null", text("=data.s.currentTask.title", { style: "subheadline", color: "ink2", lines: 1, truncate: "end", grow: 1 }), spacer()),
        timer({ until: `=coalesce(${T}.endsAt, 0)`, running: `=${running}`, base: `=coalesce(${T}.remaining, 0)`, format: "ms", style: "subheadline", weight: "semibold", a11y: { label: `=${phaseExpr(t, `${T}.phase`)}` }, fallback: text(`=formatDuration(coalesce(${T}.remaining, 0), 'ms')`) }),
        // one control on every system: the accent's glyph in a 44-point target
        button(`=if(${running}, ${lit(t.t("pomodoro.pause", "Pause"))}, ${lit(t.t("pomodoro.resume", "Resume"))})`, call("/api/timer/toggle"), { icon: `=if(${running}, 'pause', 'play')`, iconOnly: true, style: "plain" }),
      ],
      // the dot as far from the start as the glyph from the end: md here plus the pill's own sm; the button's target
      // (44 around a 20-point glyph) is the end's inset
      { spacing: "sm", padding: { start: "md", end: "none" }, if: `=data.s != null and ${T}.status != 'idle'`, onTap: act.navigate("/api/ui/home") },
    ),
  });
}

// ───── History

export function historyScreen(t: Translator): ScreenDocument {
  const kind = `if(sess.phase != 'focus', ${lit(t.t("pomodoro.history.break", "Break"))}, if(sess.completed, ${lit(t.t("pomodoro.history.done", "Pomodoro"))}, ${lit(t.t("pomodoro.history.partial", "Focus, stopped early"))}))`;
  return screen({
    title: t.t("pomodoro.history", "History"),
    data: { h: { url: "='/api/history?tz=' + urlEncode(coalesce(env.timeZone, 'UTC'))", on: ["changed"] } },
    events: EVENTS,
    body: when(
      "=data.h != null and isEmpty(data.h.days)",
      empty({ icon: "clock", title: t.t("pomodoro.history.empty", "Nothing yet"), message: t.t("pomodoro.history.empty.text", "Your focus rounds of the last 30 days show here.") }),
      list(
        [
          repeat({
            items: expr("coalesce(data.h.days, [])"),
            key: expr("day.day"),
            as: "day",
            template: section(
              [
                repeat({
                  items: expr("day.sessions"),
                  key: expr("sess.id"),
                  as: "sess",
                  template: row({
                    title: `=${kind}`,
                    subtitle: "=coalesce(sess.taskTitle, '')",
                    value: "=formatDate(sess.ended, 'time') + ' · ' + formatDuration(if(sess.phase == 'focus', sess.focusMs, sess.endedAt - sess.startedAt), 'compact')",
                    icon: "=if(sess.phase != 'focus', 'cup', if(sess.completed, 'checkCircle', 'circle'))",
                    iconColor: "=if(sess.phase != 'focus', 'teal', if(sess.completed, 'accent', 'gray'))",
                  }),
                }),
              ],
              {
                header: "=formatDate(day.day, 'dateLong')",
                footer: `=replace(replace(${lit(t.t("pomodoro.history.day", "Pomodoros: {count} · focus: {time}", { count: "{count}", time: "{time}" }))}, "{count}", formatNumber(day.pomodoros)), "{time}", formatDuration(day.focusMinutes * 60000, 'compact'))`,
              },
            ),
          }),
        ],
        { onRefresh: act.refresh(["h"]) },
      ),
    ),
  });
}

// ───── A task: the new-task form, the edit form, the picker

/** The form for a new task (`current`: it becomes the current one) or an edit of one. */
export function taskForm(t: Translator, existing?: Task, opts: { current?: boolean } = {}): ScreenDocument {
  const fail = act.toast(`=coalesce(result.body.error, ${lit(t.t("pomodoro.task.save_failed", "Couldn't save the task."))})`, "error");
  const fields: Block[] = [
    field({ kind: "text", name: "title", label: t.t("pomodoro.task.title", "Title"), value: existing?.title, required: true, maxLength: 200, autofocus: !existing }),
    field({
      kind: "stepper",
      name: "estimate",
      label: `=replace(${lit(t.t("pomodoro.task.estimate", "Estimate: {count}", { count: "{count}" }))}, "{count}", formatNumber(coalesce(form.estimate, 1)))`,
      help: t.t("pomodoro.task.estimate.help", "How many pomodoros it should take"),
      value: existing?.estimate ?? 1,
      min: 1,
      max: 20,
      step: 1,
    }),
    field({ kind: "multiline", name: "notes", label: t.t("pomodoro.task.notes", "Notes"), value: existing?.notes ?? "", maxLength: 2000 }),
  ];
  const body = { title: "=trim(form.title)", estimate: "=form.estimate", notes: "=trim(coalesce(form.notes, ''))" };
  if (!existing) {
    return screen({
      title: t.t("pomodoro.task.new", "New task"),
      body: form("task", [section(fields), section([field({ kind: "toggle", name: "current", label: t.t("pomodoro.task.work_now", "Work on it now"), value: opts.current ?? false })])], {
        submit: {
          label: t.t("pomodoro.add", "Add"),
          action: act.http({ method: "POST", path: "/api/tasks", body: { ...body, current: "=form.current" }, then: [act.haptic("success"), act.back()], catch: fail }),
        },
      }),
    });
  }
  const path = `/api/tasks/${existing.id}`;
  return screen({
    title: t.t("pomodoro.task.edit", "Edit task"),
    data: { s: STATE },
    events: EVENTS,
    body: form(
      "task",
      [
        section(fields, { footer: `=replace(${lit(t.t("pomodoro.task.done_count", "Pomodoros done: {count}", { count: "{count}" }))}, "{count}", formatNumber(${existing.done}))` }),
        section([
          button(t.t("pomodoro.task.set_current", "Set as current"), act.http({ method: "POST", path: "/api/timer/task", body: { id: existing.id }, then: [act.haptic("success"), act.back()] }), {
            icon: "target",
            style: "plain",
            if: `=not ${existing.completed} and data.s.timer.taskId != ${lit(existing.id)}`,
          }),
          button(
            existing.completed ? t.t("pomodoro.task.reopen", "Reopen") : t.t("pomodoro.task.complete", "Complete"),
            act.http({ method: "POST", path: `${path}/${existing.completed ? "uncomplete" : "complete"}`, then: [act.haptic("success"), act.back()] }),
            { icon: existing.completed ? "undo" : "check", style: "plain" },
          ),
          button(t.t("pomodoro.delete", "Delete"), act.confirm({
            title: t.t("pomodoro.task.delete.confirm", "Delete this task?"),
            message: existing.title,
            confirm: t.t("pomodoro.delete", "Delete"),
            role: "destructive",
            then: act.http({ method: "DELETE", path, then: [act.haptic("success"), act.back()] }),
          }), { icon: "trash", style: "destructive" }),
        ]),
      ],
      { submit: { label: t.t("pomodoro.save", "Save"), action: act.http({ method: "PATCH", path, body, then: [act.haptic("success"), act.back()], catch: fail }) } },
    ),
  });
}

/** Pick the task the timer works on (or none). */
export function taskPicker(t: Translator): ScreenDocument {
  const pick = (id: string): Action => act.http({ method: "POST", path: "/api/timer/task", body: { id }, refresh: ["s"], then: act.back() });
  return screen({
    title: t.t("pomodoro.task.pick", "Pick a task"),
    data: { s: STATE },
    events: EVENTS,
    toolbar: [{ id: "add", label: t.t("pomodoro.task.new", "New task"), icon: "add", placement: "primary", action: act.navigate("/api/ui/tasks/new?current=1") }],
    body: list([
      section([
        row({ title: t.t("pomodoro.task.none", "No task"), icon: "circle", iconColor: "ink3", trailing: when("=data.s.timer.taskId == null", icon("check", { color: "accent", label: t.t("pomodoro.selected", "Selected") })), onTap: pick("=null") }),
        repeat({
          items: expr("filter(coalesce(data.s.tasks, []), x => not x.completed)"),
          key: expr("task.id"),
          as: "task",
          template: row({
            title: "=task.title",
            subtitle: "=formatNumber(task.done) + ' / ' + formatNumber(task.estimate)",
            icon: "target",
            iconColor: "=if(task.id == data.s.timer.taskId, 'accent', 'ink3')",
            trailing: when("=task.id == data.s.timer.taskId", icon("check", { color: "accent", label: t.t("pomodoro.selected", "Selected") })),
            onTap: pick("=task.id"),
          }),
        }),
      ]),
    ]),
  });
}
