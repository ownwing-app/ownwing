// Before first paint (a file: the CSP allows no inline script), so nothing flashes or jumps: light
// or dark (this browser's copy of the person's OwnWing setting; the server's value follows from
// /api/session), the accent, and the sidebar open or closed (this browser's choice; with none, open
// from 1100 px wide).
(function () {
  var root = document.documentElement, side = null;
  try {
    var t = localStorage.getItem("ownwing-theme");
    if (t === "light" || t === "dark") root.dataset.theme = t;
    root.dataset.accent = localStorage.getItem("photos-accent") || "yellow";
    side = localStorage.getItem("ownwing-sidebar");
  } catch (e) {}
  root.dataset.sidebar = side === "open" || side === "closed" ? side : innerWidth >= 1100 ? "open" : "closed";
})();
