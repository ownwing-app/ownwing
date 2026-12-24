// The whole film. One shape (the hero) goes through a list of poses; what is inside it, the words round it and the few
// things that visit it are functions of the same clock. Times are in bars of the music, B(4) is the drop.
window.OneThing = (stage) => {
  const F = Flock, WIDE = window.WIDE, BAR = 240 / 125.003, B = (b) => b * BAR, CX = 960, CY = 540;
  const INK = "#14183D", BLUE = "#3667F6", GOLD = "#FFC83D", STONE = "#C8CDDC", SOFT = "#DCE6FF", APP = F.APP;
  // a page's edge is its app's own wall colour, so on white there is never a line round it
  const WALL = { photos: "#FFE8F0", files: "#DBEFFF", calendar: "#FEE3E1", home: "#DDE7FF", pomodoro: "#FCE0EC", community: "#FFEDDC" };
  const edge = (src) => WALL[Object.keys(WALL).find((k) => src.includes(k))];
  // ---- time ----
  const cl = (v) => Math.min(1, Math.max(0, v)), mix = (a, b, k) => a + (b - a) * k;
  const spring = (zeta, resp) => (s) => { if (s <= 0) return 0; const w = (2 * Math.PI) / resp;
    if (zeta >= 1) return 1 - (1 + w * s) * Math.exp(-w * s);
    const d = w * Math.sqrt(1 - zeta * zeta); return 1 - Math.exp(-zeta * w * s) * (Math.cos(d * s) + ((zeta * w) / d) * Math.sin(d * s)); };
  const land = spring(0.58, 0.5), glide = spring(1, 0.5), soft = spring(0.82, 0.62), quick = spring(1, 0.28); // land: the brand's
  const io = (u) => (u < 0.5 ? 4 * u ** 3 : 1 - (-2 * u + 2) ** 3 / 2), inn = (u) => u ** 3, out = (u) => 1 - (1 - u) ** 3;
  const u = (t, a, d, e = (x) => x) => e(cl((t - a) / d));
  const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16)), tint = (a, b, k) => { const A = hex(a), C = hex(b); return `rgb(${A.map((v, i) => Math.round(mix(v, C[i], cl(k)))).join(",")})`; };
  const el = (cls, html = "", tag = "div") => { const e = document.createElement(tag); e.className = cls; e.innerHTML = html; stage.appendChild(e); return e; };
  const tf = (e, { x = 0, y = 0, s = 1, r = 0, o = 1, b = 0 }) => { const on = o > 0.001; e.style.visibility = on ? "visible" : "hidden"; if (!on) return;
    e.style.transform = `translate(${x.toFixed(2)}px,${y.toFixed(2)}px) rotate(${r.toFixed(3)}deg) scale(${s.toFixed(4)})`; e.style.opacity = o.toFixed(3); e.style.filter = b > 0.2 ? `blur(${b.toFixed(1)}px)` : "none"; };
  const svg = (vb, inner, w, h) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" width="${w}" height="${h}" style="overflow:visible;display:block">${inner}</svg>`;

  // ---- sentences: the tile stays in the middle of the frame, always the same size; only the words round it change ----
  const GAP = 38, TS = 213;
  const said = [ // left word: in, out, how it leaves; right words: when each rolls in
    { L: "Your", fs: 190, at: B(0) - 0.12, out: B(1.5) - 0.24, by: "up", R: [["photos", B(0)], ["files", B(0.5)], ["plans", B(1)]] },
    { L: "On their", fs: 190, at: B(1.5) + 0.12, out: B(3) - 0.14, by: "up", R: [["cloud", B(1.5) + 0.26]] },
    { L: "Every", fs: 190, at: B(6.12), out: B(6.75) - 0.06, by: "push", R: [["photo", B(6.12) + 0.1]] },
    { L: "Every", fs: 190, at: B(9.1), out: B(9.75) - 0.06, by: "push", R: [["file", B(9.1) + 0.1]] },
    { L: "Every", fs: 190, at: B(11.1), out: B(12.75) - 0.06, by: "push", R: [["reminder", B(11.1) + 0.1], ["note", B(11.5)], ["contact", B(11.75)], ["plan", B(12)]] },
    { L: "Missing an", fs: 165, at: B(14.75), out: B(15.6) - 0.06, by: "push", R: [["app?", B(14.75) + 0.12]] },
  ].map((s) => ({ ...s, l: el("t", s.L), r: s.R.map(([w]) => el("t roll", `<span>${w}</span>`)) }));

  // ---- the hero's poses: when the move starts, where it goes, on which spring ----
  const tile = (S, fill, o = {}) => ({ w: S, h: S, rad: S * 0.2525, bw: 0, x: CX, y: CY, fill, ...o });
  const inline = (fill) => tile(TS, fill);
  const win = (w = 1560, o = {}) => ({ w, h: w * 0.625, rad: 34, bw: 8, x: CX, y: CY, fill: "#FFFFFF", ...o });
  const phone = (w = 640, o = {}) => ({ w, h: w * 2.1633, rad: w * 0.13, bw: 9, x: CX, y: 110 + (w * 2.1633) / 2, fill: "#FFFFFF", ...o });
  const pill = (w, h, o = {}) => ({ w, h, rad: h / 2, bw: 0, x: CX, y: CY, fill: SOFT, ...o });
  const pose = [
    [-9, tile(2, APP.photo), glide],
    [-0.12, inline(APP.photo), land], [B(0.5), inline(APP.file), land], [B(1), inline(APP.cal), land],
    [B(1.5), inline(STONE), soft], [B(3) - 0.1, tile(330, STONE), soft],
    [B(4) - 0.12, { w: 2300, h: 1500, rad: 380, bw: 0, x: CX, y: CY, fill: BLUE }, spring(1, 0.62)],
    [B(6) - 0.2, { ...inline(APP.photo), late: 0.6 }, spring(1, 0.55)], [B(6.75), win(), soft], [B(8), phone(), soft],
    [B(9) - 0.05, inline(APP.file), soft], [B(9.75), win(), soft],
    [B(11) - 0.05, inline(APP.todo), soft], [B(11.5), inline(APP.note), land], [B(11.75), inline(APP.who), land], [B(12), inline(APP.cal), land],
    [B(12.75), win(), soft], [B(13.5), win(1120, { y: 610 }), soft],
    [B(14.62), inline(SOFT), soft], [B(15.6), pill(1460, 184), soft],
    [B(17) - 0.02, inline(SOFT), soft], [B(18), inline(APP.timer), land], [B(18.5), phone(600, { fill: APP.timer }), soft], [B(19) - 0.06, phone(300, { x: CX - 640, y: 610, fill: APP.timer, bw: 8, rad: 42 }), soft],
    [B(20.25), tile(TS, APP.timer, { x: CX - 300 }), soft], [B(21.5), tile(TS, APP.timer, { x: -420 }), soft],
    [B(24) - 0.02, { ...pill(1040, 136, { y: 772 }), fill: INK, bw: 0 }, soft],
  ];
  // community: the neighbour's tile takes the middle over (the hero steps aside at bar 20.25), then becomes Home and the command
  const pose2 = [
    [-9, tile(4, APP.food), glide], [B(20.5), inline(APP.food), land], [B(21.75), win(1560, { fill: APP.food }), soft],
    [B(24) - 0.02, { ...pill(1040, 136, { y: 772 }), fill: INK, bw: 0 }, soft],
  ];
  const at = (P, t) => { let i = 0; while (i + 1 < P.length && P[i + 1][0] <= t) i++; if (!i) return { ...P[0][1] };
    // a move may start before the one before has landed: blend from where that one is
    const [t0, to, e] = P[i], from = t0 - P[i - 1][0] < 1.2 && i > 1 ? at(P.slice(0, i), t0) : P[i - 1][1], k = e(t - t0), c = {}; for (const q of ["x", "y", "w", "h", "rad", "bw"]) c[q] = mix(from[q], to[q], k);
    { const push = to.w > 500 && to.w < 1900 && to.h > 400 ? 1 + 0.011 * Math.min(3.2, Math.max(0, t - t0)) : 1; c.w *= push; c.h *= push; if (to.w < 700) c.y += (c.h * (1 - 1 / push)) / 2; } c.w = Math.max(1, c.w); c.h = Math.max(1, c.h); c.bw = Math.max(0, c.bw); c.fill = from.fill === to.fill ? to.fill : from.fill[0] === "#" ? tint(from.fill, to.fill, (t - t0 - (to.late ?? 0)) / 0.12) : to.fill; return c; };

  // ---- what is inside: a symbol on its colour, or a real screen ----
  const HOLE = `<path d="M-9 4L-15 34H15L9 4Z" fill="${INK}"/><circle cy="-10" r="17" fill="${INK}"/>`;
  const PLUS = `<path d="M0 -26V26M-26 0H26" stroke="${BLUE}" stroke-width="13" stroke-linecap="round"/>`;
  const glyph = (id, fill, inner = F.SYMBOL[id]()) => ({ kind: "glyph", fill, html: svg("-60 -60 120 120", inner, 120, 120) });
  // a screen: its size, and the parts that build themselves: [x, y, w, h], with what covers each until it lands (a colour, or a copy from dx to the side)
  const screen = (src, w, h, parts = [], cover = "#fff", o = {}) => ({ kind: "screen", src, w, h, parts, cover, ...o });
  const PHOTOS = [[338, 271, 561, 415], [903, 271, 206, 207], [1112, 271, 206, 207], [1321, 271, 208, 207], [903, 481, 206, 205], [1112, 481, 206, 206], [1322, 481, 206, 205], [337, 689, 280, 280], [620, 690, 279, 279]];
  const FILES = [[338, 247, 227, 246], [579, 247, 226, 246], [820, 247, 226, 246], [1060, 247, 228, 246], [1302, 247, 227, 246], [338, 507, 227, 247], [579, 507, 226, 247], [820, 507, 226, 247], [1061, 507, 226, 247]];
  const WEEK = [[553, 518, 158, 68, -164], [879, 724, 158, 68, -164], [1043, 826, 158, 68, 164], [1364, 485, 160, 102, -164]];
  const HOME = [[59, 536, 130, 160], [231, 536, 130, 160], [404, 536, 130, 160], [577, 536, 130, 160], [751, 536, 130, 160], [923, 536, 130, 160], [59, 746, 130, 160], [231, 746, 130, 160]];
  const inside = (box, list) => list.map(([t0, how, d]) => { const e = document.createElement("div"); e.className = "lay";
    if (d.kind === "glyph") { e.style.background = d.fill; e.innerHTML = d.html; }
    else if (d.kind === "screen") { const img = `assets/shots/${d.src}`;
      e.innerHTML = `<div class="screen" style="width:${d.w}px;height:${d.h}px"><img src="${img}" alt="">` + d.parts.map(([x, y, w, h, dx]) => `<i style="left:${x - 1}px;top:${y - 1}px;width:${w + 2}px;height:${h + 2}px;background:${dx ? `url(${img}) ${-(x - 1 + dx)}px ${-(y - 1)}px / ${d.w}px auto` : d.cover}"></i>`).join("") + d.parts.map(([x, y, w, h]) => `<b style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:url(${img}) ${-x}px ${-y}px / ${d.w}px auto"></b>`).join("") + "</div>"; }
    else e.innerHTML = d.html;
    box.appendChild(e); return { t0, how, d, e, scr: e.querySelector(".screen"), g: e.querySelector("svg"), covers: [...e.querySelectorAll("i")], parts: [...e.querySelectorAll("b")] }; });
  const edgeOf = (L, t) => { let c = SOFT; for (const l of L) if (l.scr && t >= l.t0) c = edge(l.d.src); return c; };
  const fillIn = (L, t, S) => L.forEach((l, i) => { const next = L[i + 1], gone = next ? next.t0 + (next.how === "roll" ? 0.45 : 0.3) : Infinity, on = t >= l.t0 && t < gone; l.e.style.display = on ? "block" : "none"; if (!on) return;
    let y = 0, o = 1, b = 0, grow = 0;
    if (l.how === "roll") y = 100 * (1 - quick(t - l.t0)); if (l.how === "fade") { o = u(t, l.t0 + 0.04, 0.2); b = 14 * (1 - u(t, l.t0 + 0.04, 0.3)); }
    if (next && t >= next.t0) { if (next.how === "roll") y = -100 * quick(t - next.t0); else grow = u(t, next.t0, 0.25); if (next.how === "clear") o = 1 - u(t, next.t0, 0.1); }
    l.e.style.transform = `translateY(${y.toFixed(2)}%)`; l.e.style.opacity = o; l.e.style.filter = b > 0.3 ? `blur(${b.toFixed(1)}px)` : "none";
    if (l.d.kind === "glyph") { const m = Math.min(S.w, S.h) / 120; l.g.style.transform = `translate(-50%,-50%) scale(${(m * (1 + grow * 0.5)).toFixed(4)})`; l.g.style.opacity = 1 - grow; if (l.d.fill === "none") l.e.style.background = "none"; }
    if (l.scr) { const iw = S.w - 2 * S.bw, ih = S.h - 2 * S.bw, k = Math.max(iw / l.d.w, ih / l.d.h); l.scr.style.transform = `translate(${(-l.d.w * k) / 2}px,0) scale(${k.toFixed(5)})`;
      l.parts.forEach((p, n) => { const a = l.t0 + (l.d.after ?? 0.3) + n * (l.d.step ?? 0.06), q = (l.d.ease ?? land)(t - a); p.style.opacity = u(t, a, 0.08); p.style.transform = `translateY(${(1 - q) * (l.d.from ?? 60)}px) scale(${mix(0.6, 1, q).toFixed(4)})`; l.covers[n].style.display = t > a + 1.1 ? "none" : "block"; }); }
  });

  // ---- the stage, back to front ----
  // the key, in front of the lock: what is past the middle of the keyhole is inside it, in the dark
  const keyIn = el("", `<div style="position:absolute;left:0;top:0">${svg("0 -108 320 108", F.key(), 640, 216)}</div>`), key = keyIn.firstChild;
  Object.assign(keyIn.style, { left: "0", top: "0", width: "1920px", height: "1080px", zIndex: 2, maskImage: `linear-gradient(90deg, #000 ${CX - 20}px, transparent ${CX + 22}px)`, webkitMaskImage: `linear-gradient(90deg, #000 ${CX - 20}px, transparent ${CX + 22}px)` });
  const sideL = [["ios-calendar.webp", B(13.5), B(14.55)]].concat([]).map((s) => [el("side", `<img src="assets/shots/${s[0]}" alt="">`), ...s.slice(1)]);
  const sideR = [["and-calendar.webp", B(13.5) + 0.08, B(14.55)], ["pomodoro-and.png", B(19) + 0.13, B(20.2)]].map((s) => [el("side", `<img src="assets/shots/${s[0]}" alt="">`), ...s.slice(1)]);
  const behind = el("side", `<img src="assets/shots/pomodoro-web.png" alt="">`);
  for (const [e, src] of [...sideL.map(([e]) => [e, "calendar"]), [sideR[0][0], "calendar"], [sideR[1][0], "pomodoro"], [behind, "pomodoro"]]) e.style.borderColor = edge(src);
  const slot = el("", svg("0 0 260 260", `<rect x="5" y="5" width="250" height="250" rx="62" fill="${SOFT}" stroke="#A9C4FF" stroke-width="9" stroke-dasharray="24 17" stroke-linecap="round"/><g transform="translate(130 130) scale(2.100)">${PLUS}</g>`, 260, 260));
  const hero = el("hero"), hero2 = el("hero");
  const TYPED = "Build me a focus timer";
  const inHero = inside(hero, [
    [-9, "cut", glyph("photo", APP.photo)], [B(0.5), "roll", glyph("file", APP.file)], [B(1), "roll", glyph("cal", APP.cal)], [B(1.5), "roll", glyph("", STONE, HOLE)],
    [B(4) - 0.12, "clear", { kind: "html", html: "" }], [B(6) - 0.16, "roll", glyph("photo", APP.photo)],
    [B(6.75), "fade", screen("web-photos.webp", 1600, 1000, PHOTOS)], [B(8), "roll", screen("ios-photos.webp", 600, 1298)],
    [B(9) - 0.05, "fade", glyph("file", APP.file)], [B(9.75), "fade", screen("web-files.webp", 1600, 1000, FILES)],
    [B(11) - 0.05, "fade", glyph("todo", APP.todo)], [B(11.5), "roll", glyph("note", APP.note)], [B(11.75), "roll", glyph("who", APP.who)], [B(12), "roll", glyph("cal", APP.cal)],
    [B(12.75), "fade", screen("web-calendar.webp", 1600, 1000, WEEK, "#fff", { step: BAR / 8, after: 0.24, from: -90 })],
    [B(14.62), "fade", glyph("", SOFT, PLUS)], [B(15.6), "fade", { kind: "html", html: `<div class="pill"><span></span><u></u></div><div class="send">${svg("0 0 108 108", '<path d="M54 78V32M34 52L54 31L74 52" fill="none" stroke="#fff" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/>', 122, 122)}</div>` }],
    [B(17) - 0.02, "fade", glyph("", SOFT, `<g class="dots">${[-26, 0, 26].map((x) => `<circle cx="${x}" cy="4" r="8.500" fill="${INK}"/>`).join("")}</g>`)], [B(18), "roll", glyph("timer", APP.timer)],
    [B(18.5), "fade", screen("pomodoro-ios.png", 1170, 2532)], [B(20.25), "fade", glyph("timer", APP.timer)],
  ]);
  const inHero2 = inside(hero2, [
    [-9, "cut", glyph("food", APP.food)], [B(21.75), "fade", screen("community-web.png", 1600, 1000)], [B(22.75), "roll", screen("web-home.webp", 1600, 1000, HOME, "#fff", { step: 0.07, after: 0.22 })],
    [B(24) - 0.02, "fade", { kind: "html", html: '<div class="cmd"><s>$ </s>npx ownwing install</div>' }],
  ]);
  const typed = hero.querySelector(".pill span"), caret = hero.querySelector(".pill u"), send = hero.querySelector(".send"), dots = [...hero.querySelectorAll(".dots circle")];
  const logoImg = (blue, w) => { const e = el("", `<img src="assets/brand/ownwing-logo${blue ? "-blue" : ""}.svg" alt="" style="display:block;width:${w}px">`); return e; };
  const LW = 900, LW2 = 640, logo = logoImg(true, LW), logo2 = logoImg(false, LW2);
  const line = (text, fs, y, colour = INK, gap = 0.075) => { const e = el("line", text.split(" ").map((w) => `<span>${w}</span>`).join(" ")); Object.assign(e.style, { fontSize: fs + "px", top: y - fs / 2 + "px", color: colour }); const w = [...e.children]; return (t, a, z) => { const on = t > a - 0.05 && t < z + 0.35; e.style.visibility = on ? "visible" : "hidden"; if (!on) return;
    w.forEach((s, i) => { const p = u(t, a + i * gap, 0.3, out), q = u(t, z + i * 0.02, 0.2, inn); s.style.opacity = p * (1 - q); s.style.transform = `translateY(${((1 - p) * 0.35 - q * 0.35) * fs}px)`; s.style.filter = p < 1 || q > 0 ? `blur(${(10 * (1 - p) + 8 * q).toFixed(1)}px)` : "none"; }); }; };
  const agentic = line("Your agentic private cloud", 104, 730, "#FFFFFF"), devices = line("Web, iPhone, Android", 116, 128), shared = line("Or add one from the community", 128, 800), free = line("Free. Open source. Yours.", 136, 424, INK, BAR / 4), url = line("ownwing.app", 60, 926);
  // on a white ground what is white on a bird is pale blue, so it keeps its shape without a line round it
  const bird = (draw) => el("", svg("-300 -470 780 480", draw.replaceAll("#fff", SOFT), 780, 480));
  const tap = bird(F.tap()), owen = bird(F.owen({ hold: 1 })), arm = tap.querySelector(".arm");
  const stand = (e, x, y, s, r = 0, flip = 1, o = 1) => { e.style.transformOrigin = "300px 470px"; e.style.visibility = o ? "visible" : "hidden"; e.style.transform = `translate(${x - 300}px,${y - 470}px) rotate(${r}deg) scale(${s * flip},${s})`; };
  // the blows of the hammer: on the send button, then on the tile; each is a fall and a rebound
  const PECK = [17, 17.25, 17.5, 17.75, 18].map(B), peck = (t) => Math.max(...PECK.map((p) => (t < p ? u(t, p - 0.15, 0.15, inn) : 1 - u(t, p, 0.2, out)))), hit = (t) => PECK.reduce((a, p) => a + (t >= p && t < p + 0.5 ? Math.exp(-(t - p) * 11) * Math.cos((t - p) * 34) : 0), 0);

  const box = (e, c, r = 0, sx = 1, sy = 1) => { Object.assign(e.style, { width: c.w.toFixed(2) + "px", height: c.h.toFixed(2) + "px", borderRadius: Math.min(c.rad, c.w / 2, c.h / 2).toFixed(2) + "px", borderWidth: c.bw.toFixed(2) + "px", background: c.fill, transform: `translate(${(c.x - c.w / 2).toFixed(2)}px,${(c.y - c.h / 2).toFixed(2)}px) rotate(${r.toFixed(3)}deg) scale(${sx.toFixed(4)},${sy.toFixed(4)})` }); };

  return (t) => {
    const H = at(pose, t), H2 = at(pose2, t);
    // the lock gives a little when the key is in; the key turns just before the drop
    const tKey = B(3.5), turn = u(t, B(3.68), B(0.22), io), nudge = t > tKey && t < B(4) ? 9 * Math.exp(-(t - tKey) * 9) * Math.cos((t - tKey) * 26) : 0, squash = hit(t) * 0.05 * (t > B(16.9) && t < B(18.45) ? 1 : 0);
    H.x += nudge; H.y += squash * 90;
    const second = t >= B(20.5) - 0.02;
    hero.style.visibility = t < B(22.4) ? "visible" : "hidden"; hero2.style.visibility = second ? "visible" : "hidden";
    box(hero, H, t < B(4.3) && t > B(3.7) ? -12 * u(t, B(4) - 0.12, 0.1) * (1 - u(t, B(4), 0.3)) : 0, 1 + squash, 1 - squash); box(hero2, H2);
    fillIn(inHero, t, H); fillIn(inHero2, t, H2); hero.style.borderColor = edgeOf(inHero, t); hero2.style.borderColor = edgeOf(inHero2, t);
    // the key comes to the keyhole, goes in until its teeth are gone, turns a quarter, and the lock takes it as it opens
    { const come = u(t, B(3.02), B(0.27), out), push = u(t, tKey - 0.34, 0.34, io), take = u(t, B(4) - 0.15, 0.15, inn);
      key.style.transformOrigin = "0 108px"; key.style.visibility = t > B(3.02) && t < B(4) ? "visible" : "hidden";
      key.style.transform = `translate(${(mix(-720, CX - 700, come) + 266 * push + 500 * take + nudge).toFixed(2)}px,${CY - 135}px) scaleY(${Math.cos(1.3 * turn).toFixed(4)})`; }
    // sentences
    said.forEach((s) => { const T = TS, g = GAP, on = t > s.at && t < s.out + 0.4, q = u(t, s.out, s.by === "push" ? 0.3 : 0.22, inn), p = u(t, s.at, 0.34, out), y = CY - s.fs * 0.53, gone = s.by === "push" ? 620 * q : 0, up = s.by === "up" ? -70 * q : 0;
      const inTile = CX;
      s.l.style.fontSize = s.fs + "px"; tf(s.l, { x: inTile - T / 2 - g - (WIDE[s.L] * s.fs) / 100 - gone, y: y + up + (1 - p) * 40, o: on ? p * (1 - q) : 0, b: 12 * (1 - p) + 10 * q });
      s.r.forEach((e, i) => { const a = s.R[i][1], z = s.R[i + 1]?.[1] ?? Infinity, vis = on && t > a - 0.02 && t < z + 0.4, w = (WIDE[s.R[i][0]] * s.fs) / 100; e.style.fontSize = s.fs + "px"; e.style.width = w + s.fs * 0.2 + "px";
        tf(e, { x: inTile + T / 2 + g + gone, y: y - s.fs * 0.25 + up, o: vis ? 1 - q : 0, b: 10 * q }); if (vis) e.firstChild.style.transform = `translateY(${(1.3 * (1 - quick(t - a)) - 1.3 * quick(t - z)) * s.fs}px)`; }); });
    // the logo on the drop: the mark in the middle, then the name comes out of it, and back
    { const a = B(4) + 0.02, m = land(t - a), o = u(t, B(4.5) - 0.05, 0.6, io) * (1 - u(t, B(5.75) - 0.1, 0.3, io)), z = u(t, B(6) - 0.34, 0.22, inn); logo.style.transformOrigin = `${LW * 0.156}px 50%`; logo.style.clipPath = `inset(-20% ${(1 - o) * 68}% -20% -5%)`;
      tf(logo, { x: CX - LW * 0.156 - o * (LW / 2 - LW * 0.156), y: 370 + 60 * (1 - o), s: (t < a ? 0 : mix(0.3, 1.5, m)) * mix(1, 1 / 1.5, o) * (1 - 0.75 * z), o: t >= a && z < 1 ? 1 : 0 }); }
    agentic(t, B(5), B(5.75) - 0.12); devices(t, B(13.5) + 0.34, B(14.5)); shared(t, B(20.5), B(21.6)); url(t, B(26), 99);
    // the two devices beside the page
    for (const [set, dir] of [[sideL, -1], [sideR, 1]]) for (const [e, a, z] of set) { const w = 300, h = w * (dir < 0 ? 2.1637 : 2.1692), q = u(t, z, 0.32, inn), y = t < B(16) ? 680 : 610; tf(e, { x: CX + dir * 640 - w / 2, y: mix(1150, y - h / 2, soft(t - a)) + q * 1000, r: dir * 9 * (1 - soft(t - a)), o: t > a && q < 1 ? 1 : 0 }); Object.assign(e.style, { width: w + "px", height: h + "px", borderRadius: (dir < 0 ? 42 : 34) + "px", borderWidth: "7px", zIndex: 3 }); }
    { const w = 1120, q = u(t, B(20.2), 0.32, inn), on = t > B(19) - 0.02 && q < 1; tf(behind, { x: CX - w / 2, y: mix(1150, 190, soft(t - B(19) + 0.02)) + q * 1000, o: on ? 1 : 0 }); Object.assign(behind.style, { width: w + "px", height: w * 0.625 + "px", borderRadius: "34px", borderWidth: "8px" }); }
    // what is typed, a letter at a time
    { const n = Math.round(u(t, B(15.85), B(16.75) - B(15.85)) * TYPED.length); if (typed.textContent.length !== n) typed.textContent = TYPED.slice(0, n); caret.style.opacity = n === TYPED.length && (t * 2.1) % 1 > 0.5 ? 0 : 1; send.style.transform = `scale(${mix(0.4, 1, land(t - B(15.7))) * (1 - 0.14 * peck(t))})`;
      dots.forEach((d, i) => d.setAttribute("cy", 4 - 11 * Math.max(0, Math.sin((t - B(17)) * ((2 * Math.PI) / (BAR / 2)) - i * 0.7)))); }
    // Tap lands on the box, hammers it into shape, and leaves: his wing swings the hammer, his beak stays shut
    { const a = B(16.5), go = u(t, B(18.3), 0.34, inn), k = u(t, B(17), 0.4, io), fall = 1 - u(t, a, 0.36, inn), top = H.y - H.h / 2 + 3, x = mix(CX + 400, CX - 95, k), s = mix(0.92, 0.5, k), blow = t > a + 0.3 ? peck(t) : 0; arm.setAttribute("transform", `rotate(${(67 * blow).toFixed(2)})`); stand(tap, x - go * 200, top - fall * 900 - go * 900 - (k > 0 && k < 1 ? Math.sin(k * Math.PI) * 90 : 0), s, 6 * blow - go * 20, 1, t > a && go < 1); }
    // the empty place beside the two tiles, and all of them step aside
    { const a = B(20.75), z = u(t, B(21.5), 0.34, inn); slot.style.transformOrigin = "50% 50%"; tf(slot, { x: CX + 300 - 130 + z * 900, y: CY - 130, s: mix(0.4, 1, land(t - a)) * (TS / 260), o: t > a && z < 1 ? 1 : 0 }); }
    // the end: the logo, three words, the command, and Owen comes home
    { const a = B(24) + 0.22; logo2.style.transformOrigin = "50% 50%"; tf(logo2, { x: CX - LW2 / 2, y: 138, s: mix(0.6, 1, land(t - a)), o: t > a ? 1 : 0 }); }
    free(t, B(24.5), 99);
    { const a = B(25.5), d = 0.46, f = t - a; stand(owen, CX + 390, 772 - 65 - (f < d ? 980 * (1 - u(t, a, d, inn)) : 26 * Math.max(0, Math.sin(Math.min(1, (f - d) / 0.3) * Math.PI))), 0.44, 0, -1, f > 0); }
  };
};
