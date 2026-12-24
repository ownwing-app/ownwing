// What every part of the film shares: when a word is said, the brand's spring, titles, devices, drawings.
// Everything is a tween on the part's own paused timeline, so any frame can be drawn on its own.
window.Film = (() => {
  const P = window.PLAN, F = Flock;
  const norm = (t) => t.toLowerCase().replace(/[^\p{L}\p{N}'’-]/gu, "").replace(/^['’]+/, "");
  // the second a word starts (edge 0) or ends (edge 1) in the film; a missing word stops the film, not the timing
  const word = (line, w, nth = 1, edge = 0) => {
    let n = 0;
    for (const [t, a, b] of P.vo[line].words) if (norm(t) === norm(w) && ++n === nth) return edge ? b : a;
    throw new Error(`"${w}" #${nth} isn't said in ${line}: ${P.vo[line].words.map((x) => x[0]).join(" ")}`);
  };
  // the brand's spring: 0.5 s, bounce 0.42 (docs/brand/system/tokens.mjs). A tween with it lasts LAND
  const zeta = 0.58, w0 = (2 * Math.PI) / 0.5, wd = w0 * Math.sqrt(1 - zeta * zeta), LAND = 0.95;
  const land = (u) => (u <= 0 ? 0 : u >= 1 ? 1 : 1 - Math.exp(-zeta * w0 * u * LAND) * (Math.cos(wd * u * LAND) + ((zeta * w0) / wd) * Math.sin(wd * u * LAND)));
  const svg = (inner, attrs = 'viewBox="0 0 1920 1080" class="art"') => `<svg xmlns="http://www.w3.org/2000/svg" aria-hidden="true" ${attrs}>${inner}</svg>`;
  const put = (x, y, z, draw, flip = 1) => `<g transform="translate(${x} ${y}) scale(${flip} 1)">${F.size(z, draw)}</g>`;
  const g = (cls, inner) => `<g class="${cls}">${inner}</g>`;
  const icon = (app, h = 120) => svg(F.icon(app), `viewBox="0 0 120 120" width="${h}" height="${h}"`);
  const laptop = (cls, src, x, y, w) => `<div class="laptop ${cls}" style="left:${x}px;top:${y}px;width:${w}px"><div class="scr"><img src="assets/shots/${src}" alt=""></div><div class="base"></div></div>`;
  const phone = (cls, src, x, y, w) => `<div class="phone ${cls}" style="left:${x}px;top:${y}px;width:${w}px"><img src="assets/shots/${src}" alt=""></div>`;
  const say = (cls, lines, x, y, st = "") => `<div class="say ${cls}" style="left:${x}px;top:${y}px;${st}" data-layout-allow-overflow>${[].concat(lines).map((l) => `<span class="ln">${l.split(" ").map((w) => `<span class="m"><span class="w">${w}</span></span>`).join(" ")}</span>`).join("")}</div>`;

  // a part: build(its box, tools) fills it and adds tweens; times come from at(line, word), in the part's own seconds
  const part = (id, build) => {
    const { at: t0, len } = P.parts[id], box = document.querySelector(`[data-composition-id="${id}"] .part`) ?? document.querySelector(".part");
    const tl = gsap.timeline({ paused: true }), $ = (s) => [...box.querySelectorAll(s)];
    const at = (line, w, o = {}) => Math.max(0, word(line, w, o.nth, o.edge) - t0 + (o.plus ?? 0));
    const tip = (sel, t, out, stagger = 0.07) => { const w = $(sel + " .w"); gsap.set(w, { opacity: 0 }); tl.set(w, { opacity: 1, stagger }, Math.max(0, t - 0.08));
      tl.fromTo(w, { yPercent: 130, rotation: 7 }, { yPercent: 0, rotation: 0, duration: 0.55, ease: "power4.out", stagger }, Math.max(0, t - 0.08));
      if (out != null) tl.to(w, { yPercent: -130, duration: 0.26, ease: "power3.in", stagger: 0.025 }, out).set(w, { opacity: 0 }, out + 0.26 + 0.025 * w.length); };
    // lands on the spring from (x, y); opacity is only a switch, things don't fade in
    const lands = (sel, t, from = { y: 200 }, o = {}) => { const els = $(sel), { duration = LAND, ease = land, stagger = 0.08 } = o;
      els.forEach((e, i) => { const s = Math.max(0, t + i * stagger); tl.set(e, { opacity: 1 }, s); tl.fromTo(e, from, { ...Object.fromEntries(Object.keys(from).map((k) => [k, k.startsWith("scale") ? 1 : 0])), duration, ease }, s); if (s > 0) gsap.set(e, { opacity: 0 }); }); };
    const pop = (sel, t, o = {}) => lands(sel, t, { scale: 0.3 }, o);
    const leaves = (sel, t, to = { y: -1200 }, o = {}) => tl.to($(sel), { ...to, duration: 0.42, ease: "power3.in", stagger: 0.03, ...o }, t);
    // a bird that is alive: a small nod on its feet, never a loop on a title or a screen
    const nod = (sel, t, n = 6, every = 0.62, deg = 2.2) => $(sel).forEach((e, i) => tl.fromTo(e, { rotation: 0, svgOrigin: "0 0" }, { rotation: i % 2 ? -deg : deg, duration: every / 2, repeat: n * 2 - 1, yoyo: true, ease: "sine.inOut" }, t + i * 0.11));
    const blink = (sel, times) => times.forEach((t) => $(sel + " .eye").forEach((e) => tl.fromTo(e, { scaleY: 1 }, { scaleY: 0.1, transformOrigin: "50% 50%", duration: 0.07, repeat: 1, yoyo: true, ease: "none", immediateRender: false }, t)));
    build({ box, tl, $, at, tip, lands, pop, leaves, nod, blink, len, F });
    tl.set({}, {}, len);
    (window.__timelines = window.__timelines || {})[id] = tl;
  };
  return { part, svg, put, g, icon, laptop, phone, say, land, LAND, F };
})();
