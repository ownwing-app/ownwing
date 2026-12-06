// OwnWing's interfaces, built as HTML components for the film (no screenshots): the app shell every web app shares
// (a grey canvas, a lighter side column with the app's mark, a white main card; apps/files/web/src/styles/tokens.css),
// the phones, and every screen the narration describes, with made-up data only (alice, Bob, Carol, Dan, example.com).
// Built ONCE at boot into the stage's hosts (deterministic DOM, no timing); shots-*.js animate the pieces: every
// element a shot reveals carries class "rv" (revealed in DOM order) or an id.
(function () {
  const E = window.E;
  const P = (n) => `assets/photos/p${String(((n - 1) % 16) + 1).padStart(2, "0")}.webp`;
  const MK = (a) => `assets/marks/${a}.svg`;
  const ICON = {
    home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z", drive: "M3 7h7l2 2h9v10H3z", users: "M8 11a3 3 0 100-6 3 3 0 000 6zm8 0a3 3 0 100-6 3 3 0 000 6zM2 20c0-3 3-5 6-5s6 2 6 5M14 15c3 0 8 1 8 5",
    clock: "M12 3a9 9 0 100 18 9 9 0 000-18zm0 4v5l3 2", star: "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z",
    lock: "M6 11h12v9H6zM8 11V8a4 4 0 018 0v3", trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13", image: "M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6",
    heart: "M12 20s-7-4.5-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.5-7 10-7 10z", pin: "M12 21s7-6.2 7-11a7 7 0 10-14 0c0 4.8 7 11 7 11zm0-8a3 3 0 100-6 3 3 0 000 6z",
    album: "M4 4h16v16H4zM8 4v16", paw: "M12 13c-3 0-5 3-5 5s2 2 5 2 5 0 5-2-2-5-5-5zM6 10a1.6 2 0 100-.1M18 10a1.6 2 0 100-.1M9.5 6a1.6 2 0 100-.1M14.5 6a1.6 2 0 100-.1",
    sun: "M12 8a4 4 0 100 8 4 4 0 000-8zM12 2v2M12 20v2M2 12h2M20 12h2", doc: "M6 3h8l4 4v14H6zM14 3v4h4", check: "M5 12.5l4.5 4.5L19 7.5",
    folder: "M3 6h7l2 2h9v11H3z", search: "M11 4a7 7 0 100 14 7 7 0 000-14zm5 12l5 5", link: "M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1",
    restore: "M4 12a8 8 0 108-8 8 8 0 00-6 2.7M4 4v4h4", dumbbell: "M3 10v4M6 8v8M18 8v8M21 10v4M6 12h12", leaf: "M5 19c0-9 6-14 15-14 0 9-5 15-14 15M5 19l8-8",
    chart: "M4 20V4M4 20h16M7 15l4-4 3 3 6-7", offline: "M3 3l18 18M7 18h10a4 4 0 001-7.9M5.5 9.6A4 4 0 007 18M9.2 6.4A6 6 0 0117 9",
  };
  const ic = (n, s = 22, c = "currentColor", w = 2) => `<svg viewBox="0 0 24 24" width="${s}" height="${s}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"><path d="${ICON[n]}"/></svg>`;
  const ava = (l, c, s = 40) => `<span class="o-ava" style="width:${s}px;height:${s}px;font-size:${Math.round(s * 0.42)}px;background:${c}">${l}</span>`;
  const PEOPLE = { A: ["Alice", "#1060F0"], B: ["Bob", "#4B57F0"], C: ["Carol", "#0FA394"], D: ["Dan", "#F2711C"] };

  // ---- shells ----
  const browser = (url, inner, w, h) => `<div class="o-br" style="width:${w}px;height:${h}px"><div class="o-bar"><i></i><i></i><i></i><span>${url}</span></div><div class="o-brb">${inner}</div></div>`;
  const shell = (app, name, nav, active, main, sideW = 220) => `<div class="o-shell"><div class="o-side" style="width:${sideW}px">
      <div class="o-app"><img src="${MK(app)}" alt=""><b>${name}</b></div><div class="o-new">+ New</div>
      ${nav.map(([i, t], k) => `<div class="o-nav rv${k === active ? " on" : ""}">${ic(i, 20)}<span>${t}</span></div>`).join("")}
      <div class="o-me">${ava("A", "#1060F0", 34)}<span><b>alice</b><br><u>@alice</u></span></div></div>
    <div class="o-main">${main}</div></div>`;
  const iphone = (inner) => `<div class="o-ip"><div class="o-ips"><div class="o-isl"></div><div class="o-st"><b>9:41</b><span>●●● ▮</span></div>${inner}</div></div>`;
  const android = (inner) => `<div class="o-an"><div class="o-ans"><div class="o-punch"></div><div class="o-st"><b>9:41</b><span>▾ ▮</span></div>${inner}</div></div>`;
  const card = (title, inner, w, extra = "") => `<div class="o-card" style="width:${w}px;${extra}">${title ? `<div class="o-ct">${title}</div>` : ""}${inner}</div>`;
  const chip = (t, cls = "") => `<span class="o-chip ${cls}">${t}</span>`;

  // ---- Photos ----
  const photosWin = () => {
    let g = ""; for (let i = 0; i < 28; i++) g += `<div class="o-ph rv" style="background-image:url(${P(i + 1)})"></div>`;
    return browser("photos.example.com", shell("photos", "Photos", [["image", "Library"], ["sun", "Memories"], ["users", "People"], ["pin", "Places"], ["album", "Albums"], ["paw", "Pets"], ["heart", "Favourites"]], 0,
      `<div class="o-h1">Library</div><div class="o-sub"><span id="ph-count">1,312</span> photos and videos · newest first</div><div class="o-grid">${g}</div>`), 1180, 720);
  };
  const photosPhone = () => iphone(`<div class="o-pad"><div class="o-h2">Photos</div>
      <div class="o-bk"><div class="o-bkt">${ic("restore", 20, "#1060F0")}<b>Backing up this iPhone</b></div><div class="o-bkb"><i id="ph-bar"></i></div><div class="o-bkn"><span id="ph-n">0</span> of 1,312 · full quality</div></div>
      <div class="o-mgrid">${Array.from({ length: 12 }, (_, i) => `<div class="o-ph rv" style="background-image:url(${P(i + 5)})"></div>`).join("")}</div></div>`);
  const people = () => card("People &amp; pets", `<div class="o-row g12">${["A", "B", "C", "D"].map((k) => `<div class="o-pp rv">${ava(k, PEOPLE[k][1], 86)}<span>${PEOPLE[k][0]}</span></div>`).join("")}
      <div class="o-pp rv"><span class="o-face" style="background-image:url(${P(6)})"></span><span>Miso</span></div><div class="o-pp rv"><span class="o-face" style="background-image:url(${P(13)})"></span><span>Biscuit</span></div></div>`, 720);
  const places = () => card("Places", [[16, "Lisbon", 48], [5, "Lake cottage", 112], [9, "Banff", 36]].map(([p, n, c]) => `<div class="o-pl rv"><span class="o-thumb" style="background-image:url(${P(p)})"></span><b>${n}</b><u>${c} photos</u>${ic("pin", 20, "#1060F0")}</div>`).join(""), 420);
  const memory = () => `<div class="o-mem" style="background-image:url(${P(14)})"><div><u>A year ago</u><b>Road trip to the canyon</b></div></div>`;
  const album = () => card("Shared album", `<div class="o-alb">${[1, 10, 12].map((p) => `<span class="o-thumb big rv" style="background-image:url(${P(p)})"></span>`).join("")}</div>
      <div class="o-albf"><b>Holiday 2026</b><span class="o-stack">${["A", "B", "C", "D"].map((k) => ava(k, PEOPLE[k][1], 34)).join("")}</span></div>
      <div class="o-fam rv">${ic("users", 20, "#1060F0")}<span>Family library · everyone adds</span></div>`, 440);

  // ---- Files ----
  const ROWS = [["folder", "Family", "Shared", "—"], ["folder", "Documents", "Nov 28", "—"], ["folder", "Holiday 2026", "Dec 2", "—"], ["folder", "Recipes", "Nov 21", "—"],
    ["folder", "Taxes 2026", "Nov 30", "—"], ["doc", "Lake cottage booking.md", "Today", "2 KB"], ["doc", "Grandma's lasagna.md", "Nov 21", "1 KB"], ["image", "Lighthouse at sunset.jpg", "Yesterday", "3.1 MB"]];
  const filesWin = () => browser("files.example.com", shell("files", "Files", [["home", "Home"], ["drive", "My Drive"], ["users", "Shared with me"], ["clock", "Recent"], ["star", "Starred"], ["lock", "Vault"], ["trash", "Trash"]], 1,
    `<div class="o-h1">My Drive</div><div class="o-sub">5 folders · 3 files · 3.1 MB</div><div class="o-tbl"><div class="o-th"><span>Name</span><span>Modified</span><span>Size</span></div>
      ${ROWS.map(([i, n, m, s]) => `<div class="o-tr rv">${ic(i, 22, i === "folder" ? "#4B57F0" : "#6E6E73")}<b>${n}</b><span>${m}</span><span>${s}</span></div>`).join("")}</div>`), 1180, 720);
  const share = () => card(`Share <u>Holiday 2026</u>`, `<div class="o-lbl">People</div>
      <div class="o-pr rv">${ava("B", PEOPLE.B[1], 36)}<b>bob</b><span class="o-sel">Can edit</span></div><div class="o-pr rv">${ava("C", PEOPLE.C[1], 36)}<b>carol</b><span class="o-sel">Can view</span></div>
      <div class="o-pr rv"><span class="o-in">Everyone in the family</span><span class="o-btn">Share</span></div>
      <div class="o-lbl">Links</div><div class="o-pr rv">${ic("link", 22, "#4B57F0")}<b>Link to view</b><u>No expiry · at home only</u><span class="o-btn">Copy link</span></div>`, 560);
  const versions = () => card(`Versions <u>Lake cottage booking.md</u>`, [["Today, 9:41", "Current", 1], ["Tuesday, November 24", "148 bytes", 0], ["Tuesday, November 3", "123 bytes", 0]]
    .map(([d, s, c]) => `<div class="o-vr rv${c ? " on" : ""}"><b>${d}</b><u>${s}</u>${c ? chip("Current", "sm") : ic("restore", 22, "#4B57F0")}</div>`).join(""), 520);
  const vault = () => card("", `<div class="o-vault"><span class="o-lock">${ic("lock", 40, "#fff", 2.4)}</span><b>The Vault</b><u>Opens only after you confirm it's you</u><span class="o-btn dark rv" id="fi-unlock">Unlock with a passkey</span></div>`, 420);
  const search = () => card("", `<div class="o-sp">${ic("search", 22, "#6E6E73")}<span id="fi-q"></span><i class="o-car"></i></div>
      <div class="o-res rv">${ic("doc", 24, "#6E6E73")}<div><b>Grandma's lasagna.md</b><u>…then the sauce <mark>simmers</mark> for two hours, never less…</u></div><span>Recipes</span></div>`, 720);
  const aiPhone = () => iphone(`<div class="o-pad"><div class="o-h2">Search</div><div class="o-sp sm">${ic("search", 18, "#6E6E73")}<span id="fi-q2"></span></div>
      <div class="o-sub" style="margin:14px 0 8px">3 results</div>
      ${[["Lake cottage booking.md", "Holiday 2026"], ["Rental agreement.pdf", "Documents"], ["Deposit receipt.pdf", "Documents"]].map(([n, f]) => `<div class="o-ar rv">${ic("doc", 20, "#6E6E73")}<div><b>${n}</b><u>${f}</u></div>${chip("By meaning", "sm acc")}</div>`).join("")}</div>`);
  const pickers = () => [["Finder", "mac"], ["File Explorer", "win"], ["iPhone · Files", "ios"], ["Android · Files", "and"]].map(([t, k]) => card(`<span class="o-os ${k}"></span>${t}`,
    ["Recents", "Documents", "OwnWing", "Downloads"].map((n) => `<div class="o-fp${n === "OwnWing" ? " on" : ""}">${n === "OwnWing" ? `<img src="${MK("ownwing")}" alt="">` : ic(n === "Recents" ? "clock" : "folder", 20, "#8E8E93")}<span${n === "OwnWing" ? ' class="fp-n"' : ""}>${n}</span></div>`).join(""), 300, "").replace('class="o-card"', 'class="o-card rv"')).join("");

  // ---- Calendar, Reminders, Contacts ----
  const calWin = () => {
    const days = ["Mon 30", "Tue 1", "Wed 2", "Thu 3", "Fri 4", "Sat 5", "Sun 6"];
    const ev = [[1, 17, 1, "Swimming lesson", "#0FA394"], [2, 9, 1, "Dentist", "#E5383B"], [3, 12.5, 1, "Lunch with Dan", "#1060F0"], [4, 19, 1.5, "Dinner with Bob and Carol", "#E5383B"], [5, 10, 1.5, "Farmers market", "#0FA394"], [0, 8.5, 1, "School run", "#1060F0"]];
    const hy = (h) => 70 + (h - 8) * 42;
    return browser("calendar.example.com", shell("calendar", "Calendar", [["clock", "Calendar"], ["users", "Invitations"]], 0,
      `<div class="o-h1">November – December 2026</div><div class="o-cal">${days.map((d, i) => `<div class="o-cd" style="left:${60 + i * 118}px"><b${i === 3 ? ' class="today"' : ""}>${d}</b></div>`).join("")}
        ${Array.from({ length: 13 }, (_, i) => `<i class="o-hl" style="top:${hy(8 + i)}px"></i><span class="o-hr" style="top:${hy(8 + i) - 9}px">${8 + i}:00</span>`).join("")}
        ${Array.from({ length: 8 }, (_, i) => `<i class="o-vl" style="left:${60 + i * 118}px"></i>`).join("")}
        <div class="o-allday rv" style="left:${60 + 3 * 118 + 4}px">Alice's birthday</div>
        ${ev.map(([d, h, len, t, c]) => `<div class="o-ev rv" style="left:${64 + d * 118}px;top:${hy(h)}px;height:${len * 42 - 4}px;--c:${c}"><b>${t}</b><u>${Math.floor(h)}:${h % 1 ? "30" : "00"}</u></div>`).join("")}</div>`, 200), 1180, 720);
  };
  const reminders = () => card(`<img src="${MK("reminders")}" alt="" class="o-mi">Groceries`, ["Pasta", "Parmesan", "Lemons", "Lasagna noodles"].map((t, i) => `<div class="o-rm rv"><span class="o-ck" id="rm${i}"></span><b>${t}</b></div>`).join(""), 420);
  const contact = () => card("", `<div class="o-con">${ava("BM", "#5A6A84", 96)}<b>Bob Martin</b><u>Example Bakery</u>
      <div class="o-kv rv"><u>mobile</u><b>+1 555 0101</b></div><div class="o-kv rv"><u>email</u><b>bob@example.com</b></div><div class="o-kv rv"><u>birthday</u><b>May 12</b></div></div>`, 380);
  const calPhone = () => iphone(`<div class="o-pad"><div class="o-h2">Today</div><div class="o-sub" style="margin-bottom:10px">Thursday, December 3</div>
      ${[["All day", "Alice's birthday", "#1060F0"], ["12:30", "Lunch with Dan", "#1060F0"], ["17:00", "Pick up lasagna noodles", "#0FA394"], ["19:00", "Dinner with Bob and Carol", "#E5383B"]].map(([t, n, c]) => `<div class="o-ni rv" style="--c:${c}"><u>${t}</u><b>${n}</b><span>OwnWing</span></div>`).join("")}</div>`);

  // ---- Notes ----
  const notesWin = () => browser("notes.example.com", shell("notes", "Notes", [["doc", "All notes"], ["star", "Pinned"], ["clock", "Recent"], ["users", "Shared with me"]], 0,
    `<div class="o-note"><div class="o-nl">${["Groceries for the weekend", "Holiday packing", "Recipes to try", "Garden plan"].map((t, i) => `<div class="o-nli${i ? "" : " on"}"><b>${t}</b><u>${i ? "Nov " + (28 - i * 3) : "Now"}</u></div>`).join("")}</div>
      <div class="o-ed"><div class="o-et"><span id="no-title"></span><i class="o-cur" id="no-ca" style="--c:#1060F0"><em>Alice</em></i></div>
        ${["Lemons", "Spaghetti", "Parmesan", "Basil", "Strawberries"].map((t, i) => `<div class="o-li"><span class="o-ck${i < 2 ? " on" : ""}"></span><span id="no-l${i}"></span>${i === 4 ? '<i class="o-cur" id="no-cb" style="--c:#F2711C"><em>Bob</em></i>' : ""}</div>`).join("")}</div></div>`, 210), 1180, 720);

  // ---- OwnWing ID: one sign-in ----
  const idCard = () => card("", `<div class="o-id"><img src="${MK("ownwing")}" alt=""><b>Sign in to OwnWing</b><div class="o-fld"><u>Username</u><span>alice</span></div>
      <span class="o-btn dark wide" id="id-pk">Sign in with a passkey</span><u class="o-or">Face ID · Touch ID · Windows Hello · fingerprint</u></div>`, 460);
  const GLYPH = {
    face: `<path d="M4 8V6a2 2 0 012-2h2M16 4h2a2 2 0 012 2v2M20 16v2a2 2 0 01-2 2h-2M8 20H6a2 2 0 01-2-2v-2M9 9v1M15 9v1M12 9v4h-1M9 16c1.6 1.2 4.4 1.2 6 0"/>`,
    touch: `<path d="M12 11v4M8.5 7.5A5 5 0 0117 11v2M7 11a5 5 0 001 3M12 3a8 8 0 018 8v1M4 11a8 8 0 012-5.3M9 19c1.5-2 2-4 2-6M15 19.5c.6-1.6 1-3.5 1-5.5"/>`,
    hello: `<path d="M3 12a9 9 0 1018 0 9 9 0 00-18 0M8 10v1M16 10v1M8 15c2 2 6 2 8 0"/>`,
    finger: `<path d="M12 4a7 7 0 017 7v2M5 11a7 7 0 013-5.7M12 8a3 3 0 013 3v3c0 2-.5 4-1.5 6M9 11a3 3 0 01.5-1.7M9 14c0 2-.5 4-1.6 5.5M12 11v4c0 2-.7 3.7-1.7 5"/>`,
    key: `<path d="M14 10a4 4 0 10-4 4M10 14l-6 6M6 18l2 2M8 16l2 2M14 10a4 4 0 104-4"/>`,
  };
  const methods = () => [["face", "Face ID"], ["touch", "Touch ID"], ["hello", "Windows Hello"], ["finger", "Fingerprint"], ["key", "Your device's quick sign-in"]]
    .map(([g, t], i) => `<div class="cc" id="id-m${i}"><div class="o-meth"><svg viewBox="0 0 24 24" width="44" height="44" fill="none" stroke="#1060F0" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${GLYPH[g]}</svg><b>${t}</b></div></div>`).join("");
  const accounts = () => ["A", "B", "C", "D"].map((k, i) => `<div class="cc" id="id-a${i}"><div class="o-acc">${ava(k, PEOPLE[k][1], 70)}<b>${PEOPLE[k][0]}</b><u>own account</u></div></div>`).join("");

  // ---- the launcher (web, iPhone, Android) ----
  const APPS = [["ownwing", "OwnWing"], ["photos", "Photos"], ["files", "Files"], ["calendar", "Calendar"], ["reminders", "Reminders"], ["contacts", "Contacts"], ["notes", "Notes"]];
  const tiles = (s, cls = "", fit = false) => APPS.map(([a, n]) => `<div class="o-tile ${cls}"><img src="${MK(a)}" alt="" style="width:${s}px;height:${s}px"><span>${n}</span></div>`).join("")
    + (fit ? `<div class="o-tile ${cls} o-fitslot"><img src="${MK("fit")}" alt="" style="width:${s}px;height:${s}px"><span>Fit</span></div>` : "");
  const launcherWeb = (fit) => browser("example.com", `<div class="o-lw"><div class="o-h1">Good morning, Alice</div><div class="o-sub">Thursday, December 3 · 7 apps</div><div class="o-tiles">${tiles(96, "rv", fit)}</div></div>`, 980, 600);
  const hubPhone = (fit, an) => (an ? android : iphone)(`<div class="o-pad"><div class="o-app sm"><img src="${MK("ownwing")}" alt=""><b>OwnWing</b></div><div class="o-h2">Good morning</div><div class="o-tiles sm">${tiles(58, "rv", fit)}</div></div>`);
  const desk = (t, os) => `<div class="o-desk ${os}"><div class="o-dt">${os === "win" ? "<span>OwnWing</span><em>— ▢ ✕</em>" : "<i></i><i></i><i></i><span>OwnWing</span>"}</div>
      <div class="o-dsb">${ic("check", 26, "#1060F0", 2.6)}<b>Up to date</b><u>${t}</u></div></div>`;

  // ---- Fit: the extension a coding agent builds from one sentence ----
  const MEALS = [["Breakfast", "Greek yogurt, berries, oats", 420], ["Lunch", "Chicken quinoa bowl", 610], ["Snack", "Apple, almonds", 230], ["Dinner", "Salmon, rice and greens", 680]];
  const SETS = [["Bench press", "4 × 8", "60 kg"], ["Overhead press", "3 × 10", "35 kg"], ["Incline dumbbell press", "3 × 12", "20 kg"], ["Triceps dips", "3 × 12", "body"]];
  const macros = (w) => [["Protein", 132, 160, "#1060F0"], ["Carbs", 168, 240, "#0FA394"], ["Fat", 52, 70, "#F2711C"]].map(([n, v, g, c]) => `<div class="o-mac"><span>${n}</span><div class="o-mb" style="width:${w}px"><i class="fit-bar" style="background:${c};width:${(v / g) * 100}%"></i></div><b>${v} g</b></div>`).join("");
  const chart = (w, h) => { const pts = [52, 54, 55, 55, 57.5, 58, 60, 62.5].map((v, i) => [20 + (i * (w - 40)) / 7, h - 20 - ((v - 50) / 14) * (h - 40)]);
    return `<svg class="o-chart" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}"><path d="M20 ${h - 20}H${w - 20}" stroke="#E5E5EA" stroke-width="2"/><path class="fit-line" pathLength="1" stroke-dasharray="1 1" stroke-dashoffset="1" d="M${pts.map((p) => p.map((v) => v.toFixed(1)).join(" ")).join("L")}" fill="none" stroke="#8B3DF0" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>${pts.map(([x, y]) => `<circle class="fit-dot" cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="5" fill="#8B3DF0"/>`).join("")}</svg>`; };
  const fitWeb = () => browser("fit.example.com", shell("fit", "Fit", [["sun", "Today"], ["leaf", "Meals"], ["dumbbell", "Workouts"], ["chart", "Progress"]], 0,
    `<div class="o-h1">Today</div><div class="o-sub">Thursday, December 3 · Push day</div><div class="o-fitg">
      ${card("Meals", MEALS.map(([m, d, k]) => `<div class="o-meal rv"><u>${m}</u><b>${d}</b><span>${k} kcal</span></div>`).join("") + `<div class="o-kcal rv"><b><span class="fit-kc">1,940</span> / 2,300 kcal</b></div>` + `<div class="rv">${macros(170)}</div>`, 420)}
      ${card(`Workout <u>Push day</u>`, SETS.map(([n, s, w]) => `<div class="o-set rv"><span class="o-ck"></span><b>${n}</b><span>${s}</span><u>${w}</u></div>`).join(""), 380)}
      ${card(`Progress <u>Bench press, 8 weeks</u>`, chart(380, 170), 420, "")}</div>`, 210), 1240, 720);
  const fitPhone = (an) => (an ? android : iphone)(`<div class="o-pad"><div class="o-app sm"><img src="${MK("fit")}" alt=""><b>Fit</b></div>
      ${an ? `<div class="o-h2">Workout</div>${SETS.map(([n, s]) => `<div class="o-set sm rv"><span class="o-ck"></span><b>${n}</b><span>${s}</span></div>`).join("")}<div class="o-sub" style="margin:12px 0 4px">Bench press</div>${chart(250, 120)}`
    : `<div class="o-h2">Today</div><div class="o-kc"><b><span class="fit-kc">1,940</span></b><u>of 2,300 kcal</u></div>${macros(110)}${MEALS.slice(0, 3).map(([m, d, k]) => `<div class="o-meal sm rv"><u>${m}</u><b>${d}</b><span>${k}</span></div>`).join("")}`}</div>`);

  // ---- mount ----
  const put = (id, html) => { const el = E.$(`#${id}`); if (el) el.innerHTML = html; };
  E.buildUI = () => {
    if (E._ui) return; E._ui = 1;
    put("ph-win", photosWin()); put("ph-phone", photosPhone()); put("ph-people", people()); put("ph-places", places()); put("ph-mem", memory()); put("ph-album", album());
    put("fi-win", filesWin()); put("fi-share", share()); put("fi-ver", versions()); put("fi-vault", vault()); put("fi-search", search()); put("fi-phone", aiPhone()); put("fi-pick", `<div class="o-row g24" style="position:absolute;left:0;top:0;transform:translate(-50%,-50%)">${pickers()}</div>`);
    put("ca-win", calWin()); put("ca-rem", reminders()); put("ca-con", contact()); put("ca-phone", calPhone());
    put("no-win", notesWin());
    put("id-card", idCard()); put("id-meth", methods()); put("id-acc", accounts());
    put("dv-web", launcherWeb(false)); put("dv-ip", hubPhone(false)); put("dv-an", hubPhone(false, true)); put("dv-mac", desk("Files synced · 3.1 GB", "mac")); put("dv-win", desk("Files synced · 3.1 GB", "win"));
    put("x-web", fitWeb()); put("x-ip", fitPhone(false)); put("x-an", fitPhone(true));
  };
})();
