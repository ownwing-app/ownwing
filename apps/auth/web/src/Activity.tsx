import { useCallback, useEffect, useState } from "react";
import { ago, appName as nameOf, call, type AuditEvent, type Person } from "./api";
import { navigate } from "./router";
import type { PaneProps } from "./Settings";
import { t, tr } from "./i18n";
import { Chip, Group, NavBar, Picker, Row, Spinner, useApi } from "./ui";

/** An app's name in a sentence, under its new or its older id (an extension's, its own). */
const appName = new Proxy({} as Record<string, string | undefined>, { get: (_, id: string) => nameOf(id) });

/** One audit line in words. `names`: sub → name; `self`: the reader's sub (they are "You" / "you" /
 * "your"); `unknown`: anyone else who has no name any more. One message per kind of event. */
export function describe(e: AuditEvent, names: Record<string, string>, self: string, unknown: string): { text: string; tone: "ok" | "off" | "admin" | "" } {
  const you = (sub?: string) => !!sub && sub === self;
  const actorYou = you(e.actor);
  const subjectYou = you(e.subject);
  const actor = e.actor ? (actorYou ? t("activity.you", "You") : names[e.actor] ?? unknown) : t("activity.someone", "Someone");
  // as an object ("invited you") a person is "you"; at the start of a sentence "You"
  const subject = e.subject ? (subjectYou ? t("activity.you.object", "you") : names[e.subject] ?? unknown) : t("activity.someone", "Someone");
  const subjectCap = subjectYou ? t("activity.you", "You") : subject;
  const d = e.detail ?? {};
  const username = d.username ? String(d.username) : "";
  const an_app = t("activity.an_app", "an app");
  const app = appName[String(d.app ?? "")] ?? String(d.app ?? an_app);
  const clientApp = appName[String(d.client ?? "")] ?? an_app;
  const subjectApp = appName[String(e.subject ?? "")] ?? String(e.subject ?? an_app);
  const host = String(d.host ?? e.subject ?? "");
  const v = { actor, subject, app, host, name: String(d.name ?? "") };
  switch (e.event) {
    case "signin.passcode":
      return { text: t("activity.signin.passcode", "{actor} signed in with a passcode", v), tone: "ok" };
    case "signin.passkey":
      return { text: t("activity.signin.passkey", "{actor} signed in with a passkey", v), tone: "ok" };
    case "signin.device":
      return { text: t("activity.signin.device", "{actor} signed in the OwnWing app on {device}", { actor, device: String(d.name ?? t("activity.a_phone", "a phone")) }), tone: "ok" };
    case "signin.failed":
      if (e.subject) return { text: t("activity.signin.failed", "A wrong {method, select, totp {code} other {passcode}} for {account}", { method: d.method === "totp" ? "totp" : "passcode", account: subjectYou ? t("activity.your_account", "your account") : subject }), tone: "off" };
      return { text: username ? t("activity.signin.refused_user", "A sign-in was refused (@{username})", { username }) : t("activity.signin.refused", "A sign-in was refused"), tone: "off" };
    case "signin.paused":
      return { text: e.subject ? t("activity.signin.paused", "{subject} tried to sign in while paused", { subject: subjectCap }) : t("activity.signin.paused_account", "A paused account tried to sign in while paused"), tone: "off" };
    case "app.signin":
      return { text: t("activity.app.signin", "{actor} opened {app}", v), tone: "" };
    case "app.denied":
      return { text: t("activity.app.denied", "{actor} was turned away from {app}", v), tone: "off" };
    case "setup.owner":
      return { text: t("activity.setup.owner", "{actor} set up OwnWing", v), tone: "ok" };
    case "setup.done":
      return { text: t("activity.setup.done", "{actor} chose a passcode from a setup link", v), tone: "ok" };
    case "passkey.add":
      return { text: t("activity.passkey.add", "{actor} turned on a passkey", v), tone: "ok" };
    case "passkey.remove":
      return { text: t("activity.passkey.remove", "{actor} removed a passkey", v), tone: "" };
    case "device.signout":
      return { text: t("activity.device.signout", "{actor} signed a device out", v), tone: "" };
    case "account.passcode":
      return { text: actorYou ? t("activity.account.passcode.you", "You changed your passcode") : t("activity.account.passcode", "{actor} changed their passcode", v), tone: "" };
    case "admin.create":
      return { text: t("activity.admin.create", "{actor} invited {subject}", v), tone: "admin" };
    case "admin.edit":
      return { text: subjectYou ? t("activity.admin.edit.you", "{actor} changed your account", v) : t("activity.admin.edit", "{actor} changed {subject}'s account", v), tone: "admin" };
    case "admin.suspend":
      return { text: t("activity.admin.suspend", "{actor} paused {subject}", v), tone: "admin" };
    case "admin.resume":
      return { text: t("activity.admin.resume", "{actor} resumed {subject}", v), tone: "admin" };
    case "admin.reset":
      return {
        text: t("activity.admin.reset", "{actor} made a new sign-in link for {subject}{out, select, yes { and signed them out everywhere} other {}}{totp, select, yes { (two-step codes off)} other {}}", { ...v, out: d.signOutEverywhere ? "yes" : "no", totp: d.forgetTotp ? "yes" : "no" }),
        tone: "admin",
      };
    case "admin.remove":
      return { text: t("activity.admin.remove", "{actor} removed {account}", { actor, account: d.username ? String(d.username) : t("activity.an_account", "an account") }), tone: "admin" };
    case "admin.erase":
      return { text: t("activity.admin.erase", "{actor} {done, select, yes {removed {account} for good} other {couldn't remove {account} for good}}", { actor, done: d.state === "done" ? "yes" : "no", account: d.username ? String(d.username) : t("activity.an_account", "an account") }), tone: "admin" };
    case "admin.role":
      return { text: t("activity.admin.role", "{actor} saved the role {name}", v), tone: "admin" };
    case "admin.role.delete":
      return { text: t("activity.admin.role_delete", "{actor} deleted a role", v), tone: "admin" };
    case "cli.reset":
      return { text: t("activity.cli.reset", "A sign-in link for {subject} was made on the server", v), tone: "admin" };
    case "signin.locked": {
      const who = e.subject ? (subjectYou ? t("activity.your_account.cap", "Your account") : t("activity.account_of", "{name}'s account", { name: subject })) : username ? `@${username}` : t("activity.an_account.cap", "An account");
      const minutes = Math.ceil(Number(d.seconds ?? 60) / 60);
      return { text: t("activity.signin.locked", "{who} was locked for {minutes, plural, one {# minute} other {# minutes}} after wrong tries", { who, minutes }), tone: "off" };
    }
    case "signin.throttled":
      if (!d.locked) return { text: t("activity.signin.throttled", "Too many sign-in tries; slowed down"), tone: "off" };
      return { text: username ? t("activity.signin.locked_refused_user", "A sign-in to a locked account was refused (@{username})", { username }) : t("activity.signin.locked_refused", "A sign-in to a locked account was refused"), tone: "off" };
    case "account.totp.on":
      return { text: t("activity.totp.on", "{actor} turned on two-step codes", v), tone: "ok" };
    case "account.totp.off":
      return { text: t("activity.totp.off", "{actor} turned off two-step codes", v), tone: "" };
    case "token.reuse":
      return { text: e.subject ? t("activity.token.reuse_for", "A copied sign-in was caught for {account}; that device was signed out", { account: subjectYou ? t("activity.your_account", "your account") : subject }) : t("activity.token.reuse", "A copied sign-in was caught; that device was signed out"), tone: "off" };
    case "token.upgrade":
      return { text: t("activity.token.upgrade", "{actor} traded a phone's device token for refresh tokens", v), tone: "" };
    case "token.revoke":
      return { text: t("activity.token.revoke", "{actor} signed {app} out", { actor, app: clientApp }), tone: "" };
    case "stepup":
      return { text: d.method === "bio" ? t("activity.stepup.bio", "{actor} confirmed with quick sign-in on a phone", v) : t("activity.stepup.passcode", "{actor} confirmed with a passcode on a phone", v), tone: "ok" };
    case "stepup.failed":
      return { text: actorYou ? t("activity.stepup.failed.you", "A quick sign-in confirmation from your phone was refused") : t("activity.stepup.failed", "A quick sign-in confirmation from {actor}'s phone was refused", v), tone: "off" };
    case "device.stepup.key":
      return { text: t("activity.device.stepup_key", "{actor} set up quick sign-in confirmation on a phone", v), tone: "" };
    case "site.signin":
      return { text: t("activity.site.signin", "{actor} opened the protected site {host}", v), tone: "" };
    case "admin.app.create":
      return { text: t("activity.admin.site_create", "{actor} protected the site {host}", v), tone: "admin" };
    case "admin.app.delete":
      return { text: t("activity.admin.site_delete", "{actor} removed the protected site {host}", { actor, host: String(e.subject ?? "") }), tone: "admin" };
    case "agent.register":
      return { text: t("activity.agent.register", "An agent registered: {name}", v), tone: "" };
    case "agent.connect":
      return { text: t("activity.agent.connect", "{actor} connected the agent {name}", v), tone: "" };
    case "agent.edit":
      return { text: t("activity.agent.edit", "{actor} changed what {name} may do", v), tone: "" };
    case "agent.deny":
      return { text: t("activity.agent.deny", "{actor} didn't connect {name}", v), tone: "off" };
    case "agent.revoke":
      return { text: t("activity.agent.revoke", "{actor} disconnected {name}", v), tone: "off" };
    case "agent.signin":
      return { text: t("activity.agent.signin", "{name} signed in as {actor}", { ...v, actor: actorYou ? t("activity.you.object", "you") : actor }), tone: "" };
    case "agent.call":
      return { text: t("activity.agent.call", "{name} used {tool} in {app}{targets, select, none {} other { on {targets}}}", { ...v, tool: String(d.tool ?? ""), targets: Array.isArray(d.targets) && d.targets.length ? d.targets.join(", ") : "none" }), tone: d.result === "ok" ? "" : "off" };
    case "consent.give":
      return { text: t("activity.consent.give", "{actor} allowed {app}", v), tone: "" };
    case "signout":
      return { text: t("activity.signout", "{actor} signed out", v), tone: "" };
    case "oauth.client.failed":
      return { text: t("activity.oauth.client_failed", "{app} sent a wrong client secret", { app: appName[String(e.subject ?? "")] ?? t("activity.an_app.cap", "An app") }), tone: "off" };
    case "admin.group":
      return { text: t("activity.admin.group", "{actor} saved the group {name}", v), tone: "admin" };
    case "admin.group.delete":
      return { text: t("activity.admin.group_delete", "{actor} deleted a group", v), tone: "admin" };
    case "admin.app":
      return { text: t("activity.admin.app", "{actor} changed {app}", { actor, app: subjectApp }), tone: "admin" };
    case "admin.app.secret":
      return { text: d.remove ? t("activity.admin.secret_remove", "{actor} removed the client secret for {app}", { actor, app: subjectApp }) : t("activity.admin.secret_new", "{actor} made a new client secret for {app}", { actor, app: subjectApp }), tone: "admin" };
    default:
      return { text: e.event, tone: "" };
  }
}

