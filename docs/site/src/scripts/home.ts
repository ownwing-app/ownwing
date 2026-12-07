// The home page's motion (src/pages/index.astro), with GSAP and ScrollTrigger.
// Two modes from gsap.matchMedia: with motion, every screen size pins and scrubs the same scenes
// (a phone's layouts are in the page's CSS); with reduced motion, every layout stays as the HTML
// draws it. Nothing is hidden before a script shows it: the page reads without this file.
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { SplitText } from "gsap/SplitText";

gsap.registerPlugin(ScrollTrigger, SplitText);
ScrollTrigger.config({ ignoreMobileResize: true });

const $ = <T extends Element = HTMLElement>(s: string, root: ParentNode = document) => root.querySelector<T>(s)!;
const $$ = <T extends Element = HTMLElement>(s: string, root: ParentNode = document) => [...root.querySelectorAll<T>(s)];

// an element's box in its stage's coordinates, from layout alone (transforms left out), so a
// refresh mid-animation measures the same places
function box(el: HTMLElement, stage: HTMLElement) {
  let x = 0, y = 0;
  for (let n: HTMLElement | null = el; n && n !== stage; n = n.offsetParent as HTMLElement | null) {
    x += n.offsetLeft;
    y += n.offsetTop;
  }
  return { x, y, w: el.offsetWidth, h: el.offsetHeight };
}



// ── 0 the gate ──────────────────────────────────────────────────────────────────────────────────
// A dark door with the brand's keyhole (the page's inline script shows it before the first paint).
// A light comes on behind it and pours through; the first scroll, tap or key dives through it: the
// keyhole grows past the screen's corners, the light fades and the hero arrives. One canvas draws
// it, in layers: the door (lit around the keyhole), its plate, the beam (half resolution, so it is
// soft), the dust in it, the keyhole (a cut, an overexposed core, a rim, a bloom), a vignette.
// Resolves as the hero shows through, so the hero's own entrance plays then.

// the keyhole in OwnWing's mark (docs/brand/ownwing-mark.svg), in units of its head's radius,
// centred on the head: x from -1 to 1, y from -1.03 to 2.78
const KEYHOLE: [string, ...number[]][] = [["M", 0.7264, 2.7067], ["C", 0.7976, 2.6651, 0.8894, 2.5599, 0.9302, 2.4735], ["C", 1.004, 2.3181, 1.0027, 2.3109, 0.7663, 1.5927], ["L", 0.5281, 0.8691], ["L", 0.6879, 0.7285], ["C", 1.1921, 0.2856, 1.0672, -0.5773, 0.4542, -0.8862], ["C", 0.2222, -1.0031, 0.031, -1.0268, -0.23, -0.9717], ["C", -0.419, -0.9314, -0.5076, -0.8782, -0.6935, -0.6928], ["C", -0.8789, -0.507, -0.9321, -0.4183, -0.9724, -0.2293], ["C", -1.0517, 0.145, -0.9635, 0.432, -0.6769, 0.7312], ["L", -0.5193, 0.8959], ["L", -0.7266, 1.5215], ["C", -0.9483, 2.1914, -0.9778, 2.4358, -0.8547, 2.5872], ["C", -0.7159, 2.7573, -0.6147, 2.7806, -0.0003, 2.782], ["C", 0.4842, 2.7829, 0.6216, 2.769, 0.7264, 2.7067], ["Z"]];
const keyholePath = () => {
  const p = new Path2D();
  for (const [c, ...n] of KEYHOLE) {
    if (c === "M") p.moveTo(n[0], n[1]);
    else if (c === "L") p.lineTo(n[0], n[1]);
    else if (c === "C") p.bezierCurveTo(n[0], n[1], n[2], n[3], n[4], n[5]);
    else p.closePath();
  }
  return p;
};

