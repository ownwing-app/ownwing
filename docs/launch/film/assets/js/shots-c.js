// OwnWing launch film, act 3: install (S10), the headline, an app from one sentence (S11: Fit, meals and gym), the
// Rust engine and the agent over MCP (S12), the end card (S13). Every hit keyed to a spoken word (E.W).
(function () {
  const { kf, u, tf, $, $$, lerp, clamp } = E;
  const W = E.W, CUT = E.CUT, LS = E.LS, LE = E.LE, sp = E.spr;
  const caret = (el, f, done) => { if (el) el.style.opacity = !done || (f % 30) < 15 ? "1" : "0"; };
  const rows = (ids, f, times, fOut = 1e9) => ids.forEach((id, i) => { const p = sp(f, times[i] - 4); tf($(id), { y: lerp(18, 0, p), o: clamp(p * 3) * (1 - u(f, fOut, fOut + 6, "lin")) }); });
  const typer = (key, text, f0, f1, seed) => E[key] || (E[key] = E.typeTimes(text, f0, f1, { seed }));

  // ================= S10 · install: one command, then the coding agent's /ownwing init =================
  const CMD = "npx ownwing install", INIT = "/ownwing init";
  E.shot("S10", CUT("m15"), CUT("m16"), (lf, f) => {
    const c0 = CUT("m15"), c1 = CUT("m16"), tCmd = W("m15", "command"), tAg = W("m15", "agent");
    const ct = typer("_cmdT", CMD, tCmd, W("m15", "install", 1, 1) + 4, 7), it = typer("_initT", INIT, tAg + 2, tAg + 22, 9);
    E.typeInto($("#s9-txt"), CMD, ct, f); caret($("#s9-caret"), f, E.typed(ct, f) >= CMD.length);
    const pIn = u(f, c0 - 4, c0 + 14, "eo"), fl = u(f, tAg - 10, tAg + 4, "p3io");
    tf($("#s9-cmd"), { x: lerp(0, -330, fl), y: lerp(-40, -150, fl), s: lerp(0.25, 1, pIn) * lerp(1, 0.4, fl), o: 1 - u(f, tAg - 2, tAg + 6, "lin") });
    E.kin("#s9-lead", f, 1e9, 1e9);
    const ex = u(f, c1 - 14, c1, "ei"), pt = u(f, tAg - 6, tAg + 10, "eo");
    tf($("#s9-t"), { y: lerp(40, 0, pt) - ex * 900, s: lerp(0.7, 1, pt), o: clamp(pt * 2), b: ex * 6 });
    E.typeInto($("#s9-p"), INIT, it, f); caret($("#s9-pc"), f, E.typed(it, f) >= INIT.length);
    const tq = W("m15", "questions");
    rows(["#s9-r0", "#s9-r1", "#s9-r2", "#s9-r3"], f, [tq - 4, tq + 6, tq + 16, W("m15", "rest")]);
    E.chipRow(["#s9c0", "#s9c1", "#s9c2"], f, [W("m15", "laptop"), W("m15", "server"), W("m15", "nas")], 300, c1 - 14, 24);
  });

  // ================= S11 · the headline: one sentence becomes an app on every device =================
  const ASK = "An app that plans my meals and tracks my gym workouts.";
  E.shot("S11", CUT("m16"), CUT("m19"), (lf, f) => {
    const c1 = CUT("m19"), tDes = W("m16", "describe"), q0 = LS("q05"), q1 = LE("q05");
    E.kin("#x-bp", f, CUT("m16") + 2, W("m16", "need") - 8, { y: 0, st: 1.6 });
    E.kin("#x-h0", f, W("m16", "need") - 2, tDes - 16, { y: -90, st: 2 });
    E.kin("#x-h1", f, W("m16", "that") - 2, tDes - 14, { y: 80, st: 2 });
    E.kin("#x-h2", f, tDes + 2, 1e9, { y: 0, st: 4, grow: 1.05 });
    const fl = u(f, q0 - 14, q0 + 2, "p3io");                                       // « Describe it. » FLIPs into the prompt
    if (f >= q0 - 14) tf($("#x-h2"), { x: lerp(0, -360, fl), y: lerp(0, -140, fl), s: lerp(1.05, 0.14, fl), o: 1 - u(f, q0 - 6, q0 + 2, "lin") });
    // the terminal: she says the sentence as it is typed; the agent's rows tick on « builds »
    const tB = W("m17", "builds"), tWeb = W("m17", "web"), tIp = W("m17", "iphone"), tAn = W("m17", "android");
    const at = typer("_askT", ASK, q0, q1, 11);
    const pt = u(f, q0 - 10, q0 + 6, "eo"), col = u(f, tWeb - 10, tWeb + 2, "ei");
    tf($("#x-t"), { y: 20, s: lerp(0.75, 1, pt) * lerp(1, 0.12, col), r: col * -8, o: clamp(pt * 2) * (1 - u(f, tWeb - 2, tWeb + 2, "lin")), b: col * 6 });
    E.typeInto($("#x-p"), ASK, at, f); caret($("#x-pc"), f, E.typed(at, f) >= ASK.length);
    rows(["#x-r0", "#x-r1", "#x-r2", "#x-r3"], f, [tB - 6, tB + 4, tB + 12, W("m17", "app") + 6]);
    // the terminal folds into Fit's tile; the web app grows out of it, the phones rise on their words
    const tb = sp(f, tWeb - 4, "ui"), tfly = u(f, tWeb + 2, tWeb + 14, "p3io");
    tf($("#x-tile"), { x: lerp(0, -250, tfly), y: lerp(0, 0, tfly), s: lerp(0.3, 1, tb) * lerp(1, 0.4, tfly), r: lerp(-30, 0, tb), o: f < tWeb - 4 ? 0 : 1 - u(f, tWeb + 10, tWeb + 16, "lin") });
    const tOne = W("m18", "one"), out = tOne - 16;
    E.enter("#x-web", f, tWeb + 8, [-250, 70, 0.8], { from: [0, 0, 0.15], out, outDur: 14, to: [0, 900] });
    E.enter("#x-ip", f, tIp, [440, 80, 0.82], { from: [0, 900, 1], r: 6, out: out + 2, outDur: 14, to: [0, 900] });
    E.enter("#x-an", f, tAn, [770, 100, 0.78], { from: [0, 900, 1], r: -6, out: out + 4, outDur: 14, to: [0, 900] });
    E.chipRow(["#x-c0", "#x-c1", "#x-c2", "#x-c3"], f, [tWeb, tIp, tAn, W("m17", "signed")], -400, out);
    // m18: meals and macros fill, the workout ticks set by set, the chart draws itself
    const tMe = W("m18", "meals"), tMa = W("m18", "macros"), tWo = W("m18", "workout"), tCh = W("m18", "charts");
    ["#x-web", "#x-ip", "#x-an"].forEach((h) => {
      const host = $(h); if (!host) return;
      host.querySelectorAll(".o-meal").forEach((r, i) => { const p = sp(f, tMe + i * 3 - 4); tf(r, { y: lerp(14, 0, p), o: clamp(p * 3) }); });
      host.querySelectorAll(".o-kcal, .o-kc").forEach((r) => { const p = sp(f, W("m18", "calories") - 4); tf(r, { o: clamp(p * 3), s: lerp(0.9, 1, p) }); });
      host.querySelectorAll(".fit-kc").forEach((r) => E.setText(r, Math.round(1940 * u(f, W("m18", "calories") - 2, W("m18", "calories") + 24, "p3o")).toLocaleString("en-US")));
      host.querySelectorAll(".fit-bar").forEach((b, i) => { b.style.transform = `scaleX(${u(f, tMa - 4 + i * 4, tMa + 16 + i * 4, "p3io").toFixed(3)})`; });
      host.querySelectorAll(".o-set").forEach((r, i) => { const p = sp(f, tWo + i * 3 - 4); tf(r, { y: lerp(14, 0, p), o: clamp(p * 3) }); const ck = r.querySelector(".o-ck"); if (ck) ck.classList.toggle("on", f >= W("m18", "reps") + i * 5); });
      host.querySelectorAll(".fit-line").forEach((l) => l.setAttribute("stroke-dashoffset", (1 - u(f, tCh - 4, tCh + 30, "p3io")).toFixed(4)));
      host.querySelectorAll(".fit-dot").forEach((d, i) => { d.style.opacity = String(clamp((f - tCh - 4 - i * 3.7) / 4)); });
      host.querySelectorAll(".o-card").forEach((c, i) => { const p = sp(f, tWeb + 8 + i * 3, "ui"); tf(c, { y: lerp(30, 0, p), o: clamp(p * 3) }); });
    });
    // the close: « One sentence. / A new app, everywhere. » and the SDK line
    E.kin("#x-e0", f, tOne - 2, c1 - 10, { y: -120, st: 3 });
    E.kin("#x-e1", f, W("m18", "runs") - 2, c1 - 10, { y: 30, st: 3 });
    const tN = W("m18", "nothing"); E.kin("#x-e2", f, tN - 2, c1 - 10, { y: 190 });
    const e2 = $("#x-e2 .ci"); if (e2) e2.style.opacity = String(u(f, tN - 6, tN + 8, "eo") * (1 - u(f, c1 - 10, c1, "ei")));
  });

  // ================= S12 · Rust underneath; the agent works in the apps over MCP =================
  const MCP = "Put dinner at Grandma’s on Saturday at 6 on the family calendar.";
  E.shot("S12", CUT("m19"), CUT("m21"), (lf, f) => {
    const c1 = CUT("m21"), t0 = LS("m20"), up = u(f, t0 - 12, t0 + 2, "ei");
    E.kin("#r-k", f, CUT("m19") + 4, t0 - 12, { y: -200, st: 3 });
    const tR = W("m19", "rust"), sK = [[tR - 8, -1700, "eo"], [tR + 8, 0, "lin"], [t0 - 12, 20]];
    tf($("#r-s"), { x: kf(f, sK), y: 250 - up * 900, b: E.blurFor(E.vel(sK, f)) + up * 4 });
    const tQ = W("m19", "quick");
    for (let i = 0; i < 7; i++) { const p = sp(f, tQ + i * 3 - 6, "ui"); tf($(`#r-m${i}`), { x: (i - 3) * 150, y: lerp(175, 128, p) - up * 900, s: lerp(0.3, 1, p), r: lerp((i - 3) * 8, 0, p), o: clamp(p * 4) }); }
    // the agent: the request types itself as it is said, the tool call ticks, the event lands in the calendar
    const tAsk = W("m20", "ask"), tDone = W("m20", "done");
    const mt = typer("_mcpT", MCP, tAsk, W("m20", "saturday", 1, 1) + 8, 2026);
    const pt = u(f, t0 - 8, t0 + 10, "eo"), sh = u(f, tDone - 6, tDone + 8, "p3io"), ex = u(f, c1 - 14, c1, "ei");
    tf($("#m-t"), { x: lerp(0, -420, sh) * (1 - ex), y: lerp(900, 60, pt) * (1 - ex), s: lerp(1, 0.72, sh) * lerp(1, 0.1, ex), o: 1 - ex, b: ex * 6 });
    E.typeInto($("#m-p"), MCP, mt, f); caret($("#m-pc"), f, E.typed(mt, f) >= MCP.length);
    rows(["#m-r0", "#m-r2"], f, [W("m20", "saturday", 1, 1) + 10, tDone]);
    const c = sp(f, tDone - 2, "ui");
    tf($("#m-c1"), { x: lerp(1000, 500, c) * (1 - ex), y: 30 * (1 - ex), r: lerp(6, 0, c), s: 1 - ex * 0.9, o: clamp(c * 3) * (1 - ex) });
    const ev = $("#m-ev"); if (ev) { const p = sp(f, tDone + 8, "ui"); tf(ev, { y: lerp(-40, 0, p), s: lerp(0.9, 1, p), o: clamp(p * 3) }); }
    E.kin("#m-k", f, W("m20", "agent") - 2, c1 - 14, { y: -420, st: 2.5, grow: 1.02 });
    const pill = $("#m-t .th em"); if (pill) { const t = W("m20", "m-c-p"); tf(pill, { s: kf(f, [[t - 4, 1, "eo"], [t + 4, 1.25, "p3io"], [t + 18, 1]]) }); }
  });

  // ================= S13 · end card (still for the last seconds) =================
  E.shot("S13", CUT("m21"), E.FPS * window.PLAN.total, (lf, f) => {
    const tO = W("m21", "ownwing"), tY = W("m21", "your");
    // the logo assembles big and centred, beats on « OwnWing », then settles into the end card
    const lo = sp(f, CUT("m21") - 2, "ui"), pm = u(f, tO + 18, tO + 38, "p3io");
    tf($("#e-logo"), { y: lerp(0, -200, pm), s: lerp(0.85, 1, lo) * lerp(1.7, 1, pm), o: clamp(lo * 4) });
    E.wing("lg", f, CUT("m21") - 2, tO, 0.55);
    $$(".lg-l").forEach((l, i) => { const p = sp(f, tO + 2 + i * 1.6, "ui"); tf(l, { y: lerp(140, 0, p), o: clamp(p * 3) }); });
    const tL = Math.max(tY, tO + 40), pl = u(f, tL - 4, tL + 12, "eo"); tf($("#e-lead"), { y: lerp(110, 40, pl), o: clamp(pl * 2) });
    const t2 = Math.max(LE("m21"), tO + 46), pc = u(f, t2 - 4, t2 + 12, "p3io"); tf($("#e-cmd"), { x: lerp(0, -175, pc), y: 175, o: clamp(pc * 3) });
    const pb = sp(f, t2 + 4, "ui"); tf($("#e-btn"), { x: lerp(-60, 235, pb), y: 175, o: clamp(pb * 3) });
    const pf = u(f, t2 + 10, t2 + 26, "eo"); tf($("#e-lic"), { y: lerp(330, 290, pf), o: clamp(pf * 2) });
  });
})();
