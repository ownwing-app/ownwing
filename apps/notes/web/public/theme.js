// Before first paint (a file: the CSP allows no inline script), so nothing flashes or jumps:
// the suite's light or dark (OwnWing ID's, as this browser last saw it; the server's value follows,
// look.ts), and whether the sidebar is open (this browser's choice, else open from 1100px wide).
(function () {
  var root = document.documentElement;
  try {
    var t = localStorage.getItem("ownwing-theme");
    if (t === "light" || t === "dark") root.dataset.theme = t;
  } catch (e) {}
  var side = null;
  try {
    side = localStorage.getItem("ownwing-sidebar");
  } catch (e) {}
  root.dataset.sidebar = side === "open" || side === "closed" ? side : innerWidth >= 1100 ? "open" : "closed";
})();
