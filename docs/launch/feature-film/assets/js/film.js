// The whole film: draw(t) is a pure function of the second. Times are in bars of the music; B(4) is the drop.
// Read DIRECTION.md first: it says what each bar shows and why.
window.Reveal = (stage) => {
  const WIDE = window.WIDE, BAR = 240 / 125.003, B = (b) => b * BAR, CX = 960, CY = 540;
  const INK = "#14183D", SOFT = "#DCE6FF", BLUE = "#3B6CFF", DONE = "#2DBE8D";
  const WALL = { home: "#DDE7FF", photos: "#FFE8F0", files: "#DBEFFF", notes: "#EDE6FF", reminders: "#D8F3E9", calendar: "#FEE3E1", timer: "#FCE0EC" };
  // ---- time ----
  const cl = (v) => Math.min(1, Math.max(0, v)), mix = (a, b, k) => a + (b - a) * k;
  const spring = (zeta, resp) => (s) => { if (s <= 0) return 0; const w = (2 * Math.PI) / resp;
    if (zeta >= 1) return 1 - (1 + w * s) * Math.exp(-w * s);
    const d = w * Math.sqrt(1 - zeta * zeta); return 1 - Math.exp(-zeta * w * s) * (Math.cos(d * s) + ((zeta * w) / d) * Math.sin(d * s)); };
  const land = spring(0.62, 0.5), glide = spring(1, 0.62), slow = spring(1, 0.95), quick = spring(1, 0.32);
  const io = (u) => (u < 0.5 ? 4 * u ** 3 : 1 - (-2 * u + 2) ** 3 / 2), inn = (u) => u ** 3, out = (u) => 1 - (1 - u) ** 3;
  const U = (t, a, d, e = (x) => x) => e(cl((t - a) / d)), upTo = (t, a, z, e) => U(t, a, z - a, e);
  // a value that goes through places: [when, where, on which spring]; a move may begin before the last one has landed
  const path = (P) => (t) => P.slice(1).reduce((v, [a, to, e = glide], i) => v + (to - P[i][1]) * e(t - a), P[0][1]);
  const paths = (keys, P) => { const f = Object.fromEntries(keys.map((k, i) => [k, path(P.map(([a, to, e]) => [a, to[i], e]))])); return (t) => Object.fromEntries(keys.map((k) => [k, f[k](t)])); };
  // ---- drawing ----
  const el = (cls, html = "", to = stage) => { const e = document.createElement("div"); e.className = cls; e.innerHTML = html; to.appendChild(e); return e; };
  const show = (e, on) => { e.style.visibility = on ? "visible" : "hidden"; return on; };
  const put = (e, x, y, s = 1, o = 1, b = 0, r = 0) => { if (!show(e, o > 0.002)) return; e.style.transform = `translate(${x.toFixed(2)}px,${y.toFixed(2)}px) rotate(${r.toFixed(3)}deg) scale(${s.toFixed(5)})`; e.style.opacity = o.toFixed(3); e.style.filter = b > 0.2 ? `blur(${b.toFixed(1)}px)` : "none"; };
  const box = (e, c) => { Object.assign(e.style, { width: c.w.toFixed(2) + "px", height: c.h.toFixed(2) + "px", borderRadius: Math.min(c.rad, c.w / 2, c.h / 2).toFixed(2) + "px" }); e.style.transform = `translate(${(c.x - c.w / 2).toFixed(2)}px,${(c.y - c.h / 2).toFixed(2)}px)`; };

  // ---- pages: a screenshot 1440 x 900, with pieces of it that can move ----
  const shot = (n) => `assets/shots/${n}.webp`;
  const piece = (n, [x, y, w, h], rad = 0) => `<b style="width:${w}px;height:${h}px;border-radius:${rad}px;background:url(${shot(n)}) ${-x}px ${-y}px / 1440px 900px"></b>`;
  const blank = ([x, y, w, h], c) => `<i style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;background:${c}"></i>`;
  const page = (wall, sheets) => { const e = el("page"); e.style.borderColor = wall; const s = sheets.map((h) => el("sheet", h, e)); return { e, s, b: s.map((q) => [...q.querySelectorAll("b")]), i: s.map((q) => [...q.querySelectorAll("i")]) }; };
  // the page's box; k is the camera inside it, about the point f of the screenshot
  const lay = (p, c, on = true, o = 1) => { if (!show(p.e, on && o > 0.002)) return; box(p.e, c); p.e.style.opacity = o.toFixed(3); p.e.style.borderWidth = c.bw.toFixed(2) + "px"; };
  const inside = (p, i, c, { k = 1, f = [720, 0], dy = 0, on = true, o = 1 } = {}) => { const s = p.s[i]; s.style.display = on ? "block" : "none"; if (!on) return; const z = (c.w - 2 * c.bw) / 1440; s.style.opacity = o.toFixed(3); s.style.transform = `translate(${(-f[0] * z * (k - 1)).toFixed(2)}px,${(-f[1] * z * (k - 1) + dy * (c.h - 2 * c.bw)).toFixed(2)}px) scale(${(z * k).toFixed(5)})`; };
  const at = (e, x, y, s = 1, o = 1, r = 0) => { e.style.transform = `translate(${x.toFixed(2)}px,${y.toFixed(2)}px) rotate(${r.toFixed(2)}deg) scale(${s.toFixed(4)})`; e.style.opacity = o.toFixed(3); };
  // a page seen by a camera: width W at zoom 1, looking at the point (fx, fy) of the screenshot, which sits at (960, cy)
  const seen = (W, z, fx, fy, cy = CY) => { const k = (W * z) / 1440; return { w: W * z, h: 900 * k, rad: 34 * z, bw: 8 * z, x: CX - (fx - 720) * k, y: cy - (fy - 450) * k }; };
  const place = (c, [x, y, w, h]) => { const k = (c.w - 2 * c.bw) / 1440, X = c.x - c.w / 2 + c.bw, Y = c.y - c.h / 2 + c.bw; return { x: X + (x + w / 2) * k, y: Y + (y + h / 2) * k, w: w * k, h: h * k }; };

  // ---- what there is, back to front ----
  const APPS = [130, 268, 407, 545, 684, 822].map((x) => [x, 440, 88, 88]), SEVEN = [130, 606, 88, 88], EIGHT = [268, 606, 88, 88];
  const LABELS = APPS.map(([x]) => [x - 18, 534, 124, 30]);
  const home = page(WALL.home, [`<img src="${shot("home")}">` + [...APPS, SEVEN].map(([x, y, w]) => blank([x - 20, y - 6, w + 40, 136], "#fff")).join("") + [...APPS, SEVEN].map(([x, y, w]) => piece("home", [x - 20, y - 4, w + 40, 132])).join(""),
    `<img src="${shot("home-timer")}">` + blank([110, 596, 260, 146], "#fff") + piece("home-timer", [248, 602, 128, 132]) + piece("home-timer", [110, 700, 128, 34])]);
  const GRID = [0, 1, 2, 3].flatMap((r) => [0, 1, 2, 3, 4, 5].map((c) => [288 + c * 182.35, 226 + r * 182.35, 178.3, r === 3 ? 127 : 178.3]));
  const CARDS = [0, 1, 2].flatMap((r) => [0, 1, 2, 3, 4].map((c) => [288 + c * 220.8, 212.5 + r * 233, 206.8, 219]));
  const lib = page(WALL.photos, [`<img src="${shot("photos")}">` + blank([284, 222, 1098, 678], "#fff") + GRID.map((g) => piece("photos", g, 12)).join(""), `<img src="${shot("files")}">` + blank([284, 208, 1100, 692], "#fff") + CARDS.map((g) => piece("files", g, 20)).join("")]);
  const THU = [929.7, 466, 145.4, 85], FRI = [1079.1, 466, 145.4, 85];
  // the page the agent works on: Notes, then Calendar, then Reminders
  const KITCHEN = [839, 180, 263.5, 233.6], SIZE = [913.5, 249, 127.5, 24], NEXT = [453, 327.5, 760, 60], COUNTS = [[424, 114, 130, 28], [205, 366, 24, 28], [205, 645, 24, 28]];
  const desk = page(WALL.notes, [`<img src="${shot("notes")}">` + blank([276, 172, 1110, 728], "#fff") + piece("notes", KITCHEN) + `<i style="background:#FFDC73;mix-blend-mode:darken;border-radius:5px"></i>`,
    `<img src="${shot("calendar")}">` + piece("calendar-after", THU) + piece("calendar", THU, 12),
    `<img src="${shot("reminders")}">` + blank([440, 327.500, 790, 80], "#fff") + piece("reminders", NEXT) + [0, 1, 2, 3].map((i) => piece("reminders-after", [453, 327.500 + 60 * i, 760, 60])).join("") + COUNTS.map((c) => piece("reminders-after", c)).join("")]);
  const RING = 2 * Math.PI * 134, PART = 228 / 360;
  const timer = page(WALL.timer, [`<img src="${shot("timer")}"><svg style="left:456px;top:250px" width="300" height="300" viewBox="-150 -150 300 300"><circle r="146" fill="#F4F7FF"/><circle r="134" fill="none" stroke="#DADFF5" stroke-width="12"/><circle class="arc" r="134" fill="none" stroke="#EE5596" stroke-width="12" stroke-linecap="round" transform="rotate(-90)"/><text text-anchor="middle" y="21.500" font-family="Gabarito" font-weight="800" font-size="63" letter-spacing="-.6" fill="${INK}"></text></svg>`]);
  const arc = timer.e.querySelector(".arc");
  const phone = (n, wall) => { const e = el("page phone", `<img src="${shot(n)}">`); e.style.borderColor = wall; return e; };
  const time = (x, y, size, w, bg, weight = 800) => `<rect x="${x - w / 2}" y="${y - size * 0.5}" width="${w}" height="${size}" fill="${bg}"/><text x="${x}" y="${y + size * 0.35}" text-anchor="middle" font-family="Gabarito" font-weight="${weight}" font-size="${size}" fill="${INK}"></text>`;
  const over = (e, h) => { e.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 646 ${h}" style="position:absolute;left:0;top:0;width:100%">${h === 1398 ? time(323, 668, 105, 290, "#F4F7FF") + time(488, 1183.5, 28, 78, "#fff", 700) : time(480, 1214.5, 28, 74, "#E9EEFD", 700)}</svg>`); return e; };
  timer.s[0].insertAdjacentHTML("beforeend", `<svg style="left:1254px;top:34px" width="46" height="21" viewBox="0 0 46 21"><rect width="46" height="21" fill="#fff"/><text x="23.300" y="15.600" text-anchor="middle" font-family="Geist" font-weight="600" font-size="15" fill="${INK}"></text></svg>`);
  const pTimer = over(phone("timer-iphone", WALL.timer), 1398), pStats = over(phone("timer-android", WALL.timer), 1401), clocks = [timer.e, pTimer, pStats].flatMap((e) => [...e.querySelectorAll("text")]);
  const name = el("", `<img src="assets/brand/ownwing-logo.svg" style="display:block;width:100%">`), name2 = el("", name.innerHTML); // behind the mark: it comes out from under it
  const mark = el("", `<svg xmlns="http://www.w3.org/2000/svg" viewBox="9 19 104 82" style="display:block;width:100%;height:100%"><g transform="translate(-1 0)"><path d="M99.21 36.55L111.16 45.13Q113.37 46.73 111.16 48.32L99.21 56.9Z" fill="#FFC83D"/><path fill-rule="evenodd" d="M15.13 98.94C9.38 98.94 7.61 94.52 11.06 90.09L57.56 30.58A24.78 24.78 0 0 1 101.87 45.84V66.19A32.74 32.74 0 0 1 74.43 98.5V79.47A15.04 15.04 0 0 0 44.34 79.47V98.94ZM86.29 45.84A5.66 5.66 0 0 1 74.96 45.84A5.66 5.66 0 0 1 86.29 45.84Z" fill="${BLUE}"/><circle cx="80.625" cy="45.84" r="5.75" fill="#fff"/></g></svg>`);
  const flying = el("", `<img src="assets/brand/pomodoro.svg" style="display:block;width:100%">`);
  const ask = el("ask", `<div class="in"></div><div class="in"></div><svg class="go" viewBox="0 0 108 108"><circle class="disc" cx="54" cy="54" r="54" fill="${BLUE}"/><path class="up" d="M54 78V32M34 52L54 31L74 52" fill="none" stroke="#fff" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"/><path class="ok" d="M32 56L48 71L77 39" fill="none" stroke="#fff" stroke-width="10" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="70"/></svg><svg class="dots" viewBox="-60 -60 120 120">${[-26, 0, 26].map((x) => `<circle cx="${x}" r="8.500" fill="${INK}"/>`).join("")}</svg><img class="icon" src="assets/brand/pomodoro.svg">`);
  const typed = ask.querySelectorAll(".in"), go = ask.querySelector(".go"), disc = ask.querySelector(".disc"), up = ask.querySelector(".up"), ok = ask.querySelector(".ok"), dots = ask.querySelector(".dots"), icon = ask.querySelector(".icon"), bar = el("cursor");
  const pointer = el("", `<svg width="64" height="72" viewBox="0 0 32 36" style="display:block"><path d="M3 2.500L27 20.500L16.500 22L11 31.500Z" fill="${INK}" stroke="${INK}" stroke-width="3" stroke-linejoin="round"/></svg>`);
  const write = el("write", `<div class="chosen"></div><div class="t"></div><div class="t"></div>`), [chosen, w1, w2] = write.children, caret = el("cursor");
  const cmd = el("cmd", "<s>$ </s>npx ownwing install");

  // ---- lines of title: word by word; a no-break space keeps two words in one move ----
  const line = (text, fs, y, a, z = 99, { gap = 0.075, color = INK } = {}) => { const e = el("line", text.split(" ").map((w) => `<span>${w}</span>`).join(" ")), w = [...e.children]; Object.assign(e.style, { fontSize: fs + "px", top: y - fs / 2 + "px", color });
    return (t) => { if (!show(e, t > a && t < z + 0.4)) return; w.forEach((s, i) => { const p = U(t, a + i * gap, 0.42, out), q = U(t, z + i * 0.015, 0.22, inn); s.style.opacity = (p * (1 - q)).toFixed(3); s.style.transform = `translateY(${(((1 - p) * 0.42 - q * 0.3) * fs).toFixed(2)}px)`; s.style.filter = p < 1 || q > 0 ? `blur(${(9 * (1 - p) + 8 * q).toFixed(1)}px)` : "none"; }); }; };
  const lines = [line("Your agentic private cloud", 88, 742, B(5), B(5.72)), line("Just ask.", 176, 330, B(10.6), B(11.92)), line("Missing an app?", 156, 330, B(17.68), B(18.95)), line("Built for you", 116, 122, B(20.15), B(21.84)),
    line("Private. Agentic. Open\u00a0source.", 128, 520, B(24.5), 99, { gap: BAR / 4 }), line("ownwing.app", 52, 912, B(26))];
  // "Every …": the first word stays, the last one turns
  const EV = { fs: 116, y: 122, a: B(8.25), z: B(10.24), words: [["photo", B(8.25)], ["file", B(9.3)]] }, wd = (s) => (WIDE[s].at(-1) * EV.fs) / 100;
  const ev = el("t", "Every "), roll = el("mask", EV.words.map(([w]) => `<div class="t">${w}</div>`).join("")), evX = path(EV.words.map(([w, a]) => [a, CX - (wd("Every ") + wd(w)) / 2]));
  const every = (t) => { const p = U(t, EV.a, 0.42, out), q = U(t, EV.z, 0.24, inn), on = t > EV.a && q < 1; show(roll, on); if (!show(ev, on)) return; const x = evX(t), y = EV.y - EV.fs / 2 + (1 - p) * 48 - q * 34, o = p * (1 - q), b = 9 * (1 - p) + 8 * q, H = EV.fs * 1.5;
    ev.style.fontSize = EV.fs + "px"; put(ev, x, y, 1, o, b); put(roll, x + wd("Every "), y - EV.fs * 0.25, 1, o, b); Object.assign(roll.style, { width: "700px", height: H + "px" });
    [...roll.children].forEach((e, i) => { const a = EV.words[i][1], z = EV.words[i + 1]?.[1] ?? Infinity; e.style.fontSize = EV.fs + "px"; e.style.transform = `translateY(${(EV.fs * 0.25 + (i ? H * (1 - quick(t - a)) : 0) - H * quick(t - z)).toFixed(2)}px)`; }); };

  // ---- the sentence: [letters shown] of each part, and the cursor in it ----
  const FS = 132, wide = (s, n = s.length) => (WIDE[s][n] * FS) / 100, letters = (t, a, z, n) => Math.round(upTo(t, a, z) * n);
  const Q = "Where did I put that?", OLD = "Look in somebody else’s", NEW = "Ask your own", END = " cloud.";
  const sentence = (t) => { if (!show(write, t < B(4))) { [...write.children].forEach((e) => show(e, false)); return { x: CX }; }
    const y = CY - FS * 0.5; let x, end; [w1, w2].forEach((e) => { e.style.fontSize = FS + "px"; show(e, true); }); show(chosen, false); w1.style.color = INK;
    if (t < B(1.56)) { const n = t < B(1.4) ? 3 + letters(t, B(0.04), B(0.74), Q.length - 3) : Q.length - letters(t, B(1.4), B(1.54), Q.length); x = CX - wide(Q, n) / 2; w1.textContent = Q.slice(0, n); w2.textContent = ""; put(w1, x, y); end = x + wide(Q, n); }
    else { const all = OLD + END, n = letters(t, B(1.6), B(2.28), all.length), second = t >= B(3.04), m = second ? NEW.slice(0, letters(t, B(3.1), B(3.42), NEW.length)) : OLD.slice(0, n), c = END.slice(0, Math.max(0, n - OLD.length));
      const room = second ? wide(NEW, m.length) + wide(OLD) * (1 - quick(t - B(3.04))) * (m.length ? 0 : 1) : wide(OLD, m.length), total = room + wide(END, c.length);
      x = CX - total / 2; w1.textContent = m; w2.textContent = c; w1.style.color = second ? BLUE : INK; put(w1, x, y); put(w2, x + room, y);
      end = second ? x + wide(NEW, m.length) + (m.length ? 0 : room / 2) : x + total;
      if (!second) { const k = upTo(t, B(2.66), B(2.84), io); if (show(chosen, k > 0)) { const W = wide(OLD) * k; put(chosen, x + wide(OLD) - W, y - 8); Object.assign(chosen.style, { width: W + "px", height: FS * 1.16 + "px" }); end = mix(end, x + wide(OLD) - W, U(t, B(2.62), 0.06)); } } }
    // it closes into the cursor, which goes to the middle
    const shut = upTo(t, B(3.72), B(3.93), io), mid = upTo(t, B(3.76), B(3.97), io), X = mix(end, CX, mid); write.style.clipPath = shut > 0 ? `inset(0 ${((1920 - end) * shut).toFixed(1)}px 0 ${(end * shut).toFixed(1)}px)` : "none"; return { x: X }; };

  // ---- the mark: m pixels to a unit, and where its door is ----
  const DOOR = [58.385 - 9, 80.2 - 19], sized = (e, m, w = 104) => { e.style.width = w * m + "px"; e.style.height = 82 * m + "px"; };
  const first = { m: 4.9, x: CX - 52 * 4.9, y: CY - 41 * 4.9 }, LW = 1040, lock = { m: LW / 334, x: CX - LW / 2, y: 320 }, LW2 = 760, last = { m: LW2 / 334, x: CX - LW2 / 2, y: 190 }, FAR = 104;
  // through the door: d goes from 0 (the logo) to 1 (inside)
  const dive = (from, d) => { const m = from.m * (FAR / from.m) ** d, k = 1 - (from.m / m), sx = from.x + DOOR[0] * from.m, sy = from.y + DOOR[1] * from.m; return { m, dx: mix(sx, CX, cl(k * 1.12)), dy: mix(sy, CY, cl(k * 1.12)) }; };
  const inDoor = (m) => { const room = 30.09 * m * 0.82; return (1500 ** -5 + room ** -5) ** (-1 / 5); };

  // ---- places ----
  const homeCam = paths(["z", "fx", "fy"], [[0, [1, 720, 450]], [B(6.95), [1.95, 500, 560], slow]]), backCam = paths(["z", "fx", "fy"], [[0, [1.95, 500, 590]], [B(22.7), [1, 720, 450], slow]]);
  const wide1 = { x: CX, y: 232 + 487.5, w: 1560, h: 975, rad: 34, bw: 8 }, beside = { x: CX, y: 660, w: 1180, h: 737.5, rad: 30, bw: 7 }, KEYS = ["x", "y", "w", "h", "rad", "bw"], of = (c) => KEYS.map((k) => c[k]);
  const mixBox = (a, b, k) => Object.fromEntries(KEYS.map((q) => [q, mix(a[q], b[q], k)]));
  const tileAt = (c, r) => { const p = place(c, r); return { ...p, rad: p.w * 0.2525, bw: 0 }; };
  const deskCam = paths(["z", "fx", "fy", "cy"], [[0, [1, 720, 450, 540]], [B(12.3), [2.1, 971, 318, 470], slow], [B(13.72), [1, 720, 450, 540], slow], [B(14.56), [1.86, 975, 432, 540], slow], [B(15.66), [1, 720, 450, 540], slow], [B(16.55), [1.5, 833, 372, 470], slow]]);
  const askAt = paths(["x", "y", "w", "h"], [[0, [CX, 620, 14, 150]], [B(10.5), [CX, 620, 1330, 156], glide], [B(12), [CX, 948, 1130, 120], glide], [B(17.5), [CX, 620, 1330, 156], glide], [B(19.02), [CX, CY, 236, 236], glide]]);
  // what is asked: the words, typed from … to, sent, and what comes back, and when
  const ASKS = [["What size are the kitchen shelves?", B(10.9), B(11.62), B(11.88), "82 × 30 cm, from your Kitchen note", B(12.95)], ["Move the design review to Friday", B(13.72), B(14.26), B(14.36), "Done. Friday at 10:00", B(15.27)],
    ["Make reminders from my meeting notes", B(15.74), B(16.28), B(16.38), "Done. Four new reminders", B(17.02)], ["Build me a focus timer", B(17.98), B(18.62), B(18.92), "", Infinity]], LEAVE = [B(13.62), B(15.64), B(17.46), B(19)];
  const press = (t, a) => (t < a ? U(t, a - 0.09, 0.09, inn) : 1 - U(t, a, 0.25, out));

  return (t) => {
    // 0 to 4: the sentence, and the cursor that opens into the mark
    { const s = sentence(t), tall = land(t - B(3.95)), H = mix(FS * 1.12, 82 * first.m, tall), wake = (t * 1.9) % 1 < 0.62 || (t > B(0.04) && t < B(0.8)) || (t > B(1.4) && t < B(2.35)) || (t > B(2.6) && t < B(3.5)) || t > B(3.7);
      put(caret, s.x - 5, CY - H / 2 + 2, 1, t < B(4.02) && wake ? 1 : 0); Object.assign(caret.style, { width: "10px", height: H + "px", borderRadius: "3px" }); }
    // 4 to 6.6: the mark, its name, and in through the door
    const go1 = upTo(t, B(5.76), B(6.66)), d = io(go1), back = 1 - upTo(t, B(23.36), B(24.12), io), first1 = t < B(12), dd = first1 ? d : back, on1 = t >= B(4) && t < B(6.7), on2 = t > B(23.36);
    { const k = glide(t - B(4.5)), from = first1 ? { m: mix(first.m, lock.m, k), x: mix(first.x, lock.x, k), y: mix(first.y, lock.y, k) } : last, c = dive(from, dd); sized(mark, c.m); put(mark, c.dx - DOOR[0] * c.m, c.dy - DOOR[1] * c.m, 1, on1 || on2 ? 1 : 0);
      const slit = first1 ? glide(t - B(4)) : 1; mark.style.clipPath = slit < 0.999 ? `inset(-5% ${((1 - slit) * 50).toFixed(2)}% -5% ${((1 - slit) * 50).toFixed(2)}%)` : "none"; }
    for (const [e, L, W, a, z] of [[name, lock, LW, B(4.6), B(5.72)], [name2, last, LW2, B(24.08), 99]]) { const p = glide(t - a), q = U(t, z, 0.22, inn); e.style.width = W + "px"; put(e, L.x - (1 - p) * 90, L.y, 1, t > a ? cl(p * 1.6) * (1 - q) : 0, 8 * q); e.style.clipPath = `inset(-5% -5% -5% ${(100 * (111 / 334) + (1 - p) * (90 / W) * 100).toFixed(2)}%)`; }
    // Home, twice: on the way in and on the way out
    const inHome = t > B(5.76) && t < B(8.4), outHome = t > B(22) && t < B(24.2); let H = null;
    if (inHome || outHome) { const c = inHome ? homeCam(t) : backCam(t), door = inHome ? 1 - d : 1 - back, m = dive(inHome ? lock : last, dd); H = seen(1500, c.z, c.fx, c.fy);
      if (door > 0.0005) { const w = inDoor(m.m), k = w / 1500; H = { w, h: 937.5 * k, rad: 34 * k, bw: 8 * k, x: m.dx, y: m.dy }; }
      const seenIt = inHome ? U(go1, 0.04, 0.2) : 1 - U(t, B(24), 0.16), leave = inHome ? U(t, B(8.02), 0.24) : 1 - U(t, B(22.1), 0.26); lay(home, H, true, seenIt * (1 - leave)); inside(home, 0, H, { on: inHome }); inside(home, 1, H, { on: outHome });
      home.b[0].forEach((b, i) => { const a = B(6.42) + i * 0.055, r = [...APPS, SEVEN][i], q = land(t - a); at(b, r[0] - 20, r[1] - 4 + (1 - q) * 46, mix(0.7, 1, q) * (i === 0 ? 1 - 0.09 * press(t, B(7.98)) : 1), U(t, a, 0.12)); });
      { const q = glide(t - B(22.18)); at(home.b[1][0], mix(110, 248, q), 602); at(home.b[1][1], 110, 700, 1, U(t, B(22.56), 0.25)); } }
    else show(home.e, false);
    // the pointer comes for Photos
    { const p = H ? place(H, APPS[0]) : { x: 0, y: 0 }, k = upTo(t, B(7.2), B(7.86), io), q = U(t, B(8.06), 0.2); put(pointer, mix(1500, p.x + 6, k), mix(1130, p.y + 10, k) - Math.sin(k * Math.PI) * 60, 1 - 0.14 * press(t, B(7.98)), t > B(7.2) && H ? 1 - q : 0); }
    // 8 to 10.4: the library, the drive
    { const a = B(8), out1 = U(t, B(10.22), 0.42, inn), on = t >= a && out1 < 1, c0 = seen(1500, 1.95, 500, 560), k = glide(t - a), c = mixBox(tileAt(c0, APPS[0]), wide1, k); c.y += out1 * 1000; const turn = glide(t - B(9.25)); const grow = 1 + 0.009 * Math.max(0, t - a); c.w *= grow; c.h *= grow; lib.e.style.background = t < a + 0.25 ? "#FF7FA8" : "#fff"; lib.e.style.borderColor = turn > 0.5 ? WALL.files : WALL.photos; lay(lib, c, on);
      if (on) { inside(lib, 0, c, { dy: -turn, on: turn < 0.999, o: U(t, a + 0.02, 0.2) }); inside(lib, 1, c, { dy: 1 - turn, on: turn > 0 });
        lib.i[0][0].style.display = "block"; lib.b[0].forEach((b, i) => { const s = a + 0.16 + ((i % 6) + Math.floor(i / 6) * 1.6) * 0.05, q = glide(t - s); at(b, GRID[i][0], GRID[i][1] + (1 - q) * 70, mix(0.78, 1, q), U(t, s, 0.16)); });
        lib.b[1].forEach((b, i) => { const s = B(9.25) + 0.12 + ((i % 5) + Math.floor(i / 5) * 1.5) * 0.05, q = glide(t - s); at(b, CARDS[i][0], CARDS[i][1] + (1 - q) * 70, mix(0.86, 1, q), U(t, s, 0.16)); }); } }
    const phones = (l, r, a, z, y) => [[l, -1, 2.1640], [r, 1, 2.1692]].forEach(([e, dir, ratio], i) => { const w = 324, h = (w - 14) * ratio + 14, q = U(t, z + 0.04 * i, 0.4, inn), s = slow(t - a - i * 0.07); if (!show(e, t > a && q < 1)) return; box(e, { x: CX + dir * 640, y: mix(1500, y, s) + q * 1000, w, h, rad: 46 }); e.style.borderWidth = "7px"; });
    phones(pTimer, pStats, B(21.02), B(21.8), 690);
    // 12 to 17.9: the page turns to what is asked, and the thing asked for happens on it
    { const a = B(12.02), z = B(17.46), c1 = deskCam(t), c = seen(1560, c1.z, c1.fx, c1.fy, c1.cy), rise = slow(t - a), q = U(t, z, 0.42, inn), on = t > a && q < 1, T = [glide(t - B(14.4)), glide(t - B(16.42))]; c.y += (1 - rise) * 1150 + q * 1150;
      desk.e.style.borderColor = T[1] > 0.5 ? WALL.reminders : T[0] > 0.5 ? WALL.calendar : WALL.notes; lay(desk, c, on);
      if (on) { [-T[0], 1 - T[0] - T[1], 1 - T[1]].forEach((dy, i) => inside(desk, i, c, { dy, on: Math.abs(dy) < 0.999 }));
        // found: the other notes step back, and the line is marked
        desk.i[0][0].style.opacity = (0.82 * U(t, B(12.42), 0.4) * (1 - U(t, B(13.7), 0.3))).toFixed(3); at(desk.b[0][0], KITCHEN[0], KITCHEN[1]); const m = desk.i[0][1]; Object.assign(m.style, { left: SIZE[0] + "px", top: SIZE[1] + "px", height: SIZE[3] + "px", width: (SIZE[2] * U(t, B(12.78), 0.32, io)).toFixed(2) + "px", opacity: 1 - U(t, B(13.7), 0.3) });
        // moved: the event lifts out of Thursday and lands on Friday
        const up1 = land(t - B(14.86)) * (1 - land(t - B(15.22))), k = upTo(t, B(14.94), B(15.24), io), [ghost, ev1] = desk.b[1]; at(ghost, THU[0], THU[1], 1, t > B(14.84) ? 1 : 0); at(ev1, mix(THU[0], FRI[0], k), THU[1] - Math.sin(k * Math.PI) * 26 - 5 * up1, 1 + 0.09 * up1, 1, 2.2 * Math.sin(k * Math.PI));
        // made: four reminders, one after the other
        const [next, ...R] = desk.b[2], rows = R.slice(0, 4).map((_, i) => glide(t - B(16.7 + i * 0.085))); at(next, NEXT[0], NEXT[1] + 240 * glide(t - B(16.56))); rows.forEach((g, i) => at(R[i], 453, 327.5 + 60 * i + (1 - g) * 24, 1, cl(g * 1.4))); R.slice(4).forEach((e, i) => at(e, COUNTS[i][0], COUNTS[i][1], 1, U(t, B(17), 0.15))); } }
    // 10.5 to 20: the box
    { const c = askAt(t), z = B(20.02), on = t > B(10.48) && t < z + 0.05, tileK = glide(t - B(19.02)), n = LEAVE.filter((x) => t >= x).length, now = Math.min(n, 3), [S, a, b, sent, back, when] = ASKS[now], squash = ASKS.reduce((v, x) => v + press(t, x[3]), 0); if (on) { box(ask, { ...c, rad: mix(c.h / 2, c.h * 0.2525, tileK) }); ask.style.background = SOFT; ask.style.boxShadow = t > B(12) && t < B(17.95) ? "0 0 0 12px #fff" : "none"; } show(ask, on);
      const small = c.h / 156, fs = 62 * small, left = 62 * small, some = letters(t, a, b, S.length), done = glide(t - when), gone = U(t, LEAVE[3], 0.12), O = U(t, B(10.68), 0.2) * (1 - gone) * (now < 3 ? 1 - U(t, LEAVE[now] - 0.14, 0.14) : 1);
      if (on) { typed[0].textContent = S.slice(0, some); typed[1].textContent = back; typed.forEach((e, i) => { e.style.fontSize = fs + "px"; e.style.marginTop = -fs / 2 + "px"; e.style.transform = `translate(${left}px,${((i ? 1 - done : -done) * c.h).toFixed(2)}px)`; e.style.opacity = i ? (done > 0 ? O : 0) : O; });
        const g = 108 * small, sc = land(t - B(10.72)) * (1 - 0.16 * squash) * (1 - gone), fine = done > 0.5; Object.assign(go.style, { width: g + "px", height: g + "px", right: (c.h - g) / 2 + "px", top: (c.h - g) / 2 + "px", transform: `scale(${sc.toFixed(4)})` }); disc.setAttribute("fill", fine ? DONE : BLUE); up.style.opacity = fine ? 0 : 1; ok.style.strokeDashoffset = 70 * (1 - U(t, when + 0.14, 0.3, out)); ok.style.opacity = fine ? 1 : 0; }
      const X = c.x - c.w / 2 + left + (WIDE[S][some] * fs) / 100 + 5, typing = t > a - 0.05 && t < b + 0.05; put(bar, X, c.y - fs * 0.6, 1, on && O > 0.5 && done < 0.02 && t < sent && t > B(10.78) && (typing || (t * 1.9) % 1 < 0.62) ? 1 : 0); Object.assign(bar.style, { width: "5px", height: fs * 1.2 + "px", borderRadius: "2px" });
      // it thinks, then it is a logo
      const th = U(t, B(19.1), 0.15) * (1 - U(t, B(19.62), 0.08)); Object.assign(dots.style, { left: "0", top: "0", width: "100%", height: "100%", opacity: on ? th : 0 }); [...dots.children].forEach((e, i) => e.setAttribute("cy", (-12 * Math.max(0, Math.sin((t - B(19.1)) * ((2 * Math.PI) / (BAR / 2)) - i * 0.7))).toFixed(2)));
      const q = quick(t - B(19.62)); Object.assign(icon.style, { left: "0", top: "0", width: "100%", height: "100%", transform: `translateY(${((1 - q) * 101).toFixed(2)}%)`, visibility: on && t > B(19.62) ? "visible" : "hidden" }); }
    // 20 to 22.3: the app it made, and home it goes
    { const a = B(20), on = t >= a && t < B(22), c0 = { ...askAt(a), rad: 236 * 0.2525, bw: 0 }, c = mixBox(mixBox(c0, wide1, glide(t - a)), beside, glide(t - B(21))), z = B(22), grow = 1 + 0.009 * Math.max(0, t - a) * (1 - glide(t - B(21))); c.w *= grow; c.h *= grow; lay(timer, c, on);
      if (on) inside(timer, 0, c, { o: U(t, a, 0.2) }); timer.e.style.background = t < a + 0.16 ? "#EE5596" : "#fff";
      const s = Math.max(0, 43 - Math.floor(Math.max(0, t - B(20.6)))); clocks.forEach((c) => { c.textContent = `15:${String(s).padStart(2, "0")}`; }); arc.setAttribute("stroke-dasharray", `${(RING * PART * U(t, B(20.12), 1.1, (u) => 1 - (1 - u) ** 4)).toFixed(2)} 2000`);
      // it closes into its logo, and the logo flies to its place at Home
      if (t >= z && t < B(24.2)) { const D = 0.24, sh = io(cl((t - z) / D)), S = 300, m = mixBox({ ...c }, { x: CX, y: 620, w: S, h: S, rad: S * 0.2525, bw: 0 }, sh), f0 = z + 0.2, k = io(cl((t - f0) / 0.66)), after = Math.max(0, t - f0 - 0.66);
        lay(timer, m, t < z + D); timer.e.style.background = "#EE5596"; inside(timer, 0, m, { o: 1 - U(t, z, 0.14) });
        const to = H ? place(H, SEVEN) : { x: CX, y: 620, w: S }, w = mix(S, to.w, k), pop = 0.06 * Math.exp(-after * 9) * Math.sin(after * 22), o = k > 0.99 && H ? parseFloat(home.e.style.opacity) : U(t, z + 0.12, 0.12);
        flying.style.width = w + "px"; put(flying, mix(CX, to.x, k) - w / 2, mix(620, to.y, k) - w / 2 - Math.sin(k * Math.PI) * 50, 1 + pop, o); } else show(flying, false); }
    // titles, and the end
    lines.forEach((f) => f(t)); every(t);
    { const a = B(25.5), k = glide(t - a); if (show(cmd, t > a)) { box(cmd, { x: CX, y: 744 + (1 - k) * 60, w: 960, h: 128, rad: 64 }); cmd.style.opacity = U(t, a, 0.2); } }
  };
};
