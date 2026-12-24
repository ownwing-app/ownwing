// A tiny fake extension for the renderer's tests and screenshots: it serves the documents of
// packages/contracts/ui/examples/ at their paths, the data and actions those documents call, an event
// stream, and (with `staticDir`) the built renderer. In memory; nothing leaves this process.
import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { extname, join, normalize } from "node:path";

const EXAMPLES = new URL("../../../contracts/ui/examples/", import.meta.url);
const example = (f) => JSON.parse(readFileSync(new URL(f, EXAMPLES), "utf8"));
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".png": "image/png", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".json": "application/json", ".wasm": "application/wasm" };
const MEDIA = "application/vnd.ownwing.ui+json";

export function start({ port = 0, now = new Date().toISOString(), staticDir = null, rtl = false } = {}) {
  const today = new Date(now);
  const iso = (d) => d.toISOString().replace(/\.\d{3}Z$/, "Z");
  const at = (dayOffset, h, m = 0) => {
    const d = new Date(Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate() + dayOffset, h, m));
    return iso(d);
  };
  const monday = -((today.getUTCDay() + 6) % 7);

  const tasks = [
    ["Plan the quarter", "Roadmap and budget", 0, 9, false],
    ["Call the plumber", "About the kitchen tap", 0, 14, false],
    ["Renew passport", null, 3, 10, false],
    ["Book flights", "Lisbon, May", 3, 16, false],
    ["Water the plants", null, 1, 8, true],
    ["Send invoices", "Three clients", 1, 17, false],
    ["Read the lease", null, null, null, false],
    ["Back up photos", "External drive", null, null, false],
  ].map(([title, notes, d, h, done], i) => ({ id: String(i + 1), title, notes, due: d === null ? null : at(d, h), done, list: "home", estimate: 30, url: null }));
  let prefs = { reminders: true, sound: true, digest: "weekly", lists: [{ id: "home" }, { id: "work" }], bytes: 4_200_000, version: "0.1.0", host: "example.localhost" };
  const colors = ["blue", "green", "orange", "purple"];
  let events = [
    ["Stand-up", 0, 9, 30, "blue"], ["Design review", 0, 11, 60, "purple"], ["Lunch with Sam", 0, 12, 60, "green"],
    ["Dentist", 1, 15, 45, "orange"], ["Focus time", 2, 9, 120, "blue"], ["Team offsite", 3, 10, 180, "purple"], ["Yoga", 4, 18, 60, "green"],
    ["Planning", 5, 10, 60, "blue"], ["Groceries", 2, 17, 30, "orange"],
  ].map(([title, d, h, min, color], i) => ({ id: `ev${i + 1}`, title, start: at(monday + d, h), end: iso(new Date(Date.parse(at(monday + d, h)) + min * 60000)), color: color ?? colors[i % 4] }));
  // some across the month
  for (let i = 0; i < 10; i++) events.push({ id: `m${i}`, title: ["Rent", "Gym", "Book club", "Dinner", "Call mum"][i % 5], start: at(-9 + i * 3, 19), end: at(-9 + i * 3, 20), color: colors[i % 4] });

  // the diet and gym showcase (fitness-*.json): deterministic data around `today`
  const ymd = (off) => at(off, 12).slice(0, 10);
  const fit = {
    goal: { kcal: 2200, protein: 150, carbs: 240, fat: 70 },
    foods: [
      ["f1", "breakfast", "Greek yogurt, berries, honey", "1 bowl", 310, 24, 38, 7], ["f2", "breakfast", "Black coffee", "1 cup", 5, 0, 1, 0],
      ["f3", "lunch", "Chicken and quinoa bowl", "450 g", 640, 52, 62, 16], ["f4", "lunch", "Sparkling water, lemon", "500 ml", 0, 0, 0, 0],
      ["f5", "snacks", "Banana and almond butter", "1 + 1 tbsp", 245, 6, 34, 10], ["f6", "snacks", "Whey shake", "1 scoop", 120, 24, 3, 2],
    ].map(([id, meal, name, qty, kcal, protein, carbs, fat]) => ({ id, meal, name, qty, kcal, protein, carbs, fat })),
    sets: [
      ["Bench press", [[8, 60, true], [8, 60, true], [8, 62.5, false]]], ["Overhead press", [[10, 35, true], [10, 35, false], [10, 35, false]]],
      ["Incline dumbbell press", [[12, 22, false], [12, 22, false], [12, 22, false]]], ["Triceps pushdown", [[12, 25, false], [12, 25, false], [12, 25, false]]],
    ].map(([name, sets], e) => ({ id: `e${e}`, name, sets: sets.map(([reps, weight, done], i) => ({ id: `s${e}_${i}`, reps, weight, done })) })),
    workouts: [
      ["w1", "Pull day", -2, 0, 60, "blue", "dumbbell"], ["w2", "Push day", 0, 0, 52, "orange", "dumbbell"], ["w3", "Legs", 2, 0, 65, "purple", "dumbbell"],
      ["w4", "Long run", 3, 0, 45, "green", "bolt"], ["w5", "Mobility", 3, 1, 20, "teal", "leaf"], ["w6", "Upper body", 1, 0, 55, "blue", "dumbbell"],
    ].map(([id, name, d, slot, minutes, color, icon]) => ({ id, name, off: d, slot, minutes, color, icon })),
  };
  const MEALS = [["breakfast", "Breakfast", "cup", "orange"], ["lunch", "Lunch", "fork", "green"], ["dinner", "Dinner", "fork", "blue"], ["snacks", "Snacks", "leaf", "pink"]];
  const fitToday = () => ({
    goal: fit.goal,
    meals: MEALS.map(([id, name, icon, color]) => ({ id, name, icon, color, items: fit.foods.filter((f) => f.meal === id) })),
    workout: { id: "w2", name: "Push day", minutes: 52, exercises: fit.sets },
  });
  const fitPlan = (from) => {
    const base = Date.parse(`${from}T00:00:00Z`);
    const dateAt = (i) => new Date(base + i * 86400000).toISOString().slice(0, 10);
    const slots = ["Breakfast", "Lunch", "Dinner"];
    const plates = [[["Overnight oats", 420], ["Eggs on rye toast", 460], ["Yogurt, granola, fruit", 390]], [["Chicken quinoa bowl", 640], ["Tuna and white bean salad", 580], ["Falafel wrap", 610]], [["Salmon, rice and greens", 680], ["Chilli with beans", 720], ["Pasta with turkey ragu", 750]]];
    const looks = [["cup", "orange"], ["fork", "green"], ["fork", "blue"]];
    const days = Array.from({ length: 7 }, (_, i) => {
      const meals = slots.map((slot, k) => ({ id: `d${i}m${k}`, slot, name: plates[k][(i + k) % 3][0], kcal: plates[k][(i + k) % 3][1] + (i % 2) * 40, icon: looks[k][0], color: looks[k][1] }));
      return { date: dateAt(i), kcal: meals.reduce((a, m) => a + m.kcal, 0) + 250, goal: fit.goal.kcal, meals };
    });
    const workouts = fit.workouts.map((w) => ({ ...w, date: w.date ?? ymd(w.off - monday + monday) })).filter((w) => w.date >= dateAt(0) && w.date <= dateAt(6));
    return { days, workouts };
  };
  const fitProgress = (range) => {
    const n = range === "4w" ? 4 : range === "6m" ? 26 : 12;
    const weeks = Array.from({ length: n }, (_, i) => ymd(monday - (n - 1 - i) * 7));
    const weight = Array.from({ length: n * 2 }, (_, i) => ({ date: ymd(-(n * 2 - 1 - i) * 3.5 | 0), kg: Math.round((84.6 - i * (3.1 / (n * 2)) + Math.sin(i * 1.7) * 0.35) * 10) / 10 }));
    return {
      weight,
      volume: weeks.map((week, i) => ({ week, kg: 9200 + i * (n > 12 ? 140 : 380) + ((i * 53) % 7) * 310, sessions: 3 + (i % 3 === 0 ? 1 : 0) })),
      calories: weeks.map((week, i) => ({ week, kcal: 2050 + ((i * 97) % 5) * 60, goal: 2200 })),
      streak: { current: 9, best: 21, days: Array.from({ length: 14 }, (_, i) => ({ date: ymd(-13 + i), done: ![2, 5, 6, 9].includes(i) })) },
    };
  };
  const CLIENTS = [["c1", "Sample Client Ltd", "Lyon"], ["c2", "Northwind Example", "Brussels"], ["c3", "alpha Example", "Geneva"], ["c4", "Atelier Example", "Nantes"], ["c5", "Example Bakery", "Lille"], ["c6", "Harbour Example", "Porto"]].map(([id, name, city]) => ({ id, name, city }));
  const invoices = [["i1", "INV-0042", "Sample Client Ltd", 1305, "Sent"], ["i2", "INV-0041", "Northwind Example", 585, "Paid"], ["i3", "INV-0040", "alpha Example", 90, "Overdue"], ["i4", "INV-0043", "Atelier Example", 2400, "Draft"], ["i5", "INV-0039", "Example Bakery", 310.5, "Archived"], ["i6", "INV-0038", "Harbour Example", 760, "Overdue"]]
    .map(([id, number, client, amount, status]) => ({ id, number, client, amount, status, date: "2026-12-01" }));
  let timerRunning = true;
  // revision 4: the live activity, a 25-minute focus round that started at `now` (an alert `alertIn` ms after it)
  const live = { running: true, left: 1500000, until: Date.parse(now) + 1500000, alertIn: 1500000, ended: false };
  const liveDoc = () => ({
    version: 1,
    activity: live.ended ? null : {
      id: "round-1", title: "Focus", subtitle: "Write the report", icon: "timer", color: "#E5533D",
      timer: live.running ? { until: live.until, running: true, total: 1500000 } : { until: live.until, running: false, base: live.left, total: 1500000 },
      actions: [
        live.running ? { id: "pause", label: "Pause", icon: "pause", path: "/api/live/pause" } : { id: "resume", label: "Resume", icon: "play", path: "/api/live/resume" },
        { id: "skip", label: "Skip", icon: "skip", path: "/api/live/skip" },
      ],
      open: "/api/ui/ambient", sound: "brown", volume: 0.4,
    },
    alerts: live.ended || !live.running ? [] : [{ id: "end-1", at: Date.parse(now) + live.alertIn, title: "Focus done", body: "Time for a short break.", sound: true, actions: true }],
  });
  const log = { requests: [], actions: [] };
  const sse = new Set();
  const emit = (name) => sse.forEach((res) => res.write(`event: ${name}\ndata: {}\n\n`));

  const docs = {
    "/api/ui/home": () => example("tasks.json"),
    "/api/ui/tasks/new": () => example("task-new.json"),
    "/api/ui/settings": () => example("settings.json"),
    "/api/ui/overview": () => example("overview.json"),
    "/api/ui/planner/month": () => example("planner-month.json"),
    "/api/ui/planner/week": () => example("planner-week.json"),
    "/api/ui/fitness/today": () => example("fitness-today.json"),
    "/api/ui/fitness/plan": () => example("fitness-plan.json"),
    "/api/ui/fitness/progress": () => example("fitness-progress.json"),
    "/api/ui/fitness/workout": (q) => {
      const w = fit.workouts.find((x) => x.id === q.get("id")) ?? fit.workouts[0];
      return { version: 1, title: w.name, body: { type: "detail", title: w.name, subtitle: "Workout", icon: w.icon, iconColor: w.color, fields: [{ label: "Day", value: `=formatDate('${w.date}', 'dateLong')` }, { label: "Lasts", value: `${w.minutes} min` }] } };
    },
    "/api/ui/lists": () => ({ version: 1, title: "Lists", body: { type: "list", children: [{ type: "section", children: [{ type: "row", title: "Home", icon: "home", iconColor: "blue" }, { type: "row", title: "Work", icon: "folder", iconColor: "orange" }] }] } }),
    "/api/ui/planner/event": (q) => {
      const e = events.find((x) => x.id === q.get("id")) ?? events[0];
      return { version: 1, title: e.title, body: { type: "detail", title: e.title, subtitle: "Event", icon: "calendar", iconColor: e.color, fields: [{ label: "Starts", value: `=formatDate('${e.start}', 'datetime')` }, { label: "Ends", value: `=formatDate('${e.end}', 'datetime')` }] } };
    },
    "/api/ui/timer": () => example("timer.json"),
    "/api/ui/document": () => example("document.json"),
    "/api/ui/table": () => example("table.json"),
    "/api/ui/richtext": () => example("richtext.json"),
    "/api/ui/gradients": () => example("gradients.json"),
    // revision 3
    "/api/ui/accessory": () => example("accessory.json"),
    "/api/ui/inputs": () => example("inputs.json"),
    "/api/ui/charts": () => example("charts.json"),
    "/api/ui/actions": () => example("actions.json"),
    // revision 4: the ambient clock, and a screen of the live activity's tests
    "/api/ui/ambient": () => example("ambient.json"),
    // revision 5: the live barcode scanner
    "/api/ui/scanner": () => example("scanner.json"),
    "/api/ui/scanner-push": () => ({ version: 1, title: "Scan", state: { code: null }, body: { type: "vstack", spacing: "md", padding: "md", align: "stretch", children: [
      { type: "scanner", bind: "code", fallback: { type: "text", text: "No camera" } },
      { type: "text", text: "=state.code ?? 'none'", id: "code" },
      { type: "button", label: "Open lists", action: { do: "navigate", to: "/api/ui/lists" } },
    ] } }),
    "/api/ui/focus": () => ({ version: 1, title: "Pomodoro", events: { url: "/api/ui/events" }, shortcuts: [{ keys: "mod+k", label: "Mark", action: { do: "set", state: "marked", value: true } }], state: { asked: null, marked: false }, body: { type: "vstack", spacing: "md", padding: "lg", align: "start", children: [
      { type: "text", text: "='Notifications: ' + env.notifications", id: "perm" },
      { type: "text", text: "='Orientation: ' + env.orientation + ' ' + env.width + 'x' + env.height", id: "size" },
      { type: "text", text: "='Asked: ' + state.asked", id: "asked" },
      { type: "button", label: "Allow notifications", action: { do: "allowNotifications", then: { do: "set", state: "asked", value: "=result.body.granted" } } },
      { type: "button", label: "Pause", action: { do: "http", path: "/api/live/pause" } },
      { type: "button", label: "Open the clock", action: { do: "navigate", to: "/api/ui/ambient", present: "fullScreen" } },
    ] } }),
    "/api/ui/ambient-keys": () => ({ version: 1, title: "Keys", ambient: { dim: 10 }, state: { n: 0 }, shortcuts: [{ keys: "n", label: "Count", action: { do: "set", state: "n", value: "=state.n + 1" } }], body: { type: "vstack", padding: "lg", spacing: "md", children: [
      { type: "text", text: "='Count ' + state.n", style: "largeTitle", id: "count" },
      { type: "button", label: "Add", action: { do: "set", state: "n", value: "=state.n + 1" } },
    ] } }),
    // `grow` in a column: in a stack with no height (the body's scroll) a child keeps its own height; in a stack of a
    // fixed height the children share what is left over by their ratios
    "/api/ui/grow": () => ({ version: 1, title: "Grow", body: { type: "vstack", spacing: "none", children: [
      { type: "vstack", id: "loose", spacing: "none", children: [{ type: "vstack", id: "looseChild", grow: 1, padding: "md", background: "surface", children: [{ type: "text", text: "Kept" }, { type: "text", text: "Its height" }] }] },
      { type: "vstack", id: "fixed", spacing: "none", height: 300, children: [
        { type: "vstack", id: "one", grow: 1, background: "surface", children: [{ type: "text", text: "One" }] },
        { type: "vstack", id: "two", grow: 2, background: "surface2", children: [{ type: "text", text: "Two" }] },
      ] },
    ] } }),
    // a long page and a long tab, each ending with a button: under the phone's accessory bar, nothing may hide
    "/api/ui/long": () => ({ version: 1, title: "Long", body: { type: "vstack", spacing: "md", padding: "lg", children: [
      ...Array.from({ length: 40 }, (_, i) => ({ type: "text", text: `Line ${i + 1}` })),
      { type: "button", id: "end", label: "The end", action: { do: "toast", message: "End" } },
    ] } }),
    "/api/ui/long-tabs": () => ({ version: 1, title: "Long tabs", body: { type: "tabs", tabs: [
      { id: "a", label: "Rows", icon: "list", body: { type: "list", style: "insetGrouped", children: [
        { type: "section", children: Array.from({ length: 30 }, (_, i) => ({ type: "row", title: `Row ${i + 1}` })) },
        { type: "button", id: "end", label: "The end", action: { do: "toast", message: "End" } },
      ] } },
      { id: "b", label: "Other", icon: "star", body: { type: "text", text: "Other" } },
    ] } }),
    "/api/ui/inbox": () => ({ version: 1, title: "Inbox", body: { type: "vstack", padding: "lg", children: [{ type: "text", text: "Nothing new.", style: "headline" }] } }),
    // screens only the tests open: a six-page PDF bound to a page, broken files, and a hostile rich text
    "/api/ui/document-pages": () => ({ version: 1, title: "Report", state: { page: 1 }, body: { type: "vstack", spacing: "md", padding: "lg", align: "stretch", children: [
      { type: "text", text: "='Page ' + state.page", style: "headline", id: "where" },
      { type: "hstack", spacing: "sm", children: [{ type: "button", label: "Go to 5", action: { do: "set", state: "page", value: 5 } }, { type: "button", label: "Go to 99", action: { do: "set", state: "page", value: 99 } }] },
      { type: "document", src: "/api/reports/pages/pdf", kind: "pdf", title: "Quarterly report", height: 420, page: "page" },
    ] } }),
    "/api/ui/document-errors": () => ({ version: 1, title: "Broken files", body: { type: "vstack", spacing: "md", padding: "lg", align: "stretch", children: [
      { type: "document", src: "/api/invoices/wrong-type/pdf", kind: "pdf", title: "Not a PDF" },
      { type: "document", src: "/api/invoices/huge/pdf", kind: "pdf", title: "Too big" },
      { type: "document", src: "/api/invoices/missing/pdf", kind: "pdf", title: "Missing" },
    ] } }),
    "/api/ui/richtext-hostile": () => ({ version: 1, title: "Hostile", body: { type: "vstack", padding: "lg", children: [{ type: "richtext", content: { blocks: [
      { type: "paragraph", inline: [{ type: "link", href: "javascript:window.__pwned=1", inline: ["js link"] }, " ", { type: "link", href: "data:text/html,<script>window.__pwned=1</script>", inline: ["data link"] }, " ", { type: "link", href: "https://example.com/ok", inline: ["good link"] }] },
      { type: "image", src: "https://evil.example/pixel.gif", alt: "remote" },
      { type: "image", src: "javascript:window.__pwned=1", alt: "js image" },
      { type: "paragraph", inline: ["<img src=x onerror=window.__pwned=1><script>window.__pwned=1</script>", { type: "text", text: "styled", color: "red;background:url(https://evil.example/x)" }] },
    ] } }] } }),
    "/api/ui/future": () => ({ version: 2, body: { type: "vstack", children: [] } }),
    "/api/ui/unknown": () => ({ version: 1, title: "Newer blocks", body: { type: "vstack", padding: "lg", spacing: "md", children: [
      { type: "text", text: "A block this renderer doesn't know:", style: "headline" },
      { type: "hologram", glow: true },
      { type: "hologram", fallback: { type: "text", text: "…but its fallback draws.", color: "accent" } },
      { type: "button", label: "Unknown action", action: { do: "teleport" } },
    ] } }),
  };
  const taskOf = (id) => tasks.find((t) => t.id === id);
  const stats = () => ({
    total: 2486.5, currency: "EUR", days: 30, count: 42, change: 0.082,
    byDay: Array.from({ length: 14 }, (_, i) => ({ day: at(-13 + i, 12).slice(0, 10), total: 40 + ((i * 37) % 90) })),
    byCategory: [{ name: "Food", total: 820 }, { name: "Transport", total: 410 }, { name: "Home", total: 960 }, { name: "Fun", total: 296.5 }],
    byMonth: ["01", "02", "03"].flatMap((m) => ["Alice", "Sam"].map((person, i) => ({ month: `2026-${m}-01`, person, total: 500 + i * 220 + Number(m) * 40 }))),
  });

  const server = createServer(async (req, res) => {
    const url = new URL(req.url, "http://x");
    const send = (status, body, type = "application/json") => {
      res.writeHead(status, { "Content-Type": type });
      res.end(typeof body === "string" ? body : JSON.stringify(body));
    };
    const readBody = async () => {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      const raw = Buffer.concat(chunks).toString();
      try { return raw ? JSON.parse(raw) : null; } catch { return raw; }
    };
    const p = url.pathname;
    if (p.startsWith("/api/")) log.requests.push({ method: req.method, path: p + url.search, headers: { ...req.headers } });
    if (req.method !== "GET" && p.startsWith("/api/") && req.headers["x-ownwing-ui"] !== "1") return send(403, { error: "x-ownwing-ui required" });
    if (p === "/__ow/config") {
      // the fake server plays three apps; the page's own ?entry= (the Referer of this fetch) says which
      const e = new URL(req.headers.referer ?? "http://x/").searchParams.get("entry") ?? "";
      const app = e.startsWith("/api/ui/fitness") ? { id: "fit", name: "Fit", color: "#16a34a" } : e.startsWith("/api/ui/planner") ? { id: "planner", name: "Planner", color: "#e5484d" } : { id: "tasks", name: "Tasks", color: "#36A9FF" };
      // revision 3: the timer app has an accessory bar (`?accessory=1` asks for it on any screen)
      const accessory = new URL(req.headers.referer ?? "http://x/").searchParams.get("accessory") === "1" ? "/api/ui/accessory" : undefined;
      // revision 4: `?live=1` gives the app a live activity
      const liveP = new URL(req.headers.referer ?? "http://x/").searchParams.get("live") === "1" ? "/api/ui/live" : undefined;
      return send(200, { entry: "/api/ui/home", accessory, live: liveP, app: { ...app, languages: ["ar"] }, person: { sub: "u1", name: "Alice Martin", username: "alice" }, locale: rtl ? "ar" : undefined });
    }
    if (p === "/auth/login") { res.writeHead(302, { Location: url.searchParams.get("next") ?? "/" }); return res.end(); }
    if (p === "/__ow/log") return send(200, log);
    if (p === "/icon.svg") return send(200, '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120"><rect x="3" y="3" width="114" height="114" rx="27" fill="#36A9FF" stroke="#14183D" stroke-width="5"/><path d="M34 62l17 17 36-38" fill="none" stroke="#14183D" stroke-width="12" stroke-linecap="round" stroke-linejoin="round"/></svg>', "image/svg+xml");
    if (p === "/avatar.svg") return send(200, '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#5856d6"/><text x="20" y="26" text-anchor="middle" font-size="16" fill="#fff" font-family="sans-serif">AM</text></svg>', "image/svg+xml");
    if (p === "/api/ui/events") {
      res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-cache" });
      res.write(": hello\n\n");
      sse.add(res);
      req.on("close", () => sse.delete(res));
      return;
    }
    if (docs[p]) return send(200, docs[p](url.searchParams), MEDIA);
    let m;
    if ((m = p.match(/^\/api\/ui\/tasks\/(\w+)$/))) return send(200, example("task.json"), MEDIA);
    if (p === "/api/fitness/today") return send(200, fitToday());
    if (p === "/api/fitness/plan") return send(200, fitPlan(url.searchParams.get("from") ?? ymd(monday)));
    if (p === "/api/fitness/progress") return send(200, fitProgress(url.searchParams.get("range") ?? "12w"));
    if ((m = p.match(/^\/api\/fitness\/sets\/(\w+)$/)) && req.method === "PATCH") {
      const b = await readBody();
      log.actions.push({ method: "PATCH", path: p, body: b });
      for (const e of fit.sets) for (const set of e.sets) if (set.id === m[1]) set.done = !!b.done;
      return send(200, { ok: true });
    }
    if (p === "/api/fitness/foods" && req.method === "POST") { const b = await readBody(); log.actions.push({ method: "POST", path: p, body: b }); fit.foods.push({ id: `f${fit.foods.length + 1}`, qty: "1 serving", ...b }); emit("fitness"); return send(201, { ok: true }); }
    if ((m = p.match(/^\/api\/fitness\/foods\/(\w+)$/)) && req.method === "DELETE") { log.actions.push({ method: "DELETE", path: p }); fit.foods = fit.foods.filter((f) => f.id !== m[1]); emit("fitness"); return send(200, { ok: true }); }
    if (p === "/api/fitness/workouts" && req.method === "POST") { const b = await readBody(); log.actions.push({ method: "POST", path: p, body: b }); fit.workouts.push({ id: `w${fit.workouts.length + 1}`, slot: 1, icon: "dumbbell", ...b, date: b.date, off: 0 }); fit.workouts.at(-1).date = b.date; emit("fitness"); return send(201, { ok: true }); }
    if ((m = p.match(/^\/api\/fitness\/workouts\/(\w+)$/)) && req.method === "PATCH") { const b = await readBody(); log.actions.push({ method: "PATCH", path: p, body: b }); const w = fit.workouts.find((x) => x.id === m[1]); if (!w) return send(404, { error: "No such workout" }); w.date = b.date; emit("fitness"); return send(200, w); }
    if (p === "/api/items" && req.method === "POST") { const b = await readBody(); log.actions.push({ method: "POST", path: p, body: b }); return send(201, { ok: true }); }
    if (p === "/api/tasks" && req.method === "GET") {
      const done = url.searchParams.get("done") === "true";
      const q = (url.searchParams.get("q") ?? "").toLowerCase();
      const all = tasks.filter((t) => (done || !t.done) && t.title.toLowerCase().includes(q));
      const from = Number(url.searchParams.get("cursor") ?? 0);
      const items = all.slice(from, from + 5);
      return send(200, { items, next: from + 5 < all.length ? String(from + 5) : null });
    }
    if ((m = p.match(/^\/api\/tasks\/(\w+)$/))) {
      const t = taskOf(m[1]);
      if (!t) return send(404, { error: "No such task" });
      if (req.method === "GET") return send(200, t);
      const body = await readBody();
      log.actions.push({ method: req.method, path: p, body });
      if (req.method === "PATCH") Object.assign(t, body);
      if (req.method === "DELETE") tasks.splice(tasks.indexOf(t), 1);
      emit("tasks");
      return send(200, t);
    }
    if (p === "/api/tasks" && req.method === "POST") { const b = await readBody(); log.actions.push({ method: "POST", path: p, body: b }); tasks.push({ id: String(tasks.length + 1), done: false, ...b }); emit("tasks"); return send(201, { ok: true }); }
    // revision 2: the files and data the new blocks' examples read
    const FIXTURE = (f) => readFileSync(new URL(`./fixtures/${f}`, import.meta.url));
    const file = (f, type) => (res.writeHead(200, { "Content-Type": type }), res.end(FIXTURE(f)));
    if (p === "/api/invoices/INV-0042/pdf") return file("../../../../contracts/ui/examples/fixtures/invoice.pdf", "application/pdf");
    if (p === "/api/reports/pages/pdf") return file("report.pdf", "application/pdf");
    if (p === "/api/invoices/INV-0042/receipt.jpg") return file("receipt.jpg", "image/jpeg");
    if (p === "/api/branding/signature.png") return file("signature.png", "image/png");
    if (p === "/api/invoices/missing/pdf") return send(404, { error: "No such file" });
    if (p === "/api/invoices/wrong-type/pdf") return send(200, "{}", "application/json");
    if (p === "/api/invoices/huge/pdf") { res.writeHead(200, { "Content-Type": "application/pdf", "Content-Length": String(30 * 1024 * 1024) }); return res.end(Buffer.alloc(1024)); }
    // revision 3: the accessory's timer, the searchable client list, the invoices and their CSV
    if (p === "/api/ui/live") { if (url.searchParams.get("alertIn")) live.alertIn = Number(url.searchParams.get("alertIn")); return send(200, liveDoc()); }
    if (p === "/api/live/config" && req.method === "POST") { const b = await readBody(); Object.assign(live, b); return send(200, liveDoc()); }
    if ((m = p.match(/^\/api\/live\/(pause|resume|skip)$/)) && req.method === "POST") {
      log.actions.push({ method: "POST", path: p });
      if (m[1] === "pause") { live.running = false; live.left = 1500000 - 60000; }
      if (m[1] === "resume") { live.running = true; }
      if (m[1] === "skip") live.ended = true;
      emit("live");
      return send(200, { ok: true });
    }
    if (p === "/api/timer/current") return send(200, { running: timerRunning, id: "e41", project: "Website redesign", startedAt: iso(new Date(Date.parse(now) - 3909000)), counted: 0 });
    if (p === "/api/timer/stop" && req.method === "POST") { log.actions.push({ method: "POST", path: p }); timerRunning = false; emit("timer"); return send(200, { ok: true }); }
    if (p === "/api/timer/start" && req.method === "POST") { log.actions.push({ method: "POST", path: p }); timerRunning = true; emit("timer"); return send(200, { ok: true }); }
    if (p === "/api/clients") {
      const q = (url.searchParams.get("q") ?? "").trim().toLowerCase();
      return send(200, { items: CLIENTS.filter((c) => c.name.toLowerCase().includes(q) || c.city.toLowerCase().includes(q)) });
    }
    if (p === "/api/invoices" && req.method === "GET") return send(200, { items: invoices });
    if (p === "/api/invoices/export.csv") { res.writeHead(200, { "Content-Type": "text/csv; charset=utf-8", "Content-Disposition": 'attachment; filename="invoices.csv"' }); return res.end("number,client,amount\n" + invoices.map((i) => `${i.number},${i.client},${i.amount}`).join("\n") + "\n"); }
    if (p === "/api/invoices/import") { const b = await readBody(); log.actions.push({ method: req.method, path: p, body: typeof b === "string" ? "(multipart)" : b }); return send(200, { imported: ["INV-0044"] }); }
    if (p === "/api/inbox/summary") return send(200, { unread: 3 });
    if ((m = p.match(/^\/api\/invoices\/([\w-]+)(\/restore)?$/)) && req.method !== "GET") { log.actions.push({ method: req.method, path: p }); emit("invoices"); return send(200, { ok: true }); }
    if (p === "/api/expenses" && req.method === "POST") { const b = await readBody(); log.actions.push({ method: "POST", path: p, body: typeof b === "string" ? "(multipart)" : b }); return send(201, { ok: true }); }
    if (p === "/api/time/current" && req.method === "GET") return send(200, { id: "e41", project: "Website redesign", counted: 0, startedAt: iso(new Date(Date.parse(now) - 3909000)) });
    if (p.startsWith("/api/time/") || p.startsWith("/api/entries")) { const b = await readBody(); log.actions.push({ method: req.method, path: p, body: b }); return send(200, { ok: true }); }
    if (p === "/api/lists") return send(200, { items: [{ id: "home", name: "Home" }, { id: "work", name: "Work" }] });
    if (p === "/api/prefs") { if (req.method === "PATCH") { const b = await readBody(); log.actions.push({ method: "PATCH", path: p, body: b }); prefs = { ...prefs, ...b }; } return send(200, prefs); }
    if (p === "/api/me") return send(200, { name: "Alice Martin", avatar: "/avatar.svg", accountUrl: "https://ownwing.example.com/account" });
    if (p === "/api/me/data" && req.method === "DELETE") { log.actions.push({ method: "DELETE", path: p, headers: { ...req.headers } }); return send(200, { ok: true }); }
    if (p === "/api/export") return send(200, { url: "https://example.com/export.zip" });
    if (p === "/api/stats") return send(200, stats());
    if (p === "/api/expenses") return send(200, { items: [["Corner Bakery", -2, 12.4, "orange"], ["Metro pass", -3, 64, "blue"], ["Hardware store", -6, 38.9, "green"]].map(([merchant, d, amount, color], i) => ({ id: `x${i}`, merchant, date: at(d, 12), amount, currency: "EUR", color })) });
    if (p === "/api/events" && req.method === "GET") {
      const from = Date.parse(url.searchParams.get("from") ?? "1970-01-01");
      const to = Date.parse(url.searchParams.get("to") ?? "2100-01-01");
      return send(200, { items: events.filter((e) => Date.parse(e.start) >= from && Date.parse(e.start) < to) });
    }
    if (p === "/api/events" && req.method === "POST") { const b = await readBody(); log.actions.push({ method: "POST", path: p, body: b }); events.push({ id: `n${events.length}`, ...b }); emit("events"); return send(201, { ok: true }); }
    if ((m = p.match(/^\/api\/events\/(\w+)$/)) && req.method === "PATCH") {
      const b = await readBody();
      log.actions.push({ method: "PATCH", path: p, body: b });
      const e = events.find((x) => x.id === m[1]);
      if (!e) return send(404, { error: "No such event" });
      Object.assign(e, b);
      emit("events");
      return send(200, e);
    }
    // the renderer's service worker (the SDK's host serves <dist>/sw.js there)
    if (staticDir && p === "/__ow/sw.js") { res.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-cache" }); return res.end(readFileSync(join(staticDir, "sw.js"))); }
    if (staticDir) {
      let f = join(staticDir, normalize(p === "/" ? "/index.html" : p).replace(/^(\.\.[/\\])+/, ""));
      if (!existsSync(f) || statSync(f).isDirectory()) f = join(staticDir, "index.html");
      res.writeHead(200, { "Content-Type": TYPES[extname(f)] ?? "application/octet-stream" });
      return res.end(readFileSync(f));
    }
    send(404, { error: "not found" });
  });
  return new Promise((resolve) => server.listen(port, "127.0.0.1", () => resolve({ server, port: server.address().port, log, close: () => { sse.forEach((r) => r.end()); server.closeAllConnections?.(); server.close(); } })));
}
