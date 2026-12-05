// OwnWing launch film, act 2: the tour, every screen an HTML component (assets/js/ui.js) animated piece by piece on
// the narrator's words: S4 Photos, S5 Files, S6 Calendar · Reminders · Contacts, S7 Notes, S8 one sign-in, S9 every
// device. One header ticker (mark + name) is carried from S3 to S8.
(function () {
  const { kf, u, tf, $, $$, lerp, clamp } = E;
  const W = E.W, CUT = E.CUT, LS = E.LS, LE = E.LE, sp = E.spr;
  const typeOver = (el, text, f0, f1, f, seed = 3) => { const k = "_t" + text; if (!el) return; el[k] = el[k] || E.typeTimes(text, f0, f1, { seed }); E.typeInto(el, text, el[k], f); };

  // ---------------- the header ticker ----------------
  const HS = () => E._hs || (E._hs = [[CUT("m05"), "photos", "Photos"], [CUT("m07"), "files", "Files"], [CUT("m11"), "calendar", "Calendar · Reminders · Contacts"],
    [CUT("m12"), "notes", "Notes"], [CUT("m13"), "ownwing", "OwnWing ID"], [CUT("m14") - 10, null, null]]);
  const textW = (t) => { const c = E._tc || (E._tc = document.createElement("canvas").getContext("2d")); c.font = "700 64px Geist"; return c.measureText(t).width - 0.035 * 64 * t.length; };
  E.hdrMarkX = () => -(76 + 22 + textW("Photos")) / 2 + 38;
  E.resets.push((f) => {
    const H = HS(), hd = $("#hd"), slots = [$("#hd-a"), $("#hd-b")];
    if (f < H[0][0] - 1 || f > H[H.length - 1][0] + 16) { hd.style.opacity = "0"; return; }
    hd.style.opacity = "1";
    let k = 0; H.forEach((s, i) => { if (f >= s[0]) k = i; });
    const set = (el, s) => { const img = el.querySelector("img"), src = `assets/marks/${s[1]}.svg`; if (img.getAttribute("src") !== src) img.setAttribute("src", src); E.setText(el.querySelector("span"), s[2]); };
    const p = u(f, H[k][0], H[k][0] + 14, "eo"), q = u(f, H[k][0] - 2, H[k][0] + 10, "ei");
    const cur = slots[k % 2], prev = slots[(k + 1) % 2];
    if (H[k][1]) { set(cur, H[k]); tf(cur, k === 0 ? { o: 1 } : { y: lerp(80, 0, p), o: clamp(p * 2) }); } else tf(cur, { o: 0 });
    if (k > 0 && H[k - 1][1]) { set(prev, H[k - 1]); tf(prev, { y: -80 * q, o: 1 - q, b: q * 5 }); } else tf(prev, { o: 0 });
  });

  // ================= S4 · Photos =================
  E.shot("S4", CUT("m05"), CUT("m07"), (lf, f) => {
    const c0 = CUT("m05"), c1 = CUT("m07"), tF = W("m06", "faces");
    const away = u(f, tF - 10, tF + 6, "ei");                                     // window and phone make room
    E.enter("#ph-win", f, c0 + 2, [-230, 70, 0.88], { from: [0, 700, 0.95], out: tF - 16, outDur: 12, to: [-900, 0] });
    E.rv("#ph-win", f, W("m05", "every") - 2, 1.2);
    E.enter("#ph-phone", f, W("m05", "phone") - 2, [610, 90, 0.92], { from: [0, 900, 1], r: 6, out: tF - 14, outDur: 12, to: [900, 0] });
    const pb = u(f, W("m05", "automatically") - 4, LE("m05") + 20, "p2io");
    const bar = $("#ph-bar"); if (bar) bar.style.width = (pb * 95.1).toFixed(2) + "%";
    E.setText($("#ph-n"), Math.round(1248 * pb).toLocaleString("en-US"));
    E.rv("#ph-phone", f, W("m05", "video") - 2, 1.5);
    void away;
    // m06: the four things Photos does, one card per word, then the disk
    const fade = c1 - 12;
    E.enter("#ph-people", f, tF, [-300, -200, 1], { out: fade, to: [0, -200] }); E.rv("#ph-people", f, tF + 2, 3);
    E.enter("#ph-places", f, W("m06", "places"), [520, -210, 1], { from: [300, 0, 0.9], out: fade, to: [0, -200] }); E.rv("#ph-places", f, W("m06", "places") + 2, 3);
    E.enter("#ph-mem", f, W("m06", "memories"), [-320, 210, 1], { from: [-200, 200, 0.9], r: -3, out: fade, to: [0, 200] });
    E.enter("#ph-album", f, W("m06", "albums"), [450, 190, 1], { from: [200, 200, 0.9], out: fade, to: [0, 200] }); E.rv("#ph-album", f, W("m06", "albums") + 2, 3);
    const fam = $("#ph-album .o-fam"); if (fam) { const p = sp(f, W("m06", "family") - 4); tf(fam, { s: lerp(0.8, 1, p), o: clamp(p * 3) }); }
    E.enter("#ph-disk", f, W("m06", "disk") - 4, [0, 450, 1], { from: [0, 60, 0.8], out: fade, to: [0, 100] });
  });

  // ================= S5 · Files =================
  const FL = () => E._fl || (E._fl = [[CUT("m07"), "Your drive, at home"], [W("m07", "share"), "Share with the family, or a link"], [W("m08", "version"), "Every version kept"],
    [W("m08", "vault"), "The Vault: only you can open it"], [W("m09", "search"), "Search inside your documents"], [W("m09", "ai"), "AI search, on your own hardware"], [CUT("m10"), "Everywhere your files are"]]);
  E.shot("S5", CUT("m07"), CUT("m11"), (lf, f) => {
    const c0 = CUT("m07"), c1 = CUT("m11"), tS = W("m07", "share"), tV = W("m08", "version"), tVa = W("m08", "vault"), tSe = W("m09", "search"), tAi = W("m09", "ai"), tP = CUT("m10");
    // the drive: rows fill one by one; it slides left when the share sheet comes, leaves for search
    const slide = u(f, tS - 8, tS + 10, "p3io");
    E.enter("#fi-win", f, c0 + 2, [lerp(-120, -330, slide), 70, lerp(0.9, 0.82, slide)], { from: [900, 0, 1], out: tSe - 10, to: [-1200, 0] });
    E.rv("#fi-win", f, W("m07", "drive") - 2, 2);
    E.enter("#fi-share", f, tS, [470, 40, 1], { from: [500, 0, 0.9], out: tV - 8, to: [0, -500] }); E.rv("#fi-share", f, tS + 2, 3);
    const lk = $("#fi-share .o-pr:last-child"); if (lk) { const p = sp(f, W("m07", "link") - 4); tf(lk, { s: lerp(0.9, 1, p), o: clamp(p * 3) }); }
    E.enter("#fi-ver", f, tV, [470, 30, 1], { from: [0, 400, 0.9], out: tVa - 8, to: [0, -500] }); E.rv("#fi-ver", f, tV + 2, 3);
    E.enter("#fi-vault", f, tVa, [470, 40, 1], { from: [0, 400, 0.9], out: tSe - 10, to: [0, -500] });
    const un = $("#fi-unlock"); if (un) { const t = W("m08", "prove"); tf(un, { s: kf(f, [[t - 4, 1, "eo"], [t + 4, 1.08, "p3io"], [t + 16, 1]]) }); }
    // search: the query types itself, the result with « simmers » highlighted
    E.enter("#fi-search", f, tSe - 2, [-250, -40, 1], { from: [-300, 0, 0.9], out: tP - 10, to: [-1100, 0] });
    typeOver($("#fi-q"), "simmer", tSe + 2, tSe + 18, f);
    E.rv("#fi-search", f, W("m09", "words") - 2, 2);
    E.enter("#fi-phone", f, tAi - 4, [560, 70, 0.95], { from: [0, 900, 1], r: 6, out: tP - 10, to: [1100, 0] });
    typeOver($("#fi-q2"), "lease for the flat", tAi + 2, W("m09", "mean", 1, 1), f, 5);
    E.rv("#fi-phone", f, W("m09", "mean") + 4, 4);
    // everywhere: Finder, File Explorer, the phones' pickers
    E.enter("#fi-pick", f, tP + 2, [0, 60, 1.35], { from: [0, 300, 0.95], out: c1 - 12, to: [0, -300] });
    const pk = $$("#fi-pick .rv"); const keys = [["finder"], ["explorer"], ["pickers"], ["pickers"]];
    pk.forEach((el, i) => { const t = i === 0 ? tP + 6 : W("m10", keys[i][0]) + (i === 3 ? 6 : 0), p = sp(f, t - 4, "ui"); tf(el, { y: lerp(40, 0, p), s: lerp(0.9, 1, p), o: clamp(p * 3) }); });
    // « under a name of your own »: the OwnWing row in every picker becomes the family's own cloud name
    const tNm = W("m10", "name");
    $$("#fi-pick .fp-n").forEach((el) => E.setText(el, f >= tNm ? "Rivera Cloud" : "OwnWing"));
    E.enter("#fi-dav", f, W("m10", "under") - 2, [0, 330, 1], { from: [0, 60, 0.8], out: c1 - 12, to: [0, 100] });
    // the label chip under the header
    const L = FL(); let k = 0; L.forEach(([t], i) => { if (f >= t - 6) k = i; });
    E.setText($("#fi-txt"), L[k][1]);
    const pc = sp(f, L[k][0] - 6), co = u(f, c1 - 12, c1 - 2, "ei");
    tf($("#fi-chip"), { y: -350, s: lerp(0.85, 1, pc), o: clamp(pc * 3) * (1 - co) });
  });

  // ================= S6 · Calendar, Reminders, Contacts, synced with the phone's own apps =================
  E.shot("S6", CUT("m11"), CUT("m12"), (lf, f) => {
    const c0 = CUT("m11"), c1 = CUT("m12"), tPh = W("m11", "phone");
    E.enter("#ca-win", f, c0 + 2, [-250, 70, 0.86], { from: [900, 0, 1], out: c1 - 12, to: [-900, 0] });
    // the week draws itself: hour lines sweep in, the day columns drop, then the events land
    $$("#ca-win .o-hl").forEach((l, i) => { l.style.transform = `scaleX(${u(f, c0 + i * 0.8, c0 + 14 + i * 0.8, "p3io").toFixed(3)})`; });
    $$("#ca-win .o-vl").forEach((l, i) => { l.style.transform = `scaleY(${u(f, c0 + 6 + i, c0 + 22 + i, "p3io").toFixed(3)})`; });
    E.rv("#ca-win", f, W("m11", "calendar") - 2, 4, 30);
    const bd = $("#ca-win .o-allday"); if (bd) { const t = W("m11", "birthday"); tf(bd, { s: kf(f, [[t - 4, 1, "eo"], [t + 4, 1.15, "p3io"], [t + 16, 1]]) }); }
    E.enter("#ca-rem", f, W("m11", "reminders"), [560, -190, 0.92], { from: [400, 0, 0.9], out: tPh - 6, to: [600, 0] }); E.rv("#ca-rem", f, W("m11", "reminders") + 2, 3);
    E.enter("#ca-con", f, W("m11", "contacts"), [560, 210, 0.92], { from: [400, 0, 0.9], out: tPh - 4, to: [600, 0] }); E.rv("#ca-con", f, W("m11", "contacts") + 2, 3);
    E.enter("#ca-phone", f, tPh, [600, 80, 0.95], { from: [0, 900, 1], r: 6, out: c1 - 12, to: [900, 0] }); E.rv("#ca-phone", f, W("m11", "family") - 2, 5);
    // the chip says it syncs with the phone's own apps, then on « bring » that a Google or Outlook calendar comes along
    const tBr = W("m11", "bring"), second = f >= tBr - 2;
    E.setText($("#ca-txt"), second ? "Bring your Google or Outlook calendar" : "Synced with your phone’s own apps");
    const pc = sp(f, second ? tBr - 6 : W("m11", "sync") - 6), co = u(f, c1 - 12, c1 - 2, "ei");
    tf($("#ca-chip"), { y: -350, s: lerp(0.85, 1, pc), o: clamp(pc * 3) * (1 - co) });
  });

  // ================= S7 · Notes, written together, live =================
  E.shot("S7", CUT("m12"), CUT("m13"), (lf, f) => {
    const c0 = CUT("m12"), c1 = CUT("m13");
    E.enter("#no-win", f, c0 + 2, [0, 70, 0.9], { from: [0, 800, 1], out: c1 - 12, to: [0, -900] });
    const lines = ["Lemons", "Spaghetti", "Parmesan", "Basil", "Strawberries"];
    lines.forEach((t, i) => { const el = $(`#no-l${i}`); if (i < 3) E.setText(el, t); else typeOver(el, t, W("m12", "together") + (i - 3) * 22, W("m12", "together") + 18 + (i - 3) * 22, f, 9 + i); });
    typeOver($("#no-title"), "Groceries for the weekend", W("m12", "notes") - 2, W("m12", "live", 1, 1) + 6, f, 7);
    E.chipRow(["#no-chip0", "#no-chip1", "#no-chip2"], f, [W("m12", "together"), W("m12", "offline"), W("m12", "notion")], -350, c1 - 12);
  });

  // ================= S8 · one sign-in, whatever quick sign-in the device has =================
  E.shot("S8", CUT("m13"), CUT("m14"), (lf, f) => {
    const c0 = CUT("m13"), c1 = CUT("m14"), tEach = W("m13", "each");
    E.enter("#id-card", f, c0 + 2, [-430, 60, 1.3], { from: [0, 600, 0.9], out: c1 - 12, to: [-200, 0] });
    const pk = $("#id-pk"); if (pk) { const t = W("m13", "once"); tf(pk, { s: kf(f, [[t - 4, 1, "eo"], [t + 4, 1.06, "p3io"], [t + 16, 1]]) }); }
    const keys = ["face", "touch", "windows", "fingerprint", "whatever"];
    keys.forEach((k, i) => { const el = $(`#id-m${i}`), t = W("m13", k), out = tEach - 10 + i * 1.5; if (f < t - 6) { E.hide(el); return; } E.pop(el, f, t, { x: 330, y: -250 + i * 125, s: 1.2 }, u(f, out, out + 9, "ei")); });
    ["A", "B", "C", "D"].forEach((_, i) => { const el = $(`#id-a${i}`), t = tEach + i * 3; if (f < t - 6) { E.hide(el); return; } E.pop(el, f, t, { x: 330 + (i - 1.5) * 190, y: 20, s: 1.25 }, u(f, c1 - 12, c1 - 2, "ei")); });
  });

  // ================= S9 · every device; 53 languages; free and open source =================
  const HELLO = ["Hello", "Bonjour", "Hola", "Hallo", "Olá", "Ciao", "Hej", "Merhaba", "Ahoj", "Hei", "Halo", "Salut", "Habari", "Kia ora", "Sawubona", "Bonjour"];
  E.shot("S9", CUT("m14"), CUT("m15"), (lf, f) => {
    const c1 = CUT("m15"), t53 = W("m14", "53"), tFree = W("m14", "free");
    const off = t53 - 10;
    const dev = [["#dv-web", "web", [-200, 60, 0.78]], ["#dv-ip", "iphone", [470, 70, 0.78]], ["#dv-an", "android", [760, 90, 0.74]], ["#dv-mac", "mac", [-700, -250, 0.82]], ["#dv-win", "windows", [-690, 300, 0.82]]];
    dev.forEach(([sel, w, pos], i) => { E.enter(sel, f, i === 0 ? CUT("m14") + 4 : W("m14", w), pos, { from: [0, 500, 0.9], r: i % 2 ? 5 : -5, out: off + i * 1.5, to: [0, -900] }); E.rv(sel, f, W("m14", w) + 2, 1.5); });
    E.chipRow(["#dv-c0", "#dv-c1", "#dv-c2", "#dv-c3", "#dv-c4"], f, ["web", "iphone", "android", "mac", "windows"].map((w) => W("m14", w)), -400, off);
    E.kin("#s8-lang", f, t53 - 2, tFree - 9, { y: -40, st: 3 });
    E.setText($("#s8-num"), String(Math.max(1, Math.round(53 * u(f, t53 - 4, t53 + 20, "p3o")))));
    const h = $("#s8-hello"), hp = u(f, t53 + 2, t53 + 14, "eo"), ho = u(f, tFree - 9, tFree, "ei");
    const idx = Math.min(HELLO.length - 1, Math.max(0, Math.trunc((f - t53) / Math.max(2, (tFree - 9 - t53) / HELLO.length))));
    E.setText($("#s8-hw"), HELLO[idx]);
    tf(h, { y: lerp(170, 120, hp) - ho * 60, o: hp * (1 - ho), b: ho * 5 });
    E.kin("#s8-os", f, tFree - 1, c1 - 10, { y: 0, st: 3 });
  });
})();
