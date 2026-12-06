// Self-drawing line icons for product-motion films (load after engine.js).
//
// One style for every drawing (references/icons.md): 24-unit grid, 2-unit ink stroke, round caps and joins, ONE accent
// fill in a motif colour. Each icon draws itself on stroke by stroke (stroke-dashoffset over pathLength 1), then its
// accent grows from its own centre on the snappy spring. Icons live OUTSIDE captured app components: never replace the
// product's own icons.
//
// API
//   E.icon(parent, name, px, id)            → a centred stage wrapper .cc > .ci > svg (append to a shot)
//   E.iconInline(name, px, css)             → an inline <svg> (inside a chip or a line of type)
//   E.drawIcon(el, f, t0, dur = 9, gap = 2) → draw-on at frame f (strokes over `dur` frames, `gap` apart); returns the
//                                             frame the accent starts
//   E.addIcon(name, { c, acc, d })          → register a new icon: c = accent index (0..3) or hex, acc = SVG markup
//                                             of the accent shape(s), d = array of stroke path strings
//   E.pathIcon(parent, { d, viewBox, px, stroke, id }) → an outline-only icon from a public-domain path (e.g. one
//                                             fleur-de-lis taken unchanged from Wikimedia's Flag_of_Quebec.svg);
//                                             draw it with E.drawIcon. Stroke ≈ 1.3/24 of the icon height when 2
//                                             units fills the counters in.
(function () {
  const acc = (c) => (typeof c === "number" ? E.MOTIF[c % E.MOTIF.length] : c);
  // c: 0 = first motif colour (Poly magma) … 3 = fourth (Poly ciel)
  const I = (E.ICONS = {
    thermometer: { c: 0, acc: '<circle cx="12" cy="17.6" r="2.5"/><rect class="merc" x="11.1" y="15" width="1.8" height="1" rx=".9"/>',
      d: ["M10 14V4.5a2 2 0 0 1 4 0V14a4.2 4.2 0 1 1-4 0Z", "M16.5 6h2", "M16.5 9h2", "M16.5 12h2"] },
    building: { c: 0, acc: '<path d="M15 9h3a1 1 0 0 1 1 1v11h-4Z"/>',
      d: ["M5 21V5a1 1 0 0 1 1-1h8a1 1 0 0 1 1 1v16", "M15 9h3a1 1 0 0 1 1 1v11", "M3 21h18", "M8 8h1", "M11 8h1", "M8 12h1", "M11 12h1", "M8 16h1", "M11 16h1"] },
    pylon: { c: 1, acc: '<path d="M19.6 12.4 17.7 15.4h1.8l-.8 3.1 2.7-3.8h-1.8l.8-2.3Z"/>',
      d: ["M12 3 7.5 21", "M12 3l4.5 18", "M5 7h14", "M7.2 11h9.6", "M9.4 7 12 11l2.6-4", "M8.8 15.5h6.4", "M5 7v2", "M19 7v2"] },
    tree: { c: 2, acc: '<circle cx="12" cy="9" r="5.5"/>',
      d: ["M12 3.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11Z", "M12 14.5V21", "M12 17.5l2.4-2.4", "M5 21h14", "M4 21v-5h3v5"] },
    health: { c: 3, acc: '<path d="M10 7.5h4v3h3v3h-3v3h-4v-3H7v-3h3Z"/>',
      d: ["M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Z", "M10 7.5h4v3h3v3h-3v3h-4v-3H7v-3h3Z"] },
    envelope: { c: 0, acc: '<circle cx="19.5" cy="5.5" r="2.8"/>',
      d: ["M4 6h14.5M21 9.5V18a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1", "M3.5 7 12 13l6.3-4.4"] },
    calendar: { c: 1, acc: '<rect class="day" x="7" y="13" width="3.6" height="3.6" rx=".6"/>',
      d: ["M5 5h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z", "M4 10h16", "M8 3v4", "M16 3v4"] },
    list: { c: 0, acc: '<rect x="2.8" y="3.8" width="6.6" height="5.4" rx="1"/>',
      d: ["M4 6.5l1.5 1.5L8.5 5", "M4 12.5l1.5 1.5 3-3", "M4 18.5l1.5 1.5 3-3", "M11.5 6.5H20", "M11.5 12.5H20", "M11.5 18.5H20"] },
    search: { c: 3, acc: '<circle cx="11" cy="11" r="3.4"/>', d: ["M11 4a7 7 0 1 1 0 14 7 7 0 0 1 0-14Z", "M16 16l4.5 4.5"] },
    pen: { c: 1, acc: '<path d="M5 15.2V19h3.8Z"/>', d: ["M15.5 4.5l4 4L9 19H5v-4Z", "M13.5 6.5l4 4", "M13 21h7"] },
    check: { c: 2, acc: '<circle cx="12" cy="12" r="9"/>', d: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18Z", "M8 12.4l2.8 2.8 5.2-5.6"] },
    document: { c: 1, acc: '<path d="M14 3v4h4Z"/>', d: ["M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7Z", "M14 3v4h4", "M9 12h6", "M9 15.5h6", "M9 19h3.5"] },
    link: { c: 2, acc: '<circle cx="12" cy="12" r="1.9"/>',
      d: ["M10 14a4.5 4.5 0 0 0 6.4 0l3.2-3.2a4.5 4.5 0 0 0-6.4-6.4l-1 1", "M14 10a4.5 4.5 0 0 0-6.4 0l-3.2 3.2a4.5 4.5 0 0 0 6.4 6.4l1-1"] },
    people: { c: 3, acc: '<circle cx="9" cy="8" r="3.5"/>',
      d: ["M9 4.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7Z", "M3 20v-1a6 6 0 0 1 12 0v1", "M16 4.6a3.5 3.5 0 0 1 0 6.8", "M21 20v-1a6 6 0 0 0-3.5-5.5"] },
    chair: { c: 3, acc: '<path d="M5 11h14a1 1 0 0 1 1 1v3H4v-3a1 1 0 0 1 1-1Z"/>',
      d: ["M7 11V5a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v6", "M5 11h14a1 1 0 0 1 1 1v3H4v-3a1 1 0 0 1 1-1Z", "M6 15v6", "M18 15v6"] },
    target: { c: 0, acc: '<circle cx="12" cy="12" r="2.6"/>',
      d: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18Z", "M12 7a5 5 0 1 1 0 10 5 5 0 0 1 0-10Z", "M12 1.5v3", "M12 19.5v3", "M1.5 12h3", "M19.5 12h3"] },
    pair: { c: 1, acc: '<circle cx="17" cy="7" r="2.6"/>',
      d: ["M7 4.4a2.6 2.6 0 1 1 0 5.2 2.6 2.6 0 0 1 0-5.2Z", "M17 4.4a2.6 2.6 0 1 1 0 5.2 2.6 2.6 0 0 1 0-5.2Z", "M2.5 20v-1.5a4.5 4.5 0 0 1 9 0V20", "M12.5 20v-1.5a4.5 4.5 0 0 1 9 0V20", "M9.8 12.5h4.4"] },
    bridge: { c: 2, acc: '<path d="M2.5 20.5V9.5h5v11Z"/>', d: ["M2.5 20.5V9.5h5v11", "M16.5 20.5V9.5h5v11", "M7.5 13.5a4.5 4.5 0 0 1 9 0", "M7.5 15.5h9", "M1 20.5h22"] },
    globe: { c: 3, acc: '<circle cx="15.2" cy="8.6" r="1.9"/>',
      d: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18Z", "M12 3a3.8 9 0 0 1 0 18 3.8 9 0 0 1 0-18Z", "M3 12h18", "M4.6 7.5h14.8", "M4.6 16.5h14.8"] },
    prof: { c: 0, acc: '<path d="M12 2.6 20.5 6 12 9.4 3.5 6Z"/>',
      d: ["M12 2.6 20.5 6 12 9.4 3.5 6Z", "M7.6 7.8v2.6c2.6 1.4 6.2 1.4 8.8 0V7.8", "M19.6 6.4v4.2", "M12 10.6a3.4 3.4 0 1 1 0 6.8 3.4 3.4 0 0 1 0-6.8Z", "M5 22.5v-.6a7 7 0 0 1 14 0v.6"] },
    evidence: { c: 2, acc: '<circle cx="17" cy="17" r="4.6"/>',
      d: ["M8.5 2.5h7l3 3v6", "M5 6h8l3 3v4", "M5 6v15h7", "M8 11h5", "M8 14h3", "M17 12.4a4.6 4.6 0 1 1 0 9.2 4.6 4.6 0 0 1 0-9.2Z", "M15 17.1l1.4 1.4 2.6-2.8"] },
    download: { c: 2, acc: '<circle cx="12" cy="15" r="2.4"/>', d: ["M12 3v12", "M7.5 10.5 12 15l4.5-4.5", "M4 17v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3"] },
  });
  E.addIcon = (name, def) => { I[name] = def; };
  const NS = "http://www.w3.org/2000/svg";
  // an icon in a centred stage wrapper (.cc > .ci > svg), px square; the shot positions .cc with E.tf
  E.icon = (parent, name, px, id) => {
    const def = I[name];
    if (!def) throw new Error(`no icon ${name}`);
    const cc = document.createElement("div"); cc.className = "cc ico-cc"; if (id) cc.id = id;
    const ci = document.createElement("div"); ci.className = "ci"; cc.appendChild(ci);
    const strokes = def.d.flatMap((d) => d.split(/(?=M)/)).map((d) => `<path class="s" pathLength="1" d="${d.trim()}"/>`).join("");
    ci.innerHTML = `<svg class="ico" viewBox="0 0 24 24" width="${px}" height="${px}" xmlns="${NS}"><g class="acc" fill="${acc(def.c)}" style="transform-box:fill-box;transform-origin:center">${def.acc}</g>`
      + `<g fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="1 1">${strokes}</g></svg>`;
    if (parent) parent.appendChild(cc);
    return cc;
  };
  E.iconInline = (name, px, css) => { const cc = E.icon(null, name, px), svg = cc.querySelector("svg"); svg.style.cssText = `display:inline-block;flex:none;vertical-align:-0.08em;${css || ""}`; return svg; };
  // an outline icon from an arbitrary (public-domain) path: no fill, ink stroke, same draw-on
  E.pathIcon = (parent, o) => {
    const cc = document.createElement("div"); cc.className = "cc ico-cc"; if (o.id) cc.id = o.id;
    const ci = document.createElement("div"); ci.className = "ci"; cc.appendChild(ci);
    const [, , vw, vh] = o.viewBox.split(/[\s,]+/).map(Number), h = o.px, w = (h * vw) / vh;
    ci.innerHTML = `<svg class="ico" viewBox="${o.viewBox}" width="${w.toFixed(1)}" height="${h}" xmlns="${NS}"><g class="acc"></g>`
      + `<g fill="none" stroke="#000" stroke-width="${o.stroke ?? (vh * 1.3) / 24}" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="1 1">`
      + (Array.isArray(o.d) ? o.d : [o.d]).map((d) => `<path class="s" pathLength="1" d="${d}"/>`).join("") + "</g></svg>";
    if (parent) parent.appendChild(cc);
    return cc;
  };
  // draw-on: each stroke over `dur` frames, staggered by `gap`; then the accent grows on the snappy spring
  E.drawIcon = (el, f, t0, dur = 9, gap = 2) => {
    const svg = el.tagName === "svg" ? el : el.querySelector("svg"); if (!svg) return 0;
    const ps = svg.querySelectorAll("path.s");
    ps.forEach((p, i) => { p.style.strokeDashoffset = (1 - E.u(f, t0 + i * gap, t0 + i * gap + dur, "p2io")).toFixed(4); });
    const tA = t0 + (ps.length - 1) * gap + dur * 0.6;
    const a = svg.querySelector(".acc");
    if (a) a.style.transform = `scale(${E.sp(f, tA, "snappy").toFixed(4)})`;
    return tA;
  };
})();
