// Before first paint (a file: the CSP allows no inline script), so nothing flashes or jumps:
// the suite's light or dark (OwnWing ID's, as this browser last saw it; the server's value follows,
// look.ts), whether the sidebar is open (this browser's choice, else open from 1100px wide), and
// which of the two apps this is (Calendar or Reminders: the host says, `?app=` in development), so
// its accent and icon are right from the start. /api/me's `app` confirms it.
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
  var dev = (location.search.match(/[?&]app=(calendar|reminders)\b/) || [])[1] || null;
  try {
    dev = dev || sessionStorage.getItem("ownwing-dev-app");
  } catch (e) {}
  var app = dev ? dev : /^reminders\./.test(location.hostname) ? "reminders" : "calendar";
  root.dataset.app = app;
  if (app === "reminders") {
    document.title = "Reminders";
    var icon = document.querySelector('link[rel="icon"]');
    if (icon) icon.setAttribute("href", "/reminders.svg");
    var touch = document.querySelector('link[rel="apple-touch-icon"]');
    if (touch) touch.setAttribute("href", "/reminders-touch.png");
  }
})();