function gate(): Promise<void> {
  const html = document.documentElement;
  const el = document.querySelector<HTMLElement>("[data-gate]");
  if (!el || !html.classList.contains("gated")) return Promise.resolve();
  const canvas = $<HTMLCanvasElement>("[data-gate-canvas]", el), wrap = $("[data-key-wrap]", el);
  const line = $("[data-gate-line]", el), hint = $("[data-gate-hint]", el);
  const ctx = canvas.getContext("2d")!;
  const beamCanvas = document.createElement("canvas");
  const bctx = beamCanvas.getContext("2d")!;
  const hole = keyholePath();
  const LIGHT = "205 222 255";

  // L: the light behind the door; beam, dust: how far they have come; R: the head's radius (the
  // zoom); fill: the light inside the keyhole (fades to the hero); cut: the keyhole shows the page
  const st = { L: 0, beam: 0, dust: 0, R: 0, fill: 1, cut: 0, sheen: -2, out: 0 };
  let W = 0, H = 0, dpr = 1, cx = 0, cy = 0, R0 = 0;
  let zooming = false;
  // what doesn't change from frame to frame is drawn once, at the keyhole's resting size, and only
  // scaled while you go through: the plate (with its shadow), the light on the door and the plate
  // with the bloom around the keyhole, and the vignette. Each frame draws just the beam, the dust
  // and the keyhole itself.
  const layer = () => document.createElement("canvas");
  const plateLayer = layer(), lightLayer = layer(), vigLayer = layer();
  const paint = () => {
    for (const c of [plateLayer, lightLayer, vigLayer]) { c.width = W * dpr; c.height = H * dpr; }
    const R = R0;
    // the plate: a rounded square, as the app icons are drawn
    const side = 5.4 * R, px = cx - side / 2, py = cy + 0.88 * R - side / 2;
    const plate = new Path2D(); plate.roundRect(px, py, side, side, side * 0.235);
    let g = plateLayer.getContext("2d")!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    const face = g.createLinearGradient(0, py, 0, py + side);
    face.addColorStop(0, "rgb(38 39 46)"); face.addColorStop(1, "rgb(20 20 25)");
    g.save(); g.shadowColor = "rgb(0 0 0 / 0.7)"; g.shadowBlur = 0.9 * R * dpr; g.shadowOffsetY = 0.35 * R * dpr;
    g.fillStyle = face; g.fill(plate); g.restore();
    g.strokeStyle = "rgb(255 255 255 / 0.08)"; g.lineWidth = 1; g.stroke(plate);
    // the light: on the door around it, on the plate below it, and blooming past its edges
    g = lightLayer.getContext("2d")!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.globalCompositeOperation = "lighter";
    const wall = g.createRadialGradient(cx, cy + R, 0, cx, cy + R, Math.max(14 * R, Math.min(W, H) * 0.7));
    wall.addColorStop(0, `rgb(150 175 235 / 0.16)`); wall.addColorStop(0.4, `rgb(120 145 210 / 0.05)`); wall.addColorStop(1, "rgb(0 0 0 / 0)");
    g.fillStyle = wall; g.fillRect(0, 0, W, H);
    const spill = g.createRadialGradient(cx, cy + 1.2 * R, 0, cx, cy + 1.2 * R, 2.9 * R);
    spill.addColorStop(0, `rgb(${LIGHT} / 0.2)`); spill.addColorStop(1, `rgb(${LIGHT} / 0)`);
    g.fillStyle = spill; g.fill(plate);
    g.save(); g.translate(cx, cy); g.scale(R, R);
    g.shadowColor = `rgb(${LIGHT} / 0.9)`;
    for (const blur of [0.5, 1.6, 4]) { g.shadowBlur = blur * R * dpr; g.fillStyle = `rgb(${LIGHT} / 0.18)`; g.fill(hole); }
    g.restore();
    // the vignette: the room's corners stay dark
    g = vigLayer.getContext("2d")!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    const vig = g.createRadialGradient(W / 2, H / 2, Math.min(W, H) * 0.35, W / 2, H / 2, Math.hypot(W, H) * 0.6);
    vig.addColorStop(0, "rgb(0 0 0 / 0)"); vig.addColorStop(1, "rgb(0 0 0 / 0.55)");
    g.fillStyle = vig; g.fillRect(0, 0, W, H);
  };
  const measure = () => {
    dpr = Math.min(devicePixelRatio || 1, 2);
    W = innerWidth; H = innerHeight;
    canvas.width = W * dpr; canvas.height = H * dpr;
    beamCanvas.width = Math.ceil(W / 2); beamCanvas.height = Math.ceil(H / 2);
    const r = wrap.getBoundingClientRect();
    R0 = r.width / 2;
    cx = r.left + R0;
    cy = r.top + 1.03 * R0;
    if (!zooming) st.R = R0;
    paint();
  };

  // dust: specks in the beam, each at u (0 at the keyhole, 1 at the floor) and v (across it)
  const motes = Array.from({ length: 90 }, () => ({
    u: Math.random(), v: Math.random() * 2 - 1, size: 0.5 + Math.random() * 1.6,
    du: (Math.random() - 0.35) * 0.012, dv: (Math.random() - 0.5) * 0.02, tw: Math.random() * 6.28, ts: 0.6 + Math.random() * 1.8,
  }));
  const sprite = document.createElement("canvas");
  sprite.width = sprite.height = 32;
  {
    const g = sprite.getContext("2d")!, rg = g.createRadialGradient(16, 16, 0, 16, 16, 16);
    rg.addColorStop(0, "rgb(255 255 255 / 1)"); rg.addColorStop(0.35, "rgb(225 235 255 / 0.5)"); rg.addColorStop(1, "rgb(225 235 255 / 0)");
    g.fillStyle = rg; g.fillRect(0, 0, 32, 32);
  }

  // the beam: from the slot's foot to the floor, a soft shaft and a few rays that shimmer
  const rays = Array.from({ length: 9 }, (_, k) => ({ at: (k / 8) * 2 - 1 + (Math.random() - 0.5) * 0.15, w: 0.04 + Math.random() * 0.09, a: 0.5 + Math.random() * 0.5, sp: 0.3 + Math.random() * 0.9, ph: Math.random() * 6.28 }));
  const drawBeam = (t: number, R: number, k: number) => {
    const bw = beamCanvas.width, bh = beamCanvas.height, s = 0.5;
    bctx.setTransform(1, 0, 0, 1, 0, 0);
    bctx.clearRect(0, 0, bw, bh);
    const oy = (cy + 2.72 * R) * s, ox = cx * s, top = 0.62 * R * s, len = (H * s - oy) * st.beam, bottom = Math.max(W * 0.42, 6 * R) * s;
    if (len <= 1) return;
    const spread = (u: number) => top + (bottom - top) * u;
    bctx.globalCompositeOperation = "lighter";
    const shaft = bctx.createLinearGradient(0, oy, 0, oy + len);
    shaft.addColorStop(0, `rgb(${LIGHT} / ${0.42 * k})`); shaft.addColorStop(0.35, `rgb(${LIGHT} / ${0.13 * k})`); shaft.addColorStop(1, `rgb(${LIGHT} / 0)`);
    bctx.fillStyle = shaft;
    bctx.beginPath(); bctx.moveTo(ox - top, oy); bctx.lineTo(ox + top, oy); bctx.lineTo(ox + spread(1), oy + len); bctx.lineTo(ox - spread(1), oy + len); bctx.fill();
    for (const r of rays) {
      const a = r.a * (0.55 + 0.45 * Math.sin(t * r.sp + r.ph)) * 0.22 * k;
      const g = bctx.createLinearGradient(0, oy, 0, oy + len);
      g.addColorStop(0, `rgb(255 255 255 / ${a})`); g.addColorStop(0.6, `rgb(${LIGHT} / ${a * 0.25})`); g.addColorStop(1, `rgb(${LIGHT} / 0)`);
      bctx.fillStyle = g;
      const x0 = ox + r.at * top * 0.8, x1 = ox + r.at * spread(1), hw0 = r.w * top, hw1 = r.w * spread(1);
      bctx.beginPath(); bctx.moveTo(x0 - hw0, oy); bctx.lineTo(x0 + hw0, oy); bctx.lineTo(x1 + hw1, oy + len); bctx.lineTo(x1 - hw1, oy + len); bctx.fill();
    }
    // where it meets the floor: a long pool of light
    const py = oy + len * 0.92, pr = spread(0.92) * 1.1;
    bctx.save(); bctx.translate(ox, py); bctx.scale(1, 0.22);
    const pool = bctx.createRadialGradient(0, 0, 0, 0, 0, pr);
    pool.addColorStop(0, `rgb(${LIGHT} / ${0.2 * k * st.beam})`); pool.addColorStop(1, `rgb(${LIGHT} / 0)`);
    bctx.fillStyle = pool; bctx.fillRect(-pr, -pr, pr * 2, pr * 2); bctx.restore();
  };

  let last = performance.now();
  const frame = () => {
    const now = performance.now(), dt = Math.min(0.05, (now - last) / 1000), t = now / 1000;
    last = now;
    const { L, R } = st, k = L * (1 - st.out), z = R / R0;
    // a layer drawn at the resting size, scaled about the keyhole's head by the zoom
    const scaled = (c: HTMLCanvasElement) => {
      ctx.setTransform(dpr * z, 0, 0, dpr * z, dpr * cx * (1 - z), dpr * cy * (1 - z));
      ctx.drawImage(c, 0, 0, W, H);
    };
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.globalCompositeOperation = "source-over";
    ctx.globalAlpha = 1;
    ctx.fillStyle = "#0b0b0e"; ctx.fillRect(0, 0, W, H);
    // the plate melts into the dark as you go through; the light comes and goes with L
    if (st.out < 1) { ctx.globalAlpha = 1 - st.out; scaled(plateLayer); }
    if (k > 0.005) { ctx.globalCompositeOperation = "lighter"; ctx.globalAlpha = k; scaled(lightLayer); }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.globalAlpha = 1;
    // the beam (soft: drawn at half size, then stretched) and the dust in it
    if (st.beam > 0 && k > 0.005) {
      drawBeam(t, R, k);
      ctx.globalCompositeOperation = "lighter";
      ctx.drawImage(beamCanvas, 0, 0, W, H);
      const oy = cy + 2.72 * R, top = 0.62 * R, bottom = Math.max(W * 0.42, 6 * R), len = (H - oy) * st.beam;
      for (const m of motes) {
        m.u += m.du * dt * 6; m.v += m.dv * dt * 3; m.tw += m.ts * dt;
        if (m.u > 1 || m.u < 0) { m.u = m.u > 1 ? 0 : 1; m.v = Math.random() * 2 - 1; }
        if (Math.abs(m.v) > 1) m.dv = -m.dv;
        const y = oy + m.u * len, x = cx + m.v * (top + (bottom - top) * m.u) * 0.85;
        const a = st.dust * k * Math.pow(1 - m.u, 0.8) * (0.35 + 0.65 * Math.max(0, Math.sin(m.tw)));
        if (a < 0.01) continue;
        const sz = m.size * (1 + m.u * 1.8) * 4;
        ctx.globalAlpha = a; ctx.drawImage(sprite, x - sz / 2, y - sz / 2, sz, sz);
      }
      ctx.globalAlpha = 1;
    }
    // the keyhole, at the head's centre, R units to one
    ctx.save();
    ctx.translate(cx, cy); ctx.scale(R, R);
    if (st.cut) { ctx.globalCompositeOperation = "destination-out"; ctx.fillStyle = "#000"; ctx.fill(hole); }
    ctx.globalCompositeOperation = "source-over";
    if (!st.cut) { ctx.fillStyle = "#050507"; ctx.fill(hole); }
    const light = Math.min(1, L) * st.fill;
    if (light > 0) {
      ctx.save();
      ctx.clip(hole);
      const core = ctx.createRadialGradient(0, 0.2, 0, 0, 0.6, 3.2);
      core.addColorStop(0, `rgb(255 255 255 / ${light})`); core.addColorStop(0.45, `rgb(240 245 255 / ${light})`); core.addColorStop(1, `rgb(${LIGHT} / ${light})`);
      ctx.fillStyle = core; ctx.fillRect(-1.2, -1.2, 2.4, 4.2);
      // the door's thickness: the top of the opening in its own shadow
      const depth = ctx.createLinearGradient(0, -1.05, 0, -0.35);
      depth.addColorStop(0, `rgb(20 24 40 / ${0.55 * light * (1 - st.out)})`); depth.addColorStop(1, "rgb(20 24 40 / 0)");
      ctx.fillStyle = depth; ctx.fillRect(-1.2, -1.2, 2.4, 1);
      // a glint crossing it now and then
      if (st.sheen > -1.6 && st.sheen < 1.6) {
        const g = ctx.createLinearGradient(st.sheen - 0.5, -1, st.sheen + 0.5, 1);
        g.addColorStop(0, "rgb(255 255 255 / 0)"); g.addColorStop(0.5, `rgb(255 255 255 / ${0.7 * light})`); g.addColorStop(1, "rgb(255 255 255 / 0)");
        ctx.globalCompositeOperation = "lighter"; ctx.fillStyle = g; ctx.fillRect(-1.2, -1.2, 2.4, 4.2);
      }
      ctx.restore();
    }
    // its rim, crisp where the light catches the cut edge
    if (k > 0.01) {
      ctx.globalCompositeOperation = "lighter";
      ctx.lineWidth = 1.2 / R; ctx.strokeStyle = `rgb(255 255 255 / ${0.6 * k})`; ctx.stroke(hole);
    }
    ctx.restore();
    if (st.out < 1) { ctx.globalCompositeOperation = "source-over"; ctx.globalAlpha = 1 - st.out; ctx.drawImage(vigLayer, 0, 0, W, H); ctx.globalAlpha = 1; }
    // the gate's own dark stands in until the first frame is drawn; then the canvas is the dark
    if (!drawn) { drawn = true; el.style.background = "transparent"; }
  };
  let drawn = false;
  measure();
  gsap.ticker.add(frame);
  const resize = () => measure();
  addEventListener("resize", resize);

  // on load: the light behind the door flickers on, floods the keyhole, then pours out
  const knock = gsap.timeline({ delay: 0.35 })
    .to(st, { keyframes: [{ L: 0.06, duration: 0.5 }, { L: 0.5, duration: 0.05 }, { L: 0.1, duration: 0.12 }, { L: 0.8, duration: 0.05 }, { L: 0.25, duration: 0.14 }, { L: 1, duration: 0.45, ease: "power2.out" }] }, 0)
    .to(st, { beam: 1, duration: 2.2, ease: "power3.out" }, 1.0)
    .to(st, { dust: 1, duration: 2, ease: "power1.out" }, 1.4)
    .fromTo(st, { sheen: -1.6 }, { sheen: 1.6, duration: 1.1, ease: "power2.inOut" }, 1.5)
    .from(line, { y: 24, autoAlpha: 0, duration: 1.2, ease: "expo.out" }, 1.8)
    .from(hint, { autoAlpha: 0, y: 8, duration: 0.8 }, 2.6);
  // while it waits, a glint crosses the keyhole now and then
  const idle = gsap.timeline({ repeat: -1, repeatDelay: 2.6, delay: 4 }).fromTo(st, { sheen: -1.6 }, { sheen: 1.6, duration: 1.2, ease: "power2.inOut" });

  return new Promise((resolve) => {
    let opened = false;
    const keys = new Set([" ", "ArrowDown", "PageDown", "End", "Enter", "Tab"]);
    const onKey = (e: KeyboardEvent) => { if (keys.has(e.key)) open(e); };
    const off = () => {
      removeEventListener("wheel", open);
      removeEventListener("touchmove", open);
      removeEventListener("keydown", onKey);
      el.removeEventListener("click", open);
    };
    async function open(e?: Event) {
      if (e?.cancelable) e.preventDefault();
      if (opened) return;
      opened = true;
      off();
      idle.kill();
      knock.timeScale(5);
      await knock;
      // through: the head grows past the screen's farthest corner
      zooming = true;
      const far = Math.max(Math.hypot(cx, cy), Math.hypot(W - cx, cy), Math.hypot(cx, H - cy), Math.hypot(W - cx, H - cy));
      const stage = $("[data-stage]");
      gsap.timeline({
        onComplete: () => {
          gsap.ticker.remove(frame);
          removeEventListener("resize", resize);
          el.remove();
          html.classList.remove("gated");
          gsap.set(stage, { clearProps: "scale" });
          ScrollTrigger.refresh();
        },
      })
        .to([line, hint], { autoAlpha: 0, y: -12, duration: 0.35, ease: "power2.in" }, 0)
        .to(st, { out: 1, duration: 0.8, ease: "power2.in" }, 0)
        .set(st, { cut: 1 }, 0.05)
        .to(st, { R: far * 1.08, duration: 1.55, ease: "expo.in" }, 0.05)
        // the hero comes up to meet you as you pass through
        .fromTo(stage, { scale: 1.18 }, { scale: 1, duration: 1.1, ease: "expo.out" }, 1.25)
        .call(resolve, [], 1.35)
        .to(st, { fill: 0, duration: 0.55, ease: "power1.out" }, 1.35);
    }
    addEventListener("wheel", open, { passive: false });
    addEventListener("touchmove", open, { passive: false });
    addEventListener("keydown", onKey);
    el.addEventListener("click", open);
  });
}