/** Admins: everything that happened at OwnWing ID, newest first, for everyone or one person. */
export function Activity({ me, sub }: PaneProps & { sub: string }) {
  const { data: pd } = useApi<{ people: Person[] }>("/api/admin/people");
  const people = pd?.people ?? [];
  const [events, setEvents] = useState<AuditEvent[] | null>(null);
  const [more, setMore] = useState(true);
  const self = me.user!.sub;

  const load = useCallback(async (before?: number) => {
    const q = new URLSearchParams({ limit: "60" });
    if (sub) q.set("sub", sub);
    if (before) q.set("before", String(before));
    const r = await call<{ events: AuditEvent[] }>("GET", `/api/admin/audit?${q}`);
    if (!r.ok) return;
    setMore(r.data.events.length === 60);
    setEvents((prev) => (before && prev ? [...prev, ...r.data.events] : r.data.events));
  }, [sub]);

  useEffect(() => {
    document.title = t("activity.doc", "Activity · OwnWing ID");
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load();
  }, [load]);

  const names: Record<string, string> = Object.fromEntries(people.map((p) => [p.sub, p.name]));

  return (
    <>
      <NavBar title={t("activity.title", "Activity")} />
      <Group>
        <Row
          icon={<Chip glyph="people" color="indigo" />}
          title={t("activity.showing", "Showing")}
          trailing={
            <Picker
              label={t("activity.whose", "Whose activity")}
              value={sub}
              options={[{ id: "", label: t("activity.everyone", "Everyone") }, ...people.map((p) => ({ id: p.sub, label: p.name }))]}
              onChange={(v) => navigate(v ? `/activity?sub=${v}` : "/activity", true)}
            />
          }
        />
      </Group>
      <Group foot={t("activity.foot", "Sign-ins and lockouts, apps opened, setup links, copied sign-ins caught, and every change to people, groups, roles and applications. Kept on your server in OwnWing ID's data folder.")}>
        {events === null && <li><div className="row empty" style={{ justifyContent: "center" }}><Spinner /></div></li>}
        {events?.length === 0 && <li><div className="row empty">{t("activity.empty", "Nothing yet.")}</div></li>}
        {events?.map((e, i) => {
          const d = describe(e, names, self, t("activity.removed_account", "A removed account"));
          return (
            <Row
              key={`${e.at}-${i}`}
              icon={<span className={`dot ${d.tone}`} style={{ margin: "0 4px" }} />}
              title={d.text}
              sub={e.ip ? t("activity.from_ip", "from {ip}", { ip: e.ip }) : undefined}
              value={<time className="caption" dateTime={new Date(e.at).toISOString()} title={tr().date(e.at, { dateStyle: "medium", timeStyle: "short" })}>{ago(e.at)}</time>}
            />
          );
        })}
        {events && events.length > 0 && more && <Row tone="action" center title={t("activity.older", "Show older")} onClick={() => load(events[events.length - 1].at)} />}
      </Group>
    </>
  );
}
