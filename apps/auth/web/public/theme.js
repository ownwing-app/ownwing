// Before first paint (a file, not an inline script), so nothing flashes or jumps: light or dark as
// this browser last saw it (theme.ts; the account's value follows once /api/me answers), and whether
// the sidebar is open (`ownwing-sidebar`, the same key in every OwnWing app: this browser's choice,
// else open from 1100px wide; look.ts).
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