// ── 1 hero ───────────────────────────────────────────────────────────────────────────────────────

function intro() {
  gsap.from("[data-split] .ln > span", { yPercent: 115, rotate: 4, duration: 1.2, ease: "expo.out", stagger: 0.1, delay: 0.1 });
  gsap.from("[data-rise]", { y: 28, autoAlpha: 0, duration: 1, ease: "expo.out", stagger: 0.12, delay: 0.55 });
  gsap.from(".tile-p", {
    scale: 0,
    rotate: () => gsap.utils.random(-120, 120),
    duration: 1.4,
    ease: "elastic.out(1, 0.55)",
    stagger: { each: 0.07, from: "random" },
    delay: 0.3,
  });
}

function floatTiles() {
  $$(".tile").forEach((el, i) =>
    gsap.to(el, {
      y: gsap.utils.random(-16, 16),
      rotate: gsap.utils.random(-7, 7),
      duration: gsap.utils.random(2.4, 4.2),
      ease: "sine.inOut",
      yoyo: true,
      repeat: -1,
      delay: i * 0.15,
    }),
  );
}

// the tiles lean away from the pointer, and scatter from it when it comes close
function pointerTiles() {
  const tiles = $$(".tile-s").map((s, i) => {
    const p = $(".tile-p", s);
    return { s, x: gsap.quickTo(p, "x", { duration: 0.9, ease: "power3" }), y: gsap.quickTo(p, "y", { duration: 0.9, ease: "power3" }), depth: 14 + (i % 4) * 10 };
  });
  const move = (e: PointerEvent) => {
    if (scrollY > innerHeight) return;
    const nx = e.clientX / innerWidth - 0.5, ny = e.clientY / innerHeight - 0.5;
    tiles.forEach((t) => {
      const r = t.s.getBoundingClientRect();
      const dx = r.left + r.width / 2 - e.clientX, dy = r.top + r.height / 2 - e.clientY;
      const d = Math.hypot(dx, dy) || 1;
      const push = Math.max(0, 1 - d / 240) * 90;
      t.x(-nx * t.depth * 2 + (dx / d) * push);
      t.y(-ny * t.depth * 2 + (dy / d) * push);
    });
  };
  addEventListener("pointermove", move, { passive: true });
  return () => removeEventListener("pointermove", move);
}

