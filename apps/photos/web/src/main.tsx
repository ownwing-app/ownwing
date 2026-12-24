import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/gabarito";
import "@fontsource-variable/geist";
import "@fontsource-variable/noto-sans-arabic";
import "./styles/tokens.css";
import "./styles/shell.css";
import "./styles/app.css";
import { App } from "./App";
import { initI18n, onLocaleChange, tr } from "./i18n";

const root = createRoot(document.getElementById("root")!);
// the page's language first (a small chunk), so it never flashes English; a new choice redraws the app
const render = () => root.render(<StrictMode><App key={tr().locale} /></StrictMode>);
void initI18n().then(render, render);
onLocaleChange(render);

if ("serviceWorker" in navigator && import.meta.env.PROD) {
  navigator.serviceWorker.register("/sw.js").catch(() => {});
  navigator.storage?.persist?.().catch(() => {});
}
