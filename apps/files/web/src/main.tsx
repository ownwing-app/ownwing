import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/gabarito";
import "@fontsource-variable/geist";
import "@fontsource-variable/noto-sans-arabic";
import "./styles/tokens.css";
import "./styles/shell.css";
import "./styles/app.css";
import "./styles/p3.css";
import "./styles/sharing.css";
import "./styles/p4.css";
import { App } from "./App";
import { PublicPage } from "./PublicPage";
import { initI18n } from "./i18n";

const root = createRoot(document.getElementById("root")!);
// a link's page (/s/<token>) needs no sign-in: the rest of the app never loads for it
const token = /^\/s\/([A-Za-z0-9_-]{20,64})\/?$/.exec(location.pathname)?.[1];
// the page's language first (a small chunk), so it never flashes English; App follows later changes
const render = () =>
  root.render(
    <StrictMode>
      {token ? <PublicPage token={token} /> : <App />}
    </StrictMode>,
  );
void initI18n().then(render, render);