// scroll: the headline lifts away and every tile flies into its place in one launcher
function heroFlight() {
  const stage = $("[data-stage]");
  const tl = gsap.timeline({
    scrollTrigger: pinned("[data-hero]", HOLD.hero),
  });
  tl.addLabel("top", 0).to("[data-hero-copy]", { yPercent: -30, autoAlpha: 0, scale: 0.92, ease: "power2.in", duration: 0.45 }, 0)
    .to("[data-dock]", { autoAlpha: 1, duration: 0.25 }, 0.35)
    .from(".dock-grid", { scale: 0.7, rotate: -4, ease: "power3.out", duration: 0.55 }, 0.35)
    .from(".dock-label", { y: 40, autoAlpha: 0, duration: 0.3 }, 0.7)
    .addLabel("dock", 1)
    .to({}, { duration: 0.3 }); // the assembled launcher holds
  $$(".tile-s").forEach((el, i) => {
    const slot = $(`[data-slot="${el.dataset.tile}"]`);
    const to = () => {
      const a = box(el, stage), b = box(slot, stage);
      return { x: b.x + b.w / 2 - (a.x + a.w / 2), y: b.y + b.h / 2 - (a.y + a.h / 2), s: b.w / a.w };
    };
    tl.to(el, { x: () => to().x, y: () => to().y, scale: () => to().s, rotate: 0, ease: "power3.inOut", duration: 0.65 }, 0.08 + (i % 4) * 0.05);
  });
  tl.addLabel("end");
}

// ── the introduction video, the story, the still sections ───────────────────────────────────────

// the video's frame grows to its full size as it comes up
function introGrow() {
  gsap.fromTo("[data-intro]", { scale: 0.84, y: 48 }, {
    scale: 1, y: 0, ease: "none",
    scrollTrigger: { trigger: "[data-intro]", start: "top bottom", end: "top 30%", scrub: true },
  });
}

