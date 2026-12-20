// The preview page: draws an extension's screens from its own address. `./ownwing ext preview <id>`
// serves this against the extension's dev server; /__ow/config says which app and entry to open
// (the manifest's name, colour and `ui.entry`), and ?entry=/api/ui/... overrides the entry.
import "@fontsource-variable/geist";
import "@fontsource-variable/noto-sans-arabic";
import { createRoot } from "react-dom/client";
import { AdaptiveApp, type AdaptiveAppProps } from "./ui/app.tsx";
import { initSidebar } from "./runtime/sidebar.ts";
import "./styles/ui.css";
import "./styles/r3-shell.css";
import "./styles/r3-forms.css";
import "./styles/r3-visual.css";
import "./styles/r3-actions.css";
import "./styles/r4.css";
import "./styles/r5.css";
import "./styles/notifications.css";

interface Config {
  entry: string;
  app: AdaptiveAppProps["app"];
  person?: AdaptiveAppProps["person"];
  locale?: string;
  /** the person's light or dark (OwnWing's `theme`); absent or `system`: the browser's */
  theme?: string;
  mapStyle?: string;
  /** the manifest's `ui.accessory` (revision 3, README § 2.1) */
  accessory?: string;
  /** the manifest's `ui.live` (revision 4, README § 2.2) */
  live?: string;
  /** it posts notifications (its manifest's `notifications`): the frame's Notifications place */
  notifications?: boolean;
}

// the sidebar open or closed before the shell first paints (this browser's `ownwing-sidebar`, app-shell.md)
initSidebar();
const theme = new URLSearchParams(location.search).get("theme");
if (theme === "light" || theme === "dark") document.documentElement.dataset.theme = theme;

async function main() {
  let cfg: Config;
  try {
    const r = await fetch("/__ow/config");
    cfg = (await r.json()) as Config;
  } catch {
    cfg = { entry: "/api/ui/home", app: { id: "app", name: "Preview", color: "#1068f0" } };
  }
  if (!theme && (cfg.theme === "light" || cfg.theme === "dark")) document.documentElement.dataset.theme = cfg.theme;
  document.title = cfg.app.name;
  const entry = new URLSearchParams(location.search).get("entry") ?? cfg.entry;
  createRoot(document.getElementById("root")!).render(<AdaptiveApp entry={entry} app={cfg.app} person={cfg.person} locale={cfg.locale} mapStyle={cfg.mapStyle} accessory={cfg.accessory} live={cfg.live} notifications={cfg.notifications === true} />);
}
void main();
