// OwnWing's places, in the iPhone Settings' order (.claude/skills/ownwing-design/references/app-shell.md
// § OwnWing in the frame): the sidebar's groups, the phone's tab bar and its More sheet.
import { Bell, Gear, History, Key, Server, ShieldKeyhole, UserCircle, Users, Widget, type Icon } from "./icons";
import { t } from "./i18n";

export type Section = "apps" | "notifications" | "account" | "security" | "people" | "sso" | "activity" | "general" | "server";
export type Place = { id: Section; path: string; label: string; icon: Icon };
export type PlaceGroup = { title?: string; places: Place[] };

/** The sidebar's groups, named in the page's language (called while drawing). */
export function placeGroups(admin: boolean): PlaceGroup[] {
  const groups: PlaceGroup[] = [
    {
      places: [
        { id: "apps", path: "/", label: t("settings.apps", "Apps"), icon: Widget },
        { id: "notifications", path: "/notifications", label: t("notifications.title", "Notifications"), icon: Bell },
        { id: "account", path: "/account", label: t("account.title", "Your account"), icon: UserCircle },
        { id: "security", path: "/security", label: t("settings.security", "Sign-in & security"), icon: ShieldKeyhole },
      ],
    },
  ];
  if (admin) {
    groups.push({
      title: t("nav.admin", "Admin"),
      places: [
        { id: "people", path: "/people", label: t("settings.people", "People & groups"), icon: Users },
        { id: "sso", path: "/sso", label: t("settings.sso", "Single sign-on"), icon: Key },
        { id: "activity", path: "/activity", label: t("activity.title", "Activity"), icon: History },
      ],
    });
  }
  groups.push({
    title: t("settings.title", "Settings"),
    places: [
      { id: "general", path: "/general", label: t("general.title", "General"), icon: Gear },
      { id: "server", path: "/server", label: t("settings.server", "Server"), icon: Server },
    ],
  });
  return groups;
}

/** The phone's tabs: every place when there are five or fewer, else the first group and More (the
 * rest, in the sidebar's groups). */
export function phoneTabs(admin: boolean): { tabs: Place[]; more: PlaceGroup[] } {
  const groups = placeGroups(admin);
  const all = groups.flatMap((g) => g.places);
  if (all.length <= 5) return { tabs: all, more: [] };
  return { tabs: groups[0].places, more: groups.slice(1) };
}