// the story. As it comes up, each of the three apps' piles of plumbing stacks itself; pinned, the
// piles fall into OwnWing's slab, the three apps drop onto it and six more land beside them
function storyPinned() {
  const stage = $("[data-plumb]");
  const base = $("[data-base]");
  const blocks = $$("[data-blk]");
  const pileApps = $$("[data-pile-app]");
  const slots = $$("[data-slot]");
  const slotImg = (id: string) => $(`[data-slot="${id}"] img`);
  const others = slots.filter((s) => !s.classList.contains("piled"));

  // the piles build themselves, bottom block first, as the section scrolls in
  gsap.timeline({ scrollTrigger: { trigger: "[data-story]", start: "top 85%", end: "top 15%", scrub: 0.8 } })
    // (on the blocks' <li> and the apps' wrappers: the pinned scene below moves what is inside them,
    // so a scrub still catching up here can never put back a block the slab has taken)
    .from($$(".blocks > li", stage).reverse(), { y: -90, autoAlpha: 0, rotate: () => gsap.utils.random(-20, 20), ease: "bounce.out", duration: 0.5, stagger: 0.04 }, 0)
    .from($$("[data-pile-in]", stage), { y: -60, autoAlpha: 0, scale: 0.6, ease: "back.out(2)", duration: 0.4, stagger: 0.06 }, 0.55);

  const tl = gsap.timeline({
    scrollTrigger: pinned("[data-story]", HOLD.story),
  });
  tl.addLabel("piles", 0);
  // the finished row and slab wait hidden; the piled apps' places stay empty until they land
  tl.fromTo([base, ...others], { autoAlpha: 0 }, { autoAlpha: 0, duration: 0.01 }, 0)
    .fromTo(piled().map(slotImg), { autoAlpha: 0 }, { autoAlpha: 0, duration: 0.01 }, 0)
    .fromTo($$("[data-slot].piled span"), { autoAlpha: 0 }, { autoAlpha: 0, duration: 0.01 }, 0);
  tl.to("[data-say=before]", { autoAlpha: 0, y: -16, duration: 0.25 }, 0.2)
    .fromTo(base, { y: 64, scale: 0.94 }, { autoAlpha: 1, y: 0, scale: 1, ease: "power3.out", duration: 0.45 }, 0.25);
  // each block falls into its piece of the slab, the bottom of every pile first
  blocks.forEach((el) => {
    const chip = $(`[data-chip="${el.dataset.blk}"]`, base);
    const li = el.parentElement!;
    const row = [...li.parentElement!.children].indexOf(li);
    const to = () => {
      const a = box(el, stage), b = box(chip, stage);
      return { x: b.x + b.w / 2 - (a.x + a.w / 2), y: b.y + b.h / 2 - (a.y + a.h / 2), sx: b.w / a.w, sy: b.h / a.h };
    };
    const at = 0.45 + (5 - row) * 0.06 + gsap.utils.random(0, 0.05);
    tl.to(el, { x: () => to().x, y: () => to().y, scaleX: () => to().sx, scaleY: () => to().sy, rotate: 0, ease: "power2.in", duration: 0.45 }, at)
      .to(el, { autoAlpha: 0, duration: 0.06 }, at + 0.42);
  });
  $$("[data-chip]", base).forEach((c, i) => tl.fromTo(c, { scale: 1 }, { scale: 1.1, yoyo: true, repeat: 1, duration: 0.07, immediateRender: false }, 0.9 + i * 0.03));
  // the three apps drop onto the slab, into their places in the row
  pileApps.forEach((el, i) => {
    const slot = slotImg(el.dataset.pileApp!);
    const to = () => {
      const a = box(el, stage), b = box(slot, stage);
      return { x: b.x + b.w / 2 - (a.x + a.w / 2), y: b.y + b.h / 2 - (a.y + a.h / 2), s: b.w / a.w };
    };
    const at = 1.05 + i * 0.06;
    tl.to(el, { x: () => to().x, y: () => to().y, scale: () => to().s, ease: "power3.inOut", duration: 0.45 }, at)
      .to(el, { autoAlpha: 0, duration: 0.01 }, at + 0.45)
      .to(slot, { autoAlpha: 1, duration: 0.01 }, at + 0.45);
  });
  tl.to($$("[data-slot].piled span"), { autoAlpha: 1, duration: 0.2 }, 1.5);
  // and six more land beside them, from the middle out
  tl.fromTo(others, { y: -120, scale: 0.4, rotate: () => gsap.utils.random(-30, 30) }, {
    autoAlpha: 1, y: 0, scale: 1, rotate: 0, ease: "back.out(1.8)", duration: 0.45,
    stagger: { each: 0.07, from: "center" },
  }, 1.5);
  tl.fromTo("[data-say=after]", { autoAlpha: 0, y: 16 }, { autoAlpha: 1, y: 0, duration: 0.3 }, 1.9)
    .addLabel("slab", 2.2)
    .to({}, { duration: 0.3 })
    .addLabel("end");
}
const piled = () => $$("[data-pile-app]").map((el) => el.dataset.pileApp!);

// the still sections: titles rise out of their lines, cards follow in a wave
function reveals() {
  $$("[data-reveal]").forEach((h) =>
    SplitText.create(h, {
      type: "lines", mask: "lines", autoSplit: true,
      onSplit: (self) => gsap.from(self.lines, { yPercent: 110, duration: 1.1, ease: "expo.out", stagger: 0.08, scrollTrigger: { trigger: h, start: "top 88%" } }),
    }),
  );
  $$("[data-cards]").forEach((list) =>
    gsap.from(list.children, { y: 56, autoAlpha: 0, duration: 1, ease: "expo.out", stagger: 0.07, scrollTrigger: { trigger: list, start: "top 85%" } }),
  );
}

// ── 2 every device ───────────────────────────────────────────────────────────────────────────────

const steps = () => $$("[data-screen]").slice(1).map((el) => el.dataset.screen!);

