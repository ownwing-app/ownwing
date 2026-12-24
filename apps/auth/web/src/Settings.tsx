import { useEffect, type ReactNode } from "react";
import { startNotifications } from "./alerts";
import type { Me } from "./api";
import { useLocation } from "./router";
import { Loading, useMe } from "./ui";
import { getTheme, setTheme } from "./theme";
import { DeviceDetail, Devices, General, PasskeyDetail, Profile, Security } from "./Account";
import { Home } from "./Home";
import { Inbox, NotificationSettingsPage } from "./Notifications";
import { GroupPage, People, PersonPage } from "./People";
import { AppPage, RolePage, SingleSignOn, SitePage } from "./Applications";
import { Activity } from "./Activity";
import { AppPasswords } from "./AppPasswords";
import { Agents } from "./Agents";
import { Server } from "./Server";
import { MobileTop, SideColumn, TabBar, TopBar, useSidebarKey } from "./shell";
import type { Section } from "./places";
import { followAccount, speaks, useChosen } from "./i18n";
import { LanguageNotice } from "./i18n/LanguageNotice";
import { LanguagePage } from "./i18n/LanguageSetting";

/** What a page needs from the frame. */
export type PaneProps = { me: Me; reload: () => Promise<void> };

/** Everything behind sign-in, in the frame every OwnWing web app shares (shell.tsx): the top bar,
 * the sidebar of places, the page; on a phone the header and the tab bar. Every page has its own
 * address (`/security`, `/people/<sub>`, `/sso/apps/<id>`…). */
export function Settings() {
  const { me, error, reload } = useMe();
  const { path, query } = useLocation();
  const chosen = useChosen();
  useSidebarKey();
  // the unread count and this computer's alerts: one poller while a page is open (alerts.ts)
  const signedIn = !!me?.user;
  useEffect(() => (signedIn ? startNotifications() : undefined), [signedIn]);

  // light or dark is one setting for every app: the account's value wins over this browser's copy
  useEffect(() => {
    if (me?.theme && me.theme !== getTheme()) setTheme(me.theme);
  }, [me?.theme]);
  // and so is the language (tools/i18n/index.ts): the account's choice wins over this browser's
  useEffect(() => {
    if (me) followAccount(me.locale ?? null);
  }, [me, me?.locale]);

  if (!me?.user) return <Loading error={error} />;
  const p: PaneProps = { me, reload };
  const [section, page] = route(path, query, p);

  // Home is a page of its own: its app library is the way to everything
  if (section === "apps") {
    return (
      <>
        <Home me={me} />
        <LanguageNotice app="OwnWing" chosen={chosen} speaks={speaks} />
      </>
    );
  }

  return (
    <>
      <TopBar me={me} />
      <SideColumn me={me} section={section} />
      <MobileTop me={me} />
      <main className="page-area">
        <div className="page settings" key={path}>
          {page}
        </div>
      </main>
      <TabBar me={me} section={section} />
      <LanguageNotice app="OwnWing" chosen={chosen} speaks={speaks} />
    </>
  );
}

/** The page for an address, and the place it belongs to. */
function route(path: string, query: URLSearchParams, p: PaneProps): [Section, ReactNode] {
  const parts = path.split("/").filter(Boolean);
  const admin = !!p.me.admin;
  const [a, b, c] = parts;
  if (a === "notifications") return ["notifications", <Inbox />];
  if (a === "account") return ["account", <Profile {...p} />];
  if (a === "security") {
    if (b === "devices" && c) return ["security", <DeviceDetail {...p} id={c} />];
    if (b === "devices") return ["security", <Devices {...p} />];
    if (b === "app-passwords") return ["security", <AppPasswords />];
    if (b === "agents") return ["security", <Agents />];
    if (b === "passkeys" && c) return ["security", <PasskeyDetail {...p} id={c} />];
    return ["security", <Security {...p} />];
  }
  if (a === "general" && b === "notifications") return ["general", <NotificationSettingsPage />];
  if (a === "general" && b === "language") return ["general", <LanguagePage {...p} />];
  if (a === "general") return ["general", <General {...p} />];
  if (a === "server") return ["server", <Server {...p} />];
  if (admin && a === "people") {
    if (b === "groups" && c) return ["people", <GroupPage {...p} id={c} />];
    if (b) return ["people", <PersonPage {...p} sub={b} />];
    return ["people", <People {...p} />];
  }
  if (admin && (a === "sso" || a === "apps")) {
    if (b === "apps" && c) return ["sso", <AppPage {...p} id={c} />];
    if (b === "sites" && c) return ["sso", <SitePage {...p} id={c} />];
    if (b === "roles" && c) return ["sso", <RolePage {...p} id={c} app={query.get("app")} />];
    return ["sso", <SingleSignOn />];
  }
  if (admin && a === "activity") return ["activity", <Activity {...p} sub={query.get("sub") ?? ""} />];
  // "/" (and anything unknown): Home, the same screen as the phones' (Home.tsx)
  return ["apps", null];
}
