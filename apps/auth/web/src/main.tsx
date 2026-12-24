import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/geist";
import "@fontsource-variable/gabarito";
import "@fontsource-variable/noto-sans-arabic";
import "./tokens.css";
import "./shell.css";
import "./styles.css";
import { applyTheme } from "./theme";
import { SignIn } from "./SignIn";
import { Welcome } from "./Welcome";
import { Denied } from "./Denied";
import { Setup } from "./Setup";
import { Consent } from "./Consent";
import { AgentCode, AgentConsent } from "./Agents";
import { Settings } from "./Settings";
import { initI18n, onLocaleChange, tr } from "./i18n";

applyTheme();
// the brand moments are pages of their own; everything behind sign-in is the app in its frame
const pages: Record<string, () => React.JSX.Element> = { "/signin": SignIn, "/welcome": Welcome, "/setup": Setup, "/denied": Denied, "/consent": Consent, "/agent": AgentConsent, "/agent/code": AgentCode };
const path = location.pathname.replace(/\/+$/, "") || "/";
const Page = pages[path] ?? Settings;
const root = createRoot(document.getElementById("root")!);
// the page's language first (a small chunk), so it never flashes English; a new choice redraws it
const render = () => root.render(<StrictMode><Page key={tr().locale} /></StrictMode>);
void initI18n().then(render, render);
onLocaleChange(render);