function devicesPinned() {
  const screens = $$("[data-screen]");
  const caps = $$("[data-cap]");
  const pscreens = $$(".pscreen");
  gsap.set(screens.slice(1), { clipPath: (_: number, el: HTMLElement) => `circle(0% at ${el.style.getPropertyValue("--at")})` });
  gsap.set(caps.slice(1), { autoAlpha: 0, y: 48 });
  gsap.set(pscreens, { autoAlpha: 0, scale: 0.5, transformOrigin: "50% 40%" });

  const tl = gsap.timeline({
    scrollTrigger: pinned("[data-devices]", HOLD.devices),
  });
  const fill = (id: string, at: number, duration: number) => tl.fromTo(`[data-step="${id}"]`, { "--p": 0 }, { "--p": 1, ease: "none", duration }, at);
  tl.addLabel("in", 0); // every scene has a moment at its very start, so scrolling back up can leave it
  fill("launcher", 0, 1.2);
  tl.from("[data-web]", { yPercent: 18, rotateX: 22, scale: 0.86, transformPerspective: 1400, transformOrigin: "50% 100%", ease: "power3.out", duration: 0.8 }, 0)
    .from("[data-phone]", { xPercent: 60, yPercent: 30, rotate: 14, autoAlpha: 0, ease: "back.out(1.4)", duration: 0.8 }, 0.15)
    .from("[data-cap=launcher] > *", { y: 40, autoAlpha: 0, stagger: 0.1, duration: 0.5 }, 0.1)
    .addLabel("launcher", 1.05);

  let t = 1.2;
  steps().forEach((id, k) => {
    const prev = k === 0 ? "launcher" : steps()[k - 1];
    const row = $(`[data-devices] [data-row="${id}"] .hl`);
    tl.to(row, { opacity: 1, duration: 0.2 }, t)
      .to(`[data-screen="${id}"]`, { clipPath: (_: number, el: HTMLElement) => `circle(150% at ${el.style.getPropertyValue("--at")})`, ease: "power2.inOut", duration: 0.8 }, t + 0.1)
      .to(`[data-pscreen="${id}"]`, { autoAlpha: 1, scale: 1, zIndex: k + 1, ease: "power3.out", duration: 0.6 }, t + 0.2)
      .to(`[data-cap="${prev}"]`, { autoAlpha: 0, y: -48, duration: 0.4 }, t)
      .to(`[data-cap="${id}"]`, { autoAlpha: 1, y: 0, duration: 0.5 }, t + 0.3)
      .to(row, { opacity: 0, duration: 0.2 }, t + 0.5)
      .to(`[data-addr="${prev}"]`, { opacity: 0, duration: 0.15 }, t + 0.1)
      .to(`[data-addr="${id}"]`, { opacity: 1, duration: 0.15 }, t + 0.25);
    fill(id, t, k === steps().length - 1 ? 2.8 : 1.9);
    // the old screen leaves once the new one covers it, so the hub never shows through
    if (k > 0) tl.set(`[data-pscreen="${prev}"]`, { autoAlpha: 0 }, t + 0.8);
    tl.addLabel(id, t + 0.95); // the app open on both devices, its caption in
    t += 1.9; // each app stays open a while before the next one
  });
  tl.to({}, { duration: 0.4 }).addLabel("end");
}

// ── 3 make your own ──────────────────────────────────────────────────────────────────────────────

const PALETTE: [string, string][] = [
  ["#3DD6C4", "#0E9E8E"], ["#FF86BE", "#E5407E"], ["#FFB25B", "#F2780C"],
  ["#5AC8FA", "#0A84FF"], ["#9BE15D", "#4CAF2A"], ["#A4AEBD", "#5E6878"],
];
const KNOWN: Record<string, string> = { recipes: "/demo/recipes.svg", chores: "/demo/chores.svg", notes: "/marks/notes.svg" };
const slug = (s: string) => s.toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 20) || "my-app";

