import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/gabarito";
import "@fontsource-variable/geist";
import "@fontsource-variable/noto-sans-arabic";
import "./styles/tokens.css";
import "./styles/shell.css";
import "./styles/app.css";
import "./styles/contacts.css";
import { App } from "./App";
import { initI18n } from "./i18n";

const root = createRoot(document.getElementById("root")!);
// the page's language first (a small chunk), so it never flashes English; App follows later changes
const render = () =>
  root.render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
void initI18n().then(render, render);
