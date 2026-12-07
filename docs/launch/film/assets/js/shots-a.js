// OwnWing launch film, act 1: shared helpers, the problems (S1), the turn (S2), the apps (S3).
// Frames at 30 fps (rendered at 60). Narration drives the picture: every hit is keyed to a spoken word (E.W(line, word),
// absolute times in assets/js/plan.js) and every cut sits on the 120 BPM grid (f = 15k + 3, beat 0 at 0.156 s) just
// before the line that opens the next shot (E.CUT). The shot list and every boundary: DIRECTION.md.
(function () {
  const { kf, u, tf, $, $$, lerp, clamp } = E;
  const V = window.PLAN.vo;
  const LS = (E.LS = (l) => (V[l] ? V[l].at * E.FPS : 0)), LE = (E.LE = (l) => (V[l] ? V[l].end * E.FPS : 0));
  const CUT = (E.CUT = (l) => 3 + 15 * Math.floor((LS(l) - 7) / 15));        // the grid frame just before a line
  // a word's frame (nth occurrence; edge 1 = its end); a missing anchor falls back to the line's start (logged once)
  E.W = (l, w, nth = 1, edge = 0) => { try { return E.wf(l, w, nth, edge); } catch (e) { (E._miss = E._miss || {})[l + ":" + w] || (E._miss[l + ":" + w] = 1, console.warn("anchor", l, w)); return LS(l); } };
  const W = E.W;
  const sp = (E.spr = (f, f0, name = "snappy") => E.sp(f, f0, name));
  // reveal every .rv inside a host in DOM order from frame t (gap frames apart), on the snappy spring
  E.rv = (host, f, t, gap = 2, dy = 18, out = 1e9) => {
    const el = typeof host === "string" ? $(host) : host; if (!el) return;
    const items = el._rv || (el._rv = [...el.querySelectorAll(".rv")]);
    items.forEach((it, i) => { const p = sp(f, t + i * gap - 4); const q = u(f, out + i * 0.6, out + i * 0.6 + 8, "ei"); tf(it, { y: lerp(dy, 0, p) - q * 20, s: lerp(0.94, 1, p), o: clamp(p * 3) * (1 - q) }); });
  };
  // a host that springs in from (dx, dy, s0) at t, holds (breathing) and leaves accelerating from out
  E.enter = (sel, f, t, pos, o = {}) => {
    const el = $(sel); if (!el) return;
    const p = sp(f, t - 4, o.spring || "ui"), q = u(f, o.out ?? 1e9, (o.out ?? 1e9) + (o.outDur ?? 12), "ei");
    const br = kf(f, [[t, 0, "lin"], [t + 600, 1]]);
    const [x, y, s] = pos, [dx, dy, ds] = o.from || [0, 120, 0.85], [ox, oy] = o.to || [0, -120];
    if (f < t - 6 || q >= 1) { el.style.opacity = "0"; return; }
    tf(el, { x: x + dx * (1 - p) + ox * q, y: y + dy * (1 - p) + oy * q - br * 6, s: s * lerp(ds, 1, p) * (1 + br * 0.02), r: (o.r || 0) * (1 - p), o: clamp(p * 3) * (1 - q), b: q * 6 });
  };
  // a pop on the snappy spring (critically damped: no overshoot), arriving at frame t
  E.pop = (el, f, t, base = {}, out = 0) => {
    if (!el) return;
    const p = sp(f, t - 5);
    tf(el, { ...base, s: (base.s ?? 1) * lerp(0.6, 1, p), y: (base.y || 0) + lerp(24, 0, p) - out * 40, o: clamp(p * 3) * (1 - out), b: out * 6 });
  };
  E.hide = (el) => { if (el) el.style.opacity = "0"; };
  E.setText = (el, txt) => { if (el && el.textContent !== txt) el.textContent = txt; };
  E.typeInto = (el, text, times, f) => E.setText(el, text.slice(0, E.typed(times, f)));

  // ---- kinetic type: .kt lines are split into masked words once, at boot (deterministic DOM, no timing) ----
  const split = (el) => {
    if (el.dataset.split) return;
    el.dataset.split = "1";
    const out = [];
    const word = (txt, acc) => { const m = document.createElement("span"); m.className = "mask"; const w = document.createElement("span"); w.className = "wd" + (acc ? " acc" : ""); w.textContent = txt; m.appendChild(w); out.push(m); };
    const gap = () => { const s = document.createElement("span"); s.className = "sp"; out.push(s); };
    const walk = (node, acc) => {
      for (const n of [...node.childNodes]) {
        if (n.nodeType === 3) n.textContent.split(/(\s+)/).forEach((tok) => { if (!tok) return; if (/^\s+$/.test(tok)) gap(); else word(tok, acc); });
        else if (n.tagName === "EM") walk(n, true);
        else { const m = document.createElement("span"); m.className = "mask"; const w = document.createElement("span"); w.className = "wd"; w.appendChild(n); m.appendChild(w); out.push(m); }
      }
    };
    walk(el, false);
    el.textContent = "";
    out.forEach((n) => el.appendChild(n));
  };
  E.boot = () => { $$(".kt").forEach(split); };

  // words rise out of their masks from fIn (each `st` frames apart) and leave upwards from fOut (ei, with a blur)
  E.kin = (sel, f, fIn, fOut = 1e9, o = {}) => {
    const cc = typeof sel === "string" ? $(sel) : sel;
    if (!cc) return;
    const line = cc.querySelector(".kt") || cc;
    const ws = line._w || (line._w = [...line.querySelectorAll(".wd")]);
    const fs = line._fs || (line._fs = parseFloat(getComputedStyle(line).fontSize) || 100);
    const st = o.st ?? 2.5, dur = o.dur ?? 13, sto = o.sto ?? 1.2, durO = o.durO ?? 9;
    const n = ws.length;
    if (f < fIn - 1 || f > fOut + durO + sto * n + 1) { cc.style.opacity = "0"; return; }
    cc.style.opacity = "1";
    ws.forEach((w, i) => {
      const pi = u(f, fIn + i * st - dur * 0.35, fIn + i * st + dur * 0.65, "eo");
      const po = u(f, fOut + i * sto, fOut + i * sto + durO, "ei");
      const y = lerp(fs * 1.2, 0, pi) - po * fs * 1.2;
      tf(w, { y, r: lerp(o.r ?? 7, 0, pi), b: po * 4 });
    });
    // the line itself breathes while it holds (never still)
    const life = kf(f, [[fIn, 0, "lin"], [Math.min(fOut, fIn + 300), 1]]);
    tf(cc, { x: o.x || 0, y: (o.y || 0) - life * (o.drift ?? 6), s: (o.s ?? 1) * lerp(1, o.grow ?? 1.035, life) });
  };

  // ---- a row of chips laid out by their measured widths (measured once), popping on their frames ----
  E.chipRow = (ids, f, times, y, fOut = 1e9, gap = 18, xc = 0) => {
    const els = ids.map((id) => $(id));
    const key = ids.join();
    E._rows = E._rows || {};
    if (!E._rows[key]) {
      const ws = els.map((el) => el.firstElementChild.offsetWidth || 200);
      const tot = ws.reduce((a, b) => a + b, 0) + gap * (ws.length - 1);
      let x = -tot / 2; E._rows[key] = ws.map((w) => { const c = x + w / 2; x += w + gap; return c; });
    }
    const xs = E._rows[key];
    els.forEach((el, i) => {
      if (f < times[i] - 6) { E.hide(el); return; }
      E.pop(el, f, times[i], { x: xc + xs[i], y }, u(f, fOut + i * 1.5, fOut + i * 1.5 + 9, "ei"));
    });
  };


  // ---- OwnWing's mark comes alive (inline SVG from docs/brand/'s own paths: tools/marks_inline.py) ----
  // the tile grows, the cloud's outline traces itself and fills, the three feathers unfold one by one from the root
  // (rotated 75 degrees down and small, then open), then the wing beats once on the keyed word (lift and settle,
  // critically damped) while light runs across the feathers
  E.wing = (px, f, t0, tBeat, k = 1) => {                      // k < 1: the same assembly, faster
    const q = (s) => $(`#${px}-${s}`);
    const tile = q("tile"); if (tile) { const p = sp(f, t0 - 4, "ui"); tile.setAttribute("transform", `translate(60 60) scale(${lerp(0.55, 1, p).toFixed(4)}) translate(-60 -60)`); tile.setAttribute("opacity", clamp(p * 3).toFixed(3)); }
    const line = q("line"); if (line) { line.setAttribute("stroke-dashoffset", (1 - u(f, t0, t0 + 16 * k, "p3io")).toFixed(4)); line.setAttribute("opacity", (1 - u(f, t0 + 14 * k, t0 + 22 * k, "lin")).toFixed(3)); }
    const cl = q("cloud"); if (cl) cl.setAttribute("opacity", u(f, t0 + 9 * k, t0 + 18 * k, "eo").toFixed(3));
    const beat = kf(f, [[tBeat - 7, 0, "eo"], [tBeat + 2, 1, "p3io"], [tBeat + 24, 0]]);
    [3, 2, 1].forEach((k, i) => {
      const g = q("f" + k); if (!g) return;
      const p = sp(f, t0 + (12 + i * 5) * k, k < 1 ? "snappy" : "ui");
      const a = lerp(75, 0, p) - beat * (9 + i * 5), sc = lerp(0.25, 1, p) * (1 + beat * 0.04);
      g.setAttribute("transform", `rotate(${a.toFixed(3)} 683 686) translate(683 686) scale(${sc.toFixed(4)}) translate(-683 -686)`);
      g.setAttribute("opacity", clamp(p * 3).toFixed(3));
      const light = kf(f, [[tBeat - 4 + i * 2, 0, "eo"], [tBeat + 3 + i * 2, 1, "p2io"], [tBeat + 18 + i * 2, 0]]);
      g.querySelectorAll(`.${px}-hl`).forEach((h) => h.setAttribute("opacity", (0.5 * light).toFixed(3)));
    });
  };

  // ---- the ten login tiles (S1 → S2) ----
  const LG = () => E._lg || (E._lg = [...$$("#lg .lg")]);
  const lgPos = (i) => [((i % 5) - 2) * 134, 190 + (Math.floor(i / 5) - 0.5) * 134];

  // the turn starts on the first grid frame after the complaints end, so the mark has a full second to assemble
  // before the narrator's « Meet OwnWing » (which mix lands on a beat: audio/beat_anchor.py)
  const T2 = (E.T2 = () => 3 + 15 * Math.ceil((LE("q04") - 3) / 15));

  // ================= S1 · the problems: the second voice's complaints, the narrator's answers =================
  // each kinetic line enters on its word and leaves 8 frames before the next one enters
  const seq = () => E._seq || (E._seq = [
    ["#q1", W("q01", "storage") - 3, -110], ["#h0", W("m01", "your") - 3, 0], ["#h1", W("m01", "their") - 3, 0], ["#q2", W("q02", "one") - 3, -110],
    ["#q3", W("q03", "their") - 3, -110], ["#q4", W("m02", "leaving") - 3, 0], ["#q5", W("m02", "half") - 3, -110], ["#q6", W("q04", "every") - 3, -110]]);
  E.shot("S1", 0, T2(), (lf, f) => {
    const S = seq();
    S.forEach(([sel, t, y], i) => E.kin(sel, f, t, i < S.length - 1 ? S[i + 1][1] - 8 : T2() - 10, { y, st: 2.2, s: sel === "#h1" ? 1.15 : 1, grow: sel === "#h1" ? 1.08 : 1.035 }));
    const outOf = (i) => (i < S.length - 1 ? S[i + 1][1] - 8 : 1e9);
    // storage full: the bar fills to 15 of 15 GB as she says it
    {
      const t0 = S[0][1], f1 = outOf(0), pin = u(f, t0, t0 + 12, "eo"), pout = u(f, f1, f1 + 9, "ei");
      tf($("#q1p"), { y: lerp(230, 190, pin) - pout * 60, o: clamp(pin * 2) * (1 - pout), b: pout * 6 });
      const fill = u(f, t0 + 4, W("q01", "full", 1, 1) + 6, "p2io");
      $("#q1f").style.width = (fill * 800).toFixed(1) + "px";
      E.setText($("#q1n"), String(Math.round(15 * fill)));
    }
    // one flag: five photo tiles land, « Account disabled » pops on « account », they fall on « gone »
    {
      const t0 = S[3][1], f1 = outOf(3), gone = W("q02", "gone");
      const pout = u(f, f1, f1 + 9, "ei");
      tf($("#q2p"), { y: 200 - pout * 60, o: 1 - pout, b: pout * 6 });
      for (let i = 0; i < 5; i++) {
        const pin = sp(f, t0 + i * 2 - 4, "ui"), fall = u(f, gone + i * 2.5, gone + 14 + i * 2.5, "ei");
        tf($(`#q2t${i}`), { x: (i - 2) * 160 - 65, y: lerp(60, 0, pin) + fall * 260 - 65, r: fall * (i - 2) * 9, o: clamp(pin * 3) * (1 - fall) });
      }
      const pc = sp(f, W("q02", "account") - 4);
      tf($("#q2c"), { y: 0, s: lerp(0.6, 1, pc), o: clamp(pc * 3) });
    }
    // their AI reads my documents: a document and a sweeping scan line
    {
      const t0 = S[4][1], f1 = outOf(4), pin = sp(f, t0 - 2, "ui"), pout = u(f, f1, f1 + 9, "ei");
      tf($("#q3p"), { y: lerp(330, 250, pin) - pout * 60, r: lerp(-6, -2, pin), o: clamp(pin * 3) * (1 - pout), b: pout * 6 });
      const s = 0.5 - 0.5 * Math.cos(Math.max(0, f - t0 - 6) * 0.17);
      $("#q3s").style.top = (16 + 344 * s).toFixed(1) + "px";
      $("#q3s").style.opacity = String(clamp((f - t0 - 6) / 4));
    }
    // hard to leave: the blue words tug right and are pulled back
    {
      const t = W("m02", "hard"), acc = $("#q4").querySelectorAll(".acc");
      const tug = kf(f, [[t, 0, "eo"], [t + 8, 34, "p3io"], [t + 20, 0]]);
      acc.forEach((w, i) => { w.parentNode.style.transform = `translateX(${(tug * (1 + i * 0.3)).toFixed(2)}px)`; });
    }
    // half the family on another phone: two of four avatars turn to dashed outlines on « different »
    {
      const t0 = S[6][1], f1 = outOf(6), t = W("m02", "different");
      const pout = u(f, f1, f1 + 9, "ei");
      tf($("#q5p"), { y: 210 - pout * 60, o: (f < t0 - 6 ? 0 : 1) * (1 - pout), b: pout * 6 });
      $$("#q5p > .cc").forEach((c, i) => { const p = sp(f, t0 + i * 2.5 - 4, "ui"); tf(c.firstElementChild, { y: lerp(50, 0, p), s: lerp(0.5, 1, p) * (i >= 2 ? lerp(1, 0.86, sp(f, t + (i - 2) * 3)) : 1), o: clamp(p * 3) }); });
      $("#q5a2 .ava").classList.toggle("out", f >= t);
      $("#q5a3 .ava").classList.toggle("out", f >= t + 3);
    }
  });

  // the ten logins pop under « Ten apps, ten logins », then fly into one point where OwnWing's tile is born (S2)
  E.resets.push((f) => {
    const els = LG(), f0 = W("q04", "logins") - 4, TURN = T2() + 6;
    if (f < f0 - 8 || f > TURN + 2) { els.forEach((e) => (e.style.opacity = "0")); return; }
    els.forEach((e, i) => {
      const [gx, gy] = lgPos(i);
      const pin = sp(f, f0 + i * 1.3 - 4, "ui");
      const m = u(f, T2() - 8 + (i % 5), TURN, "ei"), k = 1 - m;
      tf(e, { x: gx * k, y: lerp(gy + 40, gy, pin) * k, r: m * (i % 2 ? 30 : -30), s: lerp(0.5, 1, pin) * lerp(1, 0.35, m), o: clamp(pin * 3) * (m > 0.97 ? 0 : 1), b: m * 5 });
    });
  });

  // ================= S2 · the turn: « Meet OwnWing » =================
  E.shot("S2", T2(), CUT("m04"), (lf, f) => {
    const c0 = T2(), c1 = CUT("m04"), tile = $("#s2-tile");
    const pBorn = sp(f, c0 + 3, "ui"), tOw = W("m03", "ownwing"), pL = u(f, tOw + 10, tOw + 28, "p3io");
    const ex = u(f, c1 - 14, c1, "ei"), breathe = kf(f, [[c0 + 6, 1, "lin"], [c1 - 14, 1.04]]);
    // the mark is the hero first (1.6×, centred) while it assembles and beats, then makes room for the wordmark
    tf(tile, { x: lerp(0, -440, pL) * (1 - ex), y: lerp(0, -40, pL) * (1 - ex), s: lerp(0.6, 1, pBorn) * lerp(1.6, 1, pL) * breathe * lerp(1, 170 / 240, ex), o: f < c0 + 2 ? 0 : 1 });
    E.wing("mk", f, c0 + 4, tOw);
    E.kin("#s2-word", f, tOw + 24, c1 - 14, { x: 190, y: -40, st: 0, dur: 16, r: 4 });
    const tYo = Math.max(W("m03", "your"), tOw + 30);
    E.kin("#s2-lead", f, tYo - 2, c1 - 14, { x: 190, y: 120, st: 2, grow: 1.02 });
    const sl = $("#s2-lead .ci"); if (sl) sl.style.opacity = String(u(f, tYo - 6, tYo + 8, "eo"));
  });

  // ================= S3 · six apps, named one by one =================
  const rowX = (i) => (i - 2.5) * 250;
  E.shot("S3", CUT("m04"), CUT("m05"), (lf, f) => {
    const c1 = CUT("m05"), ex = u(f, c1 - 14, c1, "ei");
    E.kin("#s3-t", f, W("m04", "six") - 2, c1 - 28, { y: -300, st: 2.5 });
    const said = ["photos", "files", "calendar", "reminders", "contacts", "notes"];
    for (let i = 0; i < 6; i++) {
      const t = W("m04", said[i]), p = sp(f, t - 6, "ui"), el = $(`#s3m${i}`);
      if (i === 0) {
        const fl = u(f, c1 - 16, c1, "p3io");
        tf(el, { x: lerp(lerp(0, rowX(i), p), E.hdrMarkX ? E.hdrMarkX() : -110, fl), y: lerp(lerp(0, 40, p), -430, fl), s: lerp(lerp(0.3, 1, p), 76 / 170, fl), o: clamp(p * 4) });
        el.querySelector(".nm").style.opacity = String(1 - fl);
      } else tf(el, { x: lerp(0, rowX(i), p), y: lerp(0, 40, p) + ex * 360, s: lerp(0.3, 1, p), r: ex * (i - 2.5) * 6, o: clamp(p * 4) * (1 - ex), b: ex * 6 });
    }
    const ty = W("m04", "builds"), py = sp(f, ty - 6, "ui");        // « your coding agent builds the custom apps »: the agent builds the rest
    tf($("#s3-y"), { y: lerp(380, 330, py) + ex * 200, s: lerp(0.85, 1, py), o: clamp(py * 3) * (1 - ex), b: ex * 6 });
    const t0 = W("m04", "photos"), pk = u(f, t0 - 6, t0 + 10, "ei");
    tf($("#s3-tile"), { s: lerp(1, 0.2, pk), r: pk * 40, o: 1 - pk });
  });
})();