function tileFor(name: string) {
  const id = slug(name);
  if (KNOWN[id]) return Object.assign(document.createElement("img"), { src: KNOWN[id], alt: "", className: "app-icon" });
  const el = document.createElement("span");
  const [c1, c2] = PALETTE[[...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % PALETTE.length];
  el.className = "app-icon made-tile";
  el.style.setProperty("--c1", c1);
  el.style.setProperty("--c2", c2);
  el.textContent = name.trim().charAt(0).toUpperCase();
  return el;
}

function make(mode: "scrub" | "still") {
  const animated = mode !== "still";
  const form = $<HTMLFormElement>("[data-idea]");
  const input = $<HTMLInputElement>("#idea");
  const grid = $("[data-make] [data-shelf-grid]");
  const rows = $('[data-make] [data-ios-list="ext"]');
  const made = $("[data-made]");
  const madeCmd = $("[data-made-cmd]");
  const ticks = $$("li", made);
  const section = $("[data-make]");
  const ideas: string[] = JSON.parse(input.dataset.ideas ?? "[]");
  let touched = false;
  // the flight on its way, finished at once when another app is added
  let flight: gsap.core.Timeline | null = null;

  // the placeholder cycles through ideas while nobody is typing
  let n = 0;
  const cycle = animated ? window.setInterval(() => {
    if (document.activeElement === input || input.value) return;
    n = (n + 1) % ideas.length;
    input.placeholder = ideas[n];
  }, 2200) : 0;

  const text = (tag: string, s: string, cls = "") => Object.assign(document.createElement(tag), { textContent: s, className: cls });
  const add = (name: string) => {
    const id = slug(name);
    // the web launcher's cell and the iPhone's row, drawn as the page draws its own (PhoneList)
    const cell = document.createElement("li");
    cell.append(tileFor(name), text("span", name));
    const row = document.createElement("li");
    const title = text("span", name, "ios-t");
    title.append(text("small", "Just added"));
    row.append(text("i", "", "hl"), tileFor(name), title);
    row.insertAdjacentHTML("beforeend", '<svg class="ios-chev" viewBox="0 0 8 14" aria-hidden="true"><path d="M1 1l6 6-6 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>');
    grid.append(cell);
    rows.append(row);
    // Pomodoro and four made apps at most: the oldest made one leaves
    if (grid.children.length > 5) { grid.children[1].remove(); rows.children[1].remove(); }
    madeCmd.textContent = `./ownwing ext new ${id} --ios`;
    if (!animated) return;

    // the fliers live in the section, so they scroll with it if the visitor keeps going; each one
    // lands exactly on its icon, which waits hidden in its place
    const origin = section.getBoundingClientRect();
    const input0 = input.getBoundingClientRect();
    const start = { left: input0.left - origin.left + 24, top: input0.top - origin.top - 96 };
    const flier = (target: Element) => {
      const icon = target.querySelector<HTMLElement>(".app-icon")!;
      const r = icon.getBoundingClientRect();
      const f = tileFor(name) as HTMLElement;
      Object.assign(f.style, { position: "absolute", left: `${start.left}px`, top: `${start.top}px`, width: "88px", height: "88px", fontSize: "38px", zIndex: "5", transformOrigin: "0 0" });
      section.append(f);
      gsap.set(icon, { autoAlpha: 0 });
      const scale = r.width / 88;
      const land = () => { f.remove(); gsap.set(icon, { autoAlpha: 1 }); };
      return gsap.timeline({ onComplete: land })
        .from(f, { scale: 0, rotate: -40, transformOrigin: "50% 50%", duration: 0.6, ease: "back.out(2.4)" })
        .to(f, { rotate: 8, transformOrigin: "50% 50%", duration: 0.12, yoyo: true, repeat: 3, ease: "sine.inOut" })
        .set(f, { transformOrigin: "0 0" })
        .to(f, { x: r.left - origin.left - start.left, y: r.top - origin.top - start.top, scale, duration: 0.9, ease: "power3.inOut" })
        .call(land)
        .fromTo(icon, { scale: 1.25 }, { scale: 1, duration: 0.5, ease: "elastic.out(1, 0.5)", immediateRender: false });
    };
    flight = gsap.timeline({ onComplete: () => { flight = null; } })
      .add(flier(cell), 0)
      .add(flier(row), 0.15)
      .fromTo(ticks, { autoAlpha: 0, x: -10 }, { autoAlpha: 1, x: 0, duration: 0.3, stagger: 0.3, ease: "power2.out" }, 0.5);
  };

  const submit = (e?: Event) => {
    e?.preventDefault();
    flight?.progress(1);
    const name = (input.value || input.placeholder).trim();
    if (!name) return;
    add(name);
    input.value = "";
  };
  form.addEventListener("submit", (e) => { touched = true; submit(e); });
  input.addEventListener("focus", () => (touched = true));

  // Recipes, drawn in both launchers by the page, is the app the section adds by itself
  const demo = [$("[data-make] [data-demo]"), $('[data-make] [data-ios-list="ext"] [data-row="recipes"]')];
  let st: { kill: () => void } | undefined;
  if (mode === "scrub") st = makeScrub(section, input, demo, () => touched);
  return () => { clearInterval(cycle); st?.kill(); };
}

// the section pins, and the scroll plays the whole addition, forward and back:
// both devices swing in, "Recipes" types itself, the button presses, a tile pops above the input
// and flies onto the web launcher and into the iPhone's list, then the command to make it appears
function makeScrub(section: HTMLElement, input: HTMLInputElement, demo: HTMLElement[], touched: () => boolean) {
  const word = "Recipes";
  const icons = demo.map((d) => $(".app-icon", d));
  const labels = [$("span", demo[0]), $(".ios-t", demo[1])];
  const row = $(".idea-row", section);
  const fliers = icons.map(() => {
    const f = Object.assign(document.createElement("img"), { src: "/demo/recipes.svg", alt: "" });
    Object.assign(f.style, { position: "absolute", left: "0", top: "0", width: "88px", height: "88px", zIndex: "5", pointerEvents: "none" });
    section.append(f);
    return f;
  });
  // centres in the section's coordinates (layout only), so a resize mid-scroll lands the same
  const from = () => { const r = box(row, section); return { x: r.x + r.w - 52, y: r.y - 60 }; };
  const at = (el: HTMLElement) => { const b = box(el, section); return { x: b.x + b.w / 2, y: b.y + b.h / 2, s: b.w / 88 }; };
  const o = { n: 0 };

  // as the section comes up: the words rise and both devices swing in
  const enter = gsap.timeline({
    defaults: { ease: "power2.out" },
    scrollTrigger: { trigger: section, start: "top 85%", end: "top top", scrub: 0.6 },
  });
  enter.from(".make-copy > *", { y: 64, autoAlpha: 0, stagger: 0.08, duration: 0.5 }, 0)
    .from(".shelf-web", { xPercent: 24, rotateY: -28, transformPerspective: 1200, transformOrigin: "100% 50%", autoAlpha: 0, duration: 0.7 }, 0)
    .from(".shelf-phone", { yPercent: 36, rotate: 12, autoAlpha: 0, duration: 0.7, ease: "back.out(1.3)" }, 0.12);

  // pinned: the addition itself
  const type = (to: number, at: number, duration: number) =>
    tl.to(o, { n: to, ease: "none", duration, onUpdate: () => { if (!touched()) input.value = word.slice(0, Math.round(o.n)); } }, at);
  const tl = gsap.timeline({
    scrollTrigger: pinned(section, HOLD.make),
  });
  tl.addLabel("start", 0);
  tl.fromTo([...icons, ...labels, "[data-made] .log-cmd", "[data-made] li"], { autoAlpha: 0 }, { autoAlpha: 0, duration: 0.01 }, 0);
  // the iPhone's row opens as its tile arrives, so the list never shows an empty row
  const rowLi = demo[1];
  const rowH = rowLi.offsetHeight;
  const pad = parseFloat(getComputedStyle(rowLi).paddingTop); // smaller on a phone
  tl.fromTo(rowLi, { height: 0, minHeight: 0, paddingTop: 0, paddingBottom: 0, overflow: "hidden" }, { height: 0, duration: 0.01 }, 0);
  type(word.length, 0.1, 0.7);
  tl.to(".idea .btn", { scale: 0.92, duration: 0.06, yoyo: true, repeat: 1 }, 0.85)
    .fromTo(fliers, {
      autoAlpha: 0, scale: 0, rotate: -50,
      x: () => from().x - 44, y: () => from().y - 44,
    }, { autoAlpha: 1, scale: 1, rotate: 0, duration: 0.35, ease: "back.out(2.2)", stagger: 0.04 }, 0.95)
    .to(fliers, { rotate: 10, duration: 0.07, yoyo: true, repeat: 3, ease: "sine.inOut" }, 1.3);
  type(0, 1.35, 0.2);
  fliers.forEach((f, i) => {
    const land = 1.6 + i * 0.12 + 0.7;
    tl.to(f, { x: () => at(icons[i]).x - 44, y: () => at(icons[i]).y - 44, scale: () => at(icons[i]).s, rotate: 360, duration: 0.7, ease: "power3.inOut" }, 1.6 + i * 0.12)
      .to(f, { autoAlpha: 0, duration: 0.01 }, land)
      .to(icons[i], { autoAlpha: 1, duration: 0.01 }, land)
      .fromTo(icons[i], { scale: 1.3 }, { scale: 1, duration: 0.35, ease: "back.out(3)", immediateRender: false }, land)
      .to(labels[i], { autoAlpha: 1, duration: 0.2 }, land + 0.05);
  });
  tl.to(rowLi, { height: rowH, minHeight: rowH, paddingTop: pad, paddingBottom: pad, duration: 0.35, ease: "power2.out" }, 1.95);
  tl.to("[data-made] .log-cmd", { autoAlpha: 1, duration: 0.2 }, 2.3)
    .fromTo("[data-made] li", { x: -12 }, { autoAlpha: 1, x: 0, duration: 0.2, stagger: 0.18 }, 2.5)
    .addLabel("added", 2.95)
    .to({}, { duration: 0.4 })
    .addLabel("end");
  return { kill: () => { enter.scrollTrigger?.kill(); tl.scrollTrigger?.kill(); fliers.forEach((f) => f.remove()); } };
}

// ── 4 still just folders ─────────────────────────────────────────────────────────────────────────

function folders(mode: "scrub" | "still") {
  const layers = $("[data-pics]").parentElement!;
  const pics = $$<HTMLImageElement>("[data-pic]");
  const switches = $$<HTMLButtonElement>(".flip-switch [data-view]");
  const press = (view: string) => switches.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.view === view)));

  if (mode === "still") {
    const show = (view: string) => { layers.dataset.view = view; press(view); };
    switches.forEach((b) => b.addEventListener("click", () => show(b.dataset.view!)));
    return () => {};
  }

  // every photo flies to its thumbnail in the file list, and the list's names come in behind
  const tl = gsap.timeline({ defaults: { ease: "power2.inOut" } });
  pics.forEach((img, i) => {
    const thumb = $(`[data-thumb="${img.dataset.pic}"]`);
    const to = () => {
      const a = box(img, layers), b = box(thumb, layers);
      return { x: b.x - a.x, y: b.y - a.y, s: b.w / a.w };
    };
    tl.to(img, { x: () => to().x, y: () => to().y, scale: () => to().s, rotate: () => gsap.utils.random(-25, 25), borderRadius: 18, duration: 0.6 }, i * 0.035)
      .to(img, { rotate: 0, duration: 0.25 }, ">-0.1");
  });
  tl.to("[data-rows]", { opacity: 1, duration: 0.3 }, 0.35).from("[data-rows] .fname, [data-rows] .fsize", { x: 24, autoAlpha: 0, stagger: 0.015, duration: 0.3 }, 0.45);
  tl.addLabel("grid", 0).addLabel("list").to({}, { duration: 0.25 }).addLabel("end"); // the list holds a moment

  {
    const st = ScrollTrigger.create({
      ...pinned("[data-folders]", HOLD.folders), animation: tl,
      onUpdate: (s) => press(s.progress > 0.5 ? "list" : "grid"),
    });
    const jump = (view: string) => scrollTo({ top: view === "list" ? st.end - 2 : st.start + 2, behavior: "smooth" });
    switches.forEach((b) => b.addEventListener("click", () => jump(b.dataset.view!)));
  }
  return () => {};
}

