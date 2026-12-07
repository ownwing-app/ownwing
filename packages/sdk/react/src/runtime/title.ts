// The tab's title: the screen in front's title, or the live activity's counter while one runs (README § 2.2, the web
// column: `12:34 · Focus`, `Paused · Focus`); the screen's title comes back when the activity ends.
let screen: string | null = null;
let live: string | null = null;

function apply() {
  if (typeof document === "undefined") return;
  const t = live ?? screen;
  if (t !== null && document.title !== t) document.title = t;
}

export const tabTitle = {
  /** the title of the screen in front */
  setScreen(t: string) {
    screen = t;
    apply();
  },
  /** the live activity's text, or null when none runs */
  setLive(t: string | null) {
    live = t;
    apply();
  },
  get live() {
    return live;
  },
  /** tests */
  reset() {
    screen = null;
    live = null;
  },
};
