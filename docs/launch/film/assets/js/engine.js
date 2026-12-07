// product-motion stage engine: one page drawn by E.render(t), a pure function of time.
//
// Usage (in the project's index.html <head>, in this order):
//   <script src="https://cdn.jsdelivr.net/npm/gsap@3.14.2/dist/gsap.min.js"></script>
//   <script src="assets/js/film.config.js"></script>   window.FILM = { fps, seed, motif: [hex…], stage: "stage" }
//   <script src="assets/js/plan.js"></script>          window.PLAN = { total, vo: { id: { at, end, words: [[w, a, b]…] } } }
//   <script src="assets/js/engine.js"></script>        this file
//   <script src="assets/js/icons.js"></script>         optional: self-drawing line icons
//   <script src="assets/js/shots.js"></script>         your shots: E.shot(id, f0, f1, render, shared)
// and in compositions/stage.html one paused GSAP timeline with ONE linear proxy tween whose onUpdate calls E.render(t)
// (see templates/project/compositions/stage.html).
//
// Rules this engine enforces (product-motion references/render.md):
// - Frames are numbered at E.FPS (30) but every value is continuous in t, so a 60 fps master gets real in-betweens.
//   Keyframe tables + eases + analytic springs; no Math.floor on motion; seeded hashes only (E.hash / E.rng).
// - Shots outside [f0 − 2, f1 + 2] are display:none (lean DOM = fast BeginFrame capture).
// - The OWNER of a frame is the last shot whose [f0, f1) contains it; only the owner poses the shared actors
//   (motif squares, chapter tag, chapter word, cursor), so actors cross shot boundaries without double-posing.
// - Blur follows velocity: E.blurFor(v) is 0 below 12 px/frame and capped at 8 px.
(function () {
  const CFG = window.FILM || {};
  const E = (window.E = window.E || {});
  E.FPS = CFG.fps || 30;
  E.SEED = CFG.seed ?? 2026;
  E.STAGE = CFG.stage || "stage";
  E.W = CFG.width || 1920; E.H = CFG.height || 1080; E.CX = E.W / 2; E.CY = E.H / 2;
  E.MOTIF = CFG.motif || ["#ED1C24", "#F15A22", "#25B34B", "#00BDF2"];
  E.BLUR = Object.assign({ min: 12, k: 0.3, max: 8 }, CFG.blur || {});

  // ---------------- eases ----------------
  const pw = (p) => ({ i: (t) => t ** p, o: (t) => 1 - (1 - t) ** p, io: (t) => (t < 0.5 ? 2 ** (p - 1) * t ** p : 1 - (-2 * t + 2) ** p / 2) });
  const P2 = pw(2), P3 = pw(3), P4 = pw(4);
  E.ease = {
    lin: (t) => t, p2i: P2.i, p2o: P2.o, p2io: P2.io, p3i: P3.i, p3o: P3.o, p3io: P3.io, p4i: P4.i, p4o: P4.o,
    ei: (t) => (t <= 0 ? 0 : 2 ** (10 * t - 10)),                                   // exponential in: leaving, accelerating
    eio: (t) => (t <= 0 ? 0 : t >= 1 ? 1 : t < 0.5 ? 2 ** (20 * t - 10) / 2 : (2 - 2 ** (-20 * t + 10)) / 2),
    sio: (t) => -(Math.cos(Math.PI * t) - 1) / 2,
  };

  // ---------------- Apple springs (damping ratio + response in seconds; pure functions of time) ----------------
  // 1.0 = critically damped (no overshoot, the default);
  // momentum (0.8) only after a move that carried speed (a flick, a slide that arrives fast).
  E.SPRINGS = Object.assign({ ui: { damping: 1, response: 0.32 }, snappy: { damping: 1, response: 0.22 },
    sheet: { damping: 1, response: 0.4 }, momentum: { damping: 0.8, response: 0.4 } }, CFG.springs || {});
  E.springAt = ({ damping, response }, t) => {
    const w0 = (2 * Math.PI) / response;
    if (damping >= 1) return 1 - (1 + w0 * t) * Math.exp(-w0 * t);
    const wd = w0 * Math.sqrt(1 - damping * damping);
    return 1 - Math.exp(-damping * w0 * t) * (Math.cos(wd * t) + ((damping * w0) / wd) * Math.sin(wd * t));
  };
  // launched with velocity v (s⁻¹, normalised by the distance to travel): the velocity hand-off between moves
  E.springV = ({ damping, response }, v, t) => {
    const w = (2 * Math.PI) / response;
    if (damping >= 1) return 1 - Math.exp(-w * t) * (1 + (w - v) * t);
    const wd = w * Math.sqrt(1 - damping * damping);
    return 1 - Math.exp(-damping * w * t) * (Math.cos(wd * t) + ((damping * w - v) / wd) * Math.sin(wd * t));
  };
  // seconds until the spring stays within 0.1 % of its target
  E.settle = (sp, v = 0) => { let last = 0; for (let t = 0; t < 3; t += 1 / 240) if (Math.abs(1 - E.springV(sp, v, t)) > 0.001) last = t; return last + 1 / 240; };
  // each spring is also an ease for keyframe segments (its own curve, settling on the segment's last frame)
  for (const [k, sp] of Object.entries(E.SPRINGS)) { const T = E.settle(sp); E.ease[k] = (t) => (t <= 0 ? 0 : t >= 1 ? 1 : E.springAt(sp, t * T)); }
  // "eo": every shot ENTERS ALREADY MOVING. The ui spring launched at its natural speed (v = ω) is 1 − e^(−ωt); as a
  // segment ease it is 1 − e^(−6.93·u): over N frames it covers 1 − e^(−6.93/N) of the remaining distance per frame
  // (N ≈ 33–54 → 12–19 %; N = 12–24 → 25–44 %). Start the segment before the cut so the first frame already moves.
  { const sp = E.SPRINGS.ui, w = (2 * Math.PI) / sp.response, T = (10 * Math.LN2) / w; E.ease.eo = (t) => (t <= 0 ? 0 : t >= 1 ? 1 : E.springV(sp, w, t * T)); }
  // a real-time spring released at frame f0 (0 → 1, frames at E.FPS)
  E.sp = (f, f0, name = "ui", v = 0) => (f <= f0 ? 0 : E.springV(E.SPRINGS[name], v, (f - f0) / E.FPS));

  // ---------------- interpolation ----------------
  E.clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  E.lerp = (a, b, u) => a + (b - a) * u;
  // eased progress of f through [f0, f1]
  E.u = (f, f0, f1, e = "p3io") => E.ease[e](E.clamp((f - f0) / (f1 - f0)));
  // keyframe table: [[frame, value, easeOfTheSegmentStartingHere], …]; holds the first / last value outside
  E.kf = (f, keys, e = "p3io") => {
    if (f <= keys[0][0]) return keys[0][1];
    for (let i = 0; i < keys.length - 1; i++) {
      const [f0, v0, e0] = keys[i], [f1, v1] = keys[i + 1];
      if (f <= f1) return f1 === f0 ? v1 : v0 + (v1 - v0) * E.ease[e0 || e](E.clamp((f - f0) / (f1 - f0)));
    }
    return keys[keys.length - 1][1];
  };
  // velocity of a keyframed value in px per frame (central difference), and the blur it earns
  E.vel = (keys, f, e) => E.kf(f + 0.5, keys, e) - E.kf(f - 0.5, keys, e);
  E.blurFor = (v) => { const a = Math.abs(v); return a > E.BLUR.min ? Math.min(E.BLUR.max, (a - E.BLUR.min) * E.BLUR.k) : 0; };

  // ---------------- seeded randomness (never Math.random) ----------------
  E.hash = (i, s = E.SEED) => { let t = (i * 374761393 + s * 668265263) | 0; t = Math.imul(t ^ (t >>> 13), 1274126177); return ((t ^ (t >>> 16)) >>> 0) / 4294967296; };
  // mulberry32 stream
  E.rng = (seed = E.SEED) => () => { seed |= 0; seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

  // ---------------- setters ----------------
  // transform: x/y offsets, r (deg, in-plane only), s or sx/sy, o (opacity), b (round blur px) or f (raw filter)
  E.tf = (el, s) => {
    if (!el) return;
    const sx = s.sx ?? s.s ?? 1, sy = s.sy ?? s.s ?? 1;
    el.style.transform = `translate(${(s.x || 0).toFixed(2)}px,${(s.y || 0).toFixed(2)}px) rotate(${(s.r || 0).toFixed(3)}deg) scale(${sx.toFixed(4)},${sy.toFixed(4)})`;
    if (s.o != null) el.style.opacity = E.clamp(s.o).toFixed(3);
    if (s.f != null) el.style.filter = s.f; else el.style.filter = s.b > 0.05 ? `blur(${s.b.toFixed(2)}px)` : "";
  };
  // directional blur through an SVG filter on the stage (<filter id="db1"><feGaussianBlur stdDeviation="0 0"/>):
  // separate x / y deviation for smears. One filter id per simultaneously smeared element.
  E.dblur = (el, id, bx, by) => {
    const fe = document.querySelector(`#${id} feGaussianBlur`);
    if (!fe || !el) return;
    fe.setAttribute("stdDeviation", `${Math.max(0, bx).toFixed(2)} ${Math.max(0, by).toFixed(2)}`);
    el.style.filter = bx > 0.05 || by > 0.05 ? `url(#${id})` : "";
  };
  E.clip = (el, t, r, b, l, rad = 0) => { el.style.clipPath = `inset(${t}px ${r}px ${b}px ${l}px${rad ? ` round ${rad}px` : ""})`; };
  E.clipP = (el, t, r, b, l) => { el.style.clipPath = `inset(${t}% ${r}% ${b}% ${l}%)`; };
  // a highlight drawn left → right behind inline text (accent at 35 %), progress 0..1
  E.hl = (el, p, rgb = "37,179,75", a = 0.35) => {
    if (!el) return;
    Object.assign(el.style, { backgroundImage: `linear-gradient(rgba(${rgb},${a}),rgba(${rgb},${a}))`, backgroundRepeat: "no-repeat",
      backgroundSize: `${(E.clamp(p) * 100).toFixed(2)}% 100%`, boxDecorationBreak: "clone", webkitBoxDecorationBreak: "clone" });
  };
  // integer counter that lands exactly on f1 (render the digits with tabular-nums)
  E.count = (f, f0, f1, to, e = "p3o", from = 0) => Math.round(E.lerp(from, to, E.u(f, f0, f1, e)));

  // ---------------- measures (offset sizes ignore transforms; cached once the fonts are loaded) ----------------
  const MC = new Map();
  E.m = (el, fw = 100, fh = 100, key) => {
    if (!el) return { w: fw, h: fh, l: 0, t: 0 };
    const k = key || el.id || el;
    if (MC.has(k)) return MC.get(k);
    const v = { w: el.offsetWidth || fw, h: el.offsetHeight || fh, l: el.offsetLeft || 0, t: el.offsetTop || 0 };
    if (document.fonts && document.fonts.status === "loaded" && el.offsetWidth) MC.set(k, v);
    return v;
  };
  // ink box of one glyph (canvas TextMetrics) relative to its origin on the baseline; A / D = the font's line ascent / descent
  E.glyph = (font, ch) => { const c = E._gc || (E._gc = document.createElement("canvas").getContext("2d")); c.font = font; const t = c.measureText(ch);
    return { l: -t.actualBoundingBoxLeft, r: t.actualBoundingBoxRight, t: -t.actualBoundingBoxAscent, b: t.actualBoundingBoxDescent, A: t.fontBoundingBoxAscent, D: t.fontBoundingBoxDescent }; };
  E.stageRect = () => (E._st || (E._st = E.$(".k-bg"))).getBoundingClientRect();
  // screen-space centre offset (from the frame centre) of an element's current box, transforms included
  E.box = (el) => { if (!el) return { x: 0, y: 0, w: 0, h: 0 }; const r = el.getBoundingClientRect(), R = E.stageRect(); const k = E.W / R.width;
    return { x: (r.left - R.left + r.width / 2) * k - E.CX, y: (r.top - R.top + r.height / 2) * k - E.CY, w: r.width * k, h: r.height * k }; };
  // a wordmark's full stop replaced by a square of side ratio·fontPx sitting on the baseline, its left edge where the
  // period's ink starts (Poly: ratio 0.121 = the height of Giorgio Black's E middle arm). dot = <span class="dt"><b>.</b><i></i></span>
  // with CSS .dt{display:inline-block;position:relative} .dt b{opacity:0} .dt i{position:absolute;background:<accent>}
  // (an invisible glyph keeps the period's advance; `color: transparent` fails HyperFrames check: text_not_painted).
  // Returns the square's centre relative to the word's centre (for landing a motif square on it) and its size.
  E.stopSquare = (word, dot, family, weight, fontPx, lh, key, ratio = 0.121) => {
    const g = E.glyph(`${weight} ${fontPx}px ${family}`, "."), W = E.m(word, 900, 200, key + "w").w, d = E.m(dot, 60, 200, key + "d"), LH = fontPx * lh;
    const base = (LH - (g.A + g.D)) / 2 + g.A, s = ratio * fontPx, il = g.l, it = base - s;
    const sq = dot.querySelector("i"); if (sq) Object.assign(sq.style, { left: il.toFixed(2) + "px", top: it.toFixed(2) + "px", width: s.toFixed(2) + "px", height: s.toFixed(2) + "px" });
    return { x: -W / 2 + d.l + il + s / 2, y: it + s / 2 - LH / 2, w: s, h: s };
  };

  // ---------------- narration words (window.PLAN, written by scripts/audio/mix_master.py) ----------------
  const norm = (t) => t.toLowerCase().replace(/[^\p{L}\p{N}'’-]/gu, "").replace(/^['’]+/, "");
  // absolute start (edge 0) or end (edge 1) in seconds of the nth occurrence of a word in a placed line.
  // Matches elisions: « s'attaquer » answers to "attaquer". Throws loudly on a missing anchor (fix the script, not the film).
  E.word = (line, word, nth = 1, edge = 0) => {
    const L = window.PLAN && window.PLAN.vo && window.PLAN.vo[line];
    if (!L) throw new Error(`no VO line ${line}`);
    let n = 0; const w = norm(word);
    for (const [t, a, b] of L.words) { const k = norm(t); if ((k === w || k.endsWith("'" + w) || k.endsWith("’" + w)) && ++n === nth) return edge ? b : a; }
    throw new Error(`word ${word}#${nth} not in ${line}`);
  };
  // the word's frame (continuous, not rounded) and "first anchor that exists" (ASR may write 257 or deux-cent-…)
  E.wf = (line, word, nth = 1, edge = 0) => E.word(line, word, nth, edge) * E.FPS;
  E.wfa = (line, words, nth = 1, edge = 0) => { for (const w of words) { try { return E.wf(line, w, nth, edge); } catch (e) { /* next */ } } throw new Error(`none of ${words} in ${line}`); };

  // ---------------- shots ----------------
  E.shots = [];
  E.shot = (id, f0, f1, render, shared) => E.shots.push({ id, f0, f1, render, shared });
  E.$ = (s) => document.querySelector(`[data-composition-id="${E.STAGE}"] ${s}`);
  E.$$ = (s) => document.querySelectorAll(`[data-composition-id="${E.STAGE}"] ${s}`);
  E.resets = [];   // functions run every frame before the owner's shared(): hide carried actors here

  // ---------------- shared actors ----------------
  // motif square i: centre offset (x, y) from the frame centre, w/h px, in-plane rotation r, opacity o, blur b, colour c
  E.sq = (i, s) => { const el = E.sqEls[i]; if (!el) return; el.style.background = s.c || E.MOTIF[i % E.MOTIF.length];
    E.tf(el, { x: s.x, y: s.y, r: s.r, sx: (s.w ?? 96) / 96, sy: (s.h ?? s.w ?? 96) / 96, o: s.o ?? 1, b: s.b }); el.dataset.posed = "1"; };
  E.sqOff = (i) => { const el = E.sqEls[i]; if (el) { el.style.opacity = "0"; el.dataset.posed = "1"; } };
  // the chapter tag at top centre: « 0N · WORD » + one progress square per chapter (lit = motif colour, unlit = hairline)
  E.tag = (s) => {
    const t = E.tagEl; if (!t) return;
    if (s == null) { t.style.opacity = "0"; return; }
    const tx = t.querySelector(".k-tagtxt"); if (tx.textContent !== s.text) tx.textContent = s.text;
    t.querySelectorAll(".k-tagsq i").forEach((q, i) => { const lit = i < s.lit; const c = E.MOTIF[i % E.MOTIF.length]; q.style.background = lit ? c : "transparent"; q.style.borderColor = lit ? c : "#CFCFCF"; });
    E.tf(t, { x: s.x || 0, y: s.y || 0, s: s.s ?? 1, o: s.o ?? 1 });
  };
  // the cursor: tip at (x, y) in frame px, heading rotation r, scale s, press 0..1 (−12 %), ring progress 0..1
  E.cursor = (s) => {
    const c = E.curEl; if (!c) return;
    if (s == null) { c.style.opacity = "0"; return; }
    c.style.opacity = String(s.o ?? 1);
    c.style.transform = `translate(${s.x.toFixed(2)}px,${s.y.toFixed(2)}px)`;
    const a = c.querySelector(".k-arrow");
    a.style.transform = `rotate(${(s.r || 0).toFixed(2)}deg) scale(${((s.s ?? 1) * (1 - 0.12 * (s.press || 0))).toFixed(3)})`;
    const ring = c.querySelector(".k-ring"), rp = s.ring ?? -1;
    if (rp >= 0 && rp <= 1) { ring.style.opacity = (1 - rp).toFixed(3); ring.style.transform = `scale(${E.ease.p3o(rp).toFixed(3)})`; } else ring.style.opacity = "0";
  };
  // a cursor move on an arc (x and y on different eases) that turns to face its heading, grows on hover and clicks.
  // o = { f0, f1 (arrival), from:[x,y], to:[x,y], click (frame), hover (scale, default 1.3), out (frame it fades) }
  E.cursorMove = (f, o) => {
    if (f < o.f0 || (o.out != null && f > o.out + 6)) { E.cursor(null); return; }
    const xs = [[o.f0, o.from[0], "p2io"], [o.f1, o.to[0]]], ys = [[o.f0, o.from[1], "p3io"], [o.f1, o.to[1]]];
    const x = E.kf(f, xs), y = E.kf(f, ys), vx = E.vel(xs, f), vy = E.vel(ys, f);
    const head = (Math.atan2(vy, vx) * 180) / Math.PI;
    const r = f < o.f1 && Math.hypot(vx, vy) > 1 ? E.clamp((head + 135) * 0.25, -18, 18) : 0;
    const c = o.click ?? Infinity;
    E.cursor({ x, y, r, s: E.kf(f, [[o.f1, 1, "eo"], [o.f1 + 8, o.hover ?? 1.3]]),
      press: E.kf(f, [[c, 0, "p2o"], [c + 2, 1, "p2i"], [c + 6, 0]]), ring: f >= c ? (f - c) / 12 : -1,
      o: o.out != null ? E.kf(f, [[o.out, 1], [o.out + 6, 0]]) : 1 });
  };
  // the chapter word on the stage (shared): slit-revealed from behind its square, then compressed into the tag
  E.chap = (s) => {
    const c = E.chapEl || (E.chapEl = E.$("#k-chap")); if (!c) return;
    if (s == null) { c.style.opacity = "0"; return; }
    const inner = E.$("#k-chapin"), mask = E.$("#k-chapw");
    if (inner.textContent !== s.word) inner.textContent = s.word;
    E.tf(c, { x: 0, y: s.y || 0, s: s.s ?? 1, o: s.o ?? 1 });
    inner.style.transform = `translateX(${(s.wx || 0).toFixed(2)}px)`;
    mask.style.clipPath = `inset(-20% 0 -20% ${Math.max(0, s.clipL || 0).toFixed(2)}px)`;
  };
  // THE CHAPTER MOVE (27 frames from f0): chapter n's square enters already moving from the right, spinning to 0°;
  // the word slit-reveals out from behind it (square left, letters right); at +18 both compress into the top-centre
  // tag « 0N · WORD » and the square becomes its progress mark. Call it from the owning shot's shared().
  E.chapter = (n, word, f0, f) => {
    const lf = f - f0, k = n - 1, txt = `0${n} · ${word}`;
    const inner = E.$("#k-chapin"); if (inner && inner.textContent !== word) inner.textContent = word;
    const Wc = E.m(inner, 760, 140, "chap" + n).w;
    const tagSq = E.$$("#k-tag .k-tagsq i")[k];
    E.tag({ text: txt, lit: lf >= 27 ? n : n - 1, o: E.kf(lf, [[20, 0], [27, 1]]) });
    if (lf >= 27) return true;
    const tq = E.box(tagSq);
    const sxK = [[-4, 300, "eo"], [4, 0, "p3io"], [13, -Wc / 2 - 76, "lin"], [18, -Wc / 2 - 76, "eio"], [27, tq.x]];
    const sx = E.kf(lf, sxK), sy = E.kf(lf, [[18, 0, "eio"], [27, tq.y]]), sz = E.kf(lf, [[18, 96, "eio"], [27, 16]]);
    E.sq(k, { x: sx, y: sy, w: sz, h: sz, r: E.kf(lf, [[-4, 60, "eo"], [6, 0]]), b: E.blurFor(E.vel(sxK, lf) * 0.6) });
    const wx = E.kf(lf, [[3, -Wc * 0.55, "eo"], [15, 0]]);
    E.chap({ word, wx, clipL: lf < 15 ? sx + 48 + Wc / 2 : 0,
      y: E.kf(lf, [[18, 0, "eio"], [27, tq.y]]), s: E.kf(lf, [[18, 1, "eio"], [27, 0.16]]), o: E.kf(lf, [[0, 0], [2, 1], [22, 1], [27, 0]]) });
    return false;
  };

  // ---------------- camera ----------------
  // a world wrapper so that world point (cx, cy) sits at frame point (fx, fy) at scale s, rotated r degrees in-plane.
  // Animate (cx, cy, s) with kf tables on the ui spring between beats; never animate the timed clip itself.
  E.camAt = (el, cx, cy, s, r = 0, fx = E.CX, fy = E.CY) => {
    if (!el) return;
    el.style.transformOrigin = "0 0";
    el.style.transform = `translate(${(fx - s * cx).toFixed(2)}px,${(fy - s * cy).toFixed(2)}px) rotate(${r.toFixed(3)}deg) scale(${s.toFixed(4)})`;
  };
  // camera keyframes [[f, cx, cy, s, ease]…] → {cx, cy, s}
  E.camKf = (f, K) => ({ cx: E.kf(f, K.map((k) => [k[0], k[1], k[4]])), cy: E.kf(f, K.map((k) => [k[0], k[2], k[4]])), s: E.kf(f, K.map((k) => [k[0], k[3], k[4]])) });

  // ---------------- typing (seeded human rhythm) ----------------
  // Per-character frames for text typed over [f0, f1]. o = { seed, slowFrom (char index where the hero sentence
  // starts), fSlow (frame it starts), hold (extra frames every 3rd char in the slow part, default 0.6) }.
  // Fast part ≈ 4 chars/frame, slow part ≈ 1 char/frame with a 1-frame hold every 2–3 chars; jitter ±40 %;
  // +1.8 units after a space, +4.2 after punctuation. Returns an array of frames; E.typed(times, f) = chars shown.
  E.typeTimes = (text, f0, f1, o = {}) => {
    const rnd = E.rng(o.seed ?? E.SEED), hold = o.hold ?? 0.6;
    const g = [...text].map((ch, i) => { let v = 1 + (rnd() * 0.8 - 0.4); if (i && text[i - 1] === " ") v += 1.8; if (i && /[.,;:!?]/.test(text[i - 1])) v += 4.2; return v; });
    const ct = [];
    const fit = (a, b, s0, s1, slow) => { const w = g.slice(a, b).map((v, j) => v + (slow && j % 3 === 2 ? hold : 0)); const tot = w.reduce((x, y) => x + y, 0) || 1; let acc = s0; for (let i = a; i < b; i++) { acc += (w[i - a] / tot) * (s1 - s0); ct[i] = acc; } };
    if (o.slowFrom != null && o.fSlow != null) { fit(0, o.slowFrom, f0, o.fSlow, false); fit(o.slowFrom, text.length, o.fSlow, f1, true); }
    else fit(0, text.length, f0, f1, false);
    return ct;
  };
  E.typed = (times, f) => { let n = 0; while (n < times.length && times[n] <= f) n++; return n; };

  // ---------------- the frame ----------------
  E.render = (t) => {
    const f = t * E.FPS;
    if (!E.sqEls) { E.sqEls = [...E.$$(".k-sq")]; E.tagEl = E.$("#k-tag"); E.curEl = E.$("#k-cur"); }
    E.sqEls.forEach((el) => (el.dataset.posed = ""));
    let owner = null;
    const last = E.shots[E.shots.length - 1];
    for (const s of E.shots) {
      const el = s.el || (s.el = E.$(`#${s.id}`));
      const on = f >= s.f0 - 2 && f <= s.f1 + 2;
      if (!el) continue;
      el.style.display = on ? "block" : "none";
      if (on) s.render(f - s.f0, f);
      if (f >= s.f0 && f < s.f1 + (s === last ? 1 : 0)) owner = s;
    }
    E.tag(null); E.cursor(null); E.chap(null);
    E.resets.forEach((fn) => fn(f));
    if (owner && owner.shared) owner.shared(f - owner.f0, f);
    E.sqEls.forEach((el) => { if (!el.dataset.posed) el.style.opacity = "0"; });
  };
})();