// ── 5 start ──────────────────────────────────────────────────────────────────────────────────────

function finale() {
  gsap.fromTo("[data-panel]", { scale: 0.9, borderRadius: "120px 120px 0px 0px" }, {
    scale: 1, borderRadius: "48px 48px 0px 0px", ease: "none",
    scrollTrigger: { trigger: "[data-start]", start: "top bottom", end: "top 20%", scrub: true },
  });

  const type = $("[data-type]");
  const word = type.textContent ?? "";
  type.textContent = "";
  const o = { n: 0 };
  gsap.to(o, {
    n: word.length, duration: word.length * 0.07, ease: "none",
    onUpdate: () => (type.textContent = word.slice(0, Math.round(o.n))),
    scrollTrigger: { trigger: "[data-typed]", start: "top 80%", toggleActions: "play none none none" },
  });
  gsap.from(".start-inner > :not([data-typed])", { y: 32, autoAlpha: 0, stagger: 0.1, duration: 0.9, ease: "expo.out", scrollTrigger: { trigger: ".start-inner", start: "top 75%" } });

  // the two streams run opposite ways; scrolling flings them faster
  const loops = $$("[data-stream]").map((s) => {
    const dir = Number(s.dataset.stream);
    return gsap.fromTo($(".track", s), { xPercent: dir > 0 ? 0 : -50 }, { xPercent: dir > 0 ? -50 : 0, duration: 38, ease: "none", repeat: -1 });
  });
  const st = ScrollTrigger.create({
    trigger: "[data-start]", start: "top bottom", end: "bottom top",
    onUpdate: (s) => {
      const boost = 1 + Math.min(14, Math.abs(s.getVelocity()) / 120);
      loops.forEach((l) => {
        l.timeScale(boost);
        gsap.to(l, { timeScale: 1, duration: 1.2, ease: "power2.out", overwrite: true });
      });
    },
  });
  return () => st.kill();
}

// ── the modes ───────────────────────────────────────────────────────────────────────────────────
// (last: the functions above use constants that must exist before the first mode runs)

// the pinned scenes: how long each one holds the screen (in screen heights), and how closely the
// picture follows the scroll (seconds to catch up: low, so it never trails behind the finger).
const SCRUB = 0.5;
const HOLD = { hero: "+=110%", story: "+=150%", devices: "+=260%", make: "+=170%", folders: "+=130%" };
// Each scene comes to rest on its labelled moments: let go of the scroll between two and it glides
// on to the next one in the direction you were going, one moment per flick (inertia off). Only inside a pin: the still sections and the
// space between scenes scroll freely (snapping a whole page fights trackpads, keys and readers).
const SNAP = { snapTo: "labelsDirectional", inertia: false, duration: { min: 0.2, max: 0.6 }, delay: 0.06, ease: "power2.inOut" } as const;
// one pinned scene's ScrollTrigger: pinned at the top, scrubbed, snapping; anticipatePin pins a
// frame early so a fast scroll doesn't jump past the start
function pinned(trigger: string | Element, end: string) {
  return { trigger, start: "top top", end, scrub: SCRUB, pin: true, anticipatePin: 1, invalidateOnRefresh: true, snap: SNAP };
}

const mm = gsap.matchMedia();
mm.add(
  {
    full: "(prefers-reduced-motion: no-preference)",
    still: "(prefers-reduced-motion: reduce)",
    // a mouse: the hero's tiles follow it (a finger has nothing to follow)
    hover: "(hover: hover) and (pointer: fine)",
  },
  (ctx) => {
    const { full, still, hover } = ctx.conditions as Record<string, boolean>;
    const cleanups: (() => void)[] = [];
    document.documentElement.classList.toggle("motion", full);

    if (full) {
      void gate().then(intro);
      floatTiles();
      if (hover) cleanups.push(pointerTiles());
      heroFlight();
      introGrow();
      storyPinned();
      devicesPinned();
      reveals();
    } else {
      // reduced motion: one still picture of an app, open on both devices
      gsap.set($$("[data-screen]").filter((s) => s.dataset.screen !== "photos"), { autoAlpha: 0 });
      gsap.set($$(".pscreen").filter((s) => s.dataset.pscreen !== "photos"), { autoAlpha: 0 });
      gsap.set($$("[data-addr]"), { opacity: (_: number, el: HTMLElement) => (el.dataset.addr === "photos" ? 1 : 0) });
    }
    // in page order: ScrollTrigger measures each pin after the ones above it
    cleanups.push(make(full ? "scrub" : "still"));
    cleanups.push(folders(full ? "scrub" : "still"));
    if (full) cleanups.push(finale());

    return () => {
      cleanups.forEach((c) => c());
      document.documentElement.classList.remove("motion");
    };
  },
);
addEventListener("load", () => ScrollTrigger.refresh());
