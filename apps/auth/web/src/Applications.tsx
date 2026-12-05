import { useEffect, useMemo, useState } from "react";
import { t, tr } from "./i18n";
import { ago, call, coreText, kindLabel, type AccountKind, type Application, type Group as Team, type Person, type Role } from "./api";
import { AppMark, Glyph } from "./marks";
import type { Catalog } from "./People";
import { navigate } from "./router";
import type { PaneProps } from "./Settings";
import { Avatar, Chip, FieldRow, Group, NavBar, Row, Sheet, Spinner, Toggle, useApi, useConfirm } from "./ui";

const sso = () => ({ href: "/sso", label: t("settings.sso", "Single sign-on") });
const lines = (s: string) => s.split("\n").map((l) => l.trim()).filter(Boolean);

function useTitle(title: string) {
  useEffect(() => {
    document.title = t("ui.doc", "{page} · OwnWing ID", { page: title });
  }, [title]);
}

function useSso() {
  const apps = useApi<{ apps: Application[] }>("/api/admin/apps");
  const catalog = useApi<Catalog>("/api/admin/roles");
  const people = useApi<{ people: Person[] }>("/api/admin/people");
  const groups = useApi<{ groups: Team[] }>("/api/admin/groups");
  const reload = async () => {
    await Promise.all([apps.reload(), catalog.reload(), people.reload(), groups.reload()]);
  };
  return { apps: apps.data?.apps ?? null, catalog: catalog.data, people: people.data?.people ?? [], groups: groups.data?.groups ?? [], reload };
}

const kindWord = (a: Application) => (a.kind === "native" ? t("sso.kind.native", "Phone app") : a.kind === "proxy" ? t("sso.kind.proxy", "Protected site") : t("sso.kind.web", "Web app"));

/** Admins: every application that signs people in through OwnWing ID (the server's
 * `applications.rs`), the sites it protects, and each app's roles. */
export function SingleSignOn() {
  useTitle(t("settings.sso", "Single sign-on"));
  const { apps, reload } = useSso();
  const [adding, setAdding] = useState(false);
  if (!apps) return <NavBar title={t("settings.sso", "Single sign-on")} />;
  const signIn = apps.filter((a) => a.kind !== "proxy");
  const sites = apps.filter((a) => a.kind === "proxy");
  return (
    <>
      <NavBar title={t("settings.sso", "Single sign-on")} sub={t("sso.sub", "Each signs people in through OwnWing ID with OpenID Connect: a one-time code and PKCE, never a password.")} />
      <Group head={t("sso.apps", "Applications")} foot={t("sso.apps.foot", "Who may use an app is set per person and group in People & groups; what a role lets them do, in the app. Turning an app off, or back to owner only, signs out everyone it shuts out at once.")}>
        {signIn.map((a) => (
          <Row
            key={a.id}
            lead="mark"
            icon={<AppMark id={a.id} size={29} plain={a.kind !== "web"} />}
            title={a.name}
            sub={a.kind === "native" ? t("sso.sub.native", "{kind} · {n, plural, one {# signed-in device} other {# signed-in devices}}", { kind: kindWord(a), n: a.people }) : t("sso.sub.web", "{n, plural, one {# person} other {# people}}{asks, select, yes { · asks first} other {}}{owner, select, yes { · owner only} other {}}", { n: a.people, asks: a.consent === "explicit" ? "yes" : "no", owner: !a.multiUser ? "yes" : "no" })}
            value={!a.enabled ? <span className="state"><span className="dot off" />{t("sso.off", "Off")}</span> : undefined}
            href={`/sso/apps/${encodeURIComponent(a.id)}`}
          />
        ))}
      </Group>
      <Group head={t("sso.sites", "Protected sites")} foot={t("sso.sites.foot", "Sites with no sign-in of their own (a status page, an admin panel…): your proxy asks OwnWing ID about every request, so only the people you choose get in. Each needs a snippet in its proxy configuration, shown in the site.")}>
        {sites.length === 0 && <li><div className="row empty">{t("sso.sites.empty", "No protected sites yet.")}</div></li>}
        {sites.map((a) => (
          <Row
            key={a.id}
            lead="mark"
            icon={<AppMark id={a.id} size={29} site />}
            title={a.name}
            sub={t("sso.site.sub", "{host} · {n, plural, one {# person} other {# people}}", { host: a.host ?? "", n: a.people })}
            value={!a.enabled ? <span className="state"><span className="dot off" />{t("sso.off", "Off")}</span> : undefined}
            href={`/sso/sites/${encodeURIComponent(a.id)}`}
          />
        ))}
        <Row tone="action" title={t("sso.site.add", "Protect a site…")} onClick={() => setAdding(true)} />
      </Group>
      {adding && <AddSiteSheet onClose={() => setAdding(false)} onDone={(id) => { setAdding(false); void reload().then(() => navigate(`/sso/sites/${encodeURIComponent(id)}`)); }} />}
    </>
  );
}

/** One application: on, ready for everyone, asking first, its roles, addresses, tokens, secret. */
export function AppPage({ id }: PaneProps & { id: string }) {
  const { apps, catalog, reload } = useSso();
  const app = apps?.find((a) => a.id === id);
  useTitle(app?.name ?? t("sso.app", "Application"));
  if (!apps) return <NavBar back={sso()} title={<Spinner />} />;
  if (!app || app.kind === "proxy") return (<><NavBar back={sso()} title={t("sso.app", "Application")} /><Group><li><div className="row empty">{t("sso.app.none", "No such application.")}</div></li></Group></>);
  return <AppForm key={app.id} app={app} catalog={catalog} onChanged={reload} />;
}

function AppForm({ app, catalog, onChanged }: { app: Application; catalog: Catalog | null; onChanged: () => Promise<void> }) {
  const [redirects, setRedirects] = useState(app.redirectUris.join("\n"));
  const [logouts, setLogouts] = useState(app.postLogoutUris.join("\n"));
  const [events, setEvents] = useState(app.eventsUrl ?? "");
  const [idSeconds, setIdSeconds] = useState(app.idTokenSeconds);
  const [accessMinutes, setAccessMinutes] = useState(Math.round(app.accessTokenSeconds / 60));
  const [idle, setIdle] = useState(app.refreshIdleDays);
  const [max, setMax] = useState(app.refreshMaxDays);
  const [consent, setConsent] = useState(app.consent);
  const [flags, setFlags] = useState({ enabled: app.enabled, multiUser: app.multiUser, sessionLogout: app.sessionLogout });
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [secret, setSecret] = useState<string | null>(null);
  const { confirm, dialog } = useConfirm();
  const web = app.kind === "web";
  const entry = catalog?.apps.find((a) => a.id === app.id);
  const roles = catalog?.roles.filter((r) => r.app === app.id) ?? [];

  const changes: Record<string, unknown> = {};
  if (lines(redirects).join("\n") !== app.redirectUris.join("\n")) changes.redirectUris = lines(redirects);
  if (lines(logouts).join("\n") !== app.postLogoutUris.join("\n")) changes.postLogoutUris = lines(logouts);
  if (events.trim() !== (app.eventsUrl ?? "")) changes.eventsUrl = events.trim() || null;
  if (idSeconds !== app.idTokenSeconds) changes.idTokenSeconds = idSeconds;
  if (accessMinutes * 60 !== app.accessTokenSeconds) changes.accessTokenSeconds = accessMinutes * 60;
  if (idle !== app.refreshIdleDays) changes.refreshIdleDays = idle;
  if (max !== app.refreshMaxDays) changes.refreshMaxDays = max;
  if (consent !== app.consent) changes.consent = consent;
  for (const k of Object.keys(flags) as (keyof typeof flags)[]) if (flags[k] !== app[k]) changes[k] = flags[k];
  const dirty = Object.keys(changes).length > 0;

  async function save() {
    setBusy("save");
    setError(null);
    const r = await call("PATCH", `/api/admin/apps/${app.id}`, changes);
    setBusy(null);
    if (!r.ok) return setError(r.error);
    setSaved(true);
    setTimeout(() => setSaved(false), 2500);
    void onChanged();
  }

  async function newSecret(remove: boolean) {
    const ok = remove
      ? await confirm({ title: t("secret.remove.title", "Remove the client secret?"), message: t("secret.remove.message", "{app} proves itself with PKCE alone from then on. Take the secret out of its .env too.", { app: app.name }), confirm: t("ui.remove", "Remove"), destructive: true })
      : app.hasSecret
        ? await confirm({ title: t("secret.replace.title", "Replace the client secret?"), message: t("secret.replace.message", "The old one stops working at once: {app} can't sign anyone in until its .env has the new one.", { app: app.name }), confirm: t("secret.replace.confirm", "Replace"), destructive: true })
        : true;
    if (!ok) return;
    setBusy("secret");
    setError(null);
    const r = await call<{ secret: string | null }>("POST", `/api/admin/apps/${app.id}/secret`, { remove });
    setBusy(null);
    if (!r.ok) return setError(r.error);
    setSecret(r.data.secret);
    void onChanged();
  }

  const defaults = entry?.defaults ? (Object.entries(entry.defaults) as [AccountKind, string][]) : [];

  return (
    <>
      <NavBar back={sso()} title={<span className="sr">{app.name}</span>} trailing={dirty && <button className="text-btn bold" disabled={busy !== null} onClick={save}>{busy === "save" ? <Spinner /> : t("ui.save", "Save")}</button>} />
      <header className="hero">
        <AppMark id={app.id} size={72} plain={!web} />
        <h1 className="title-2">{app.name}</h1>
        <p className="footnote">{t("sso.app.line", "{kind} · {auth, select, secret {confidential (secret + PKCE)} other {public (PKCE)}} · changed {when}", { kind: kindWord(app), auth: app.clientAuth === "secret" ? "secret" : "none", when: ago(app.updatedAt) })}</p>
      </header>
      {saved && <p className="message ok" role="status" style={{ marginBottom: 20 }}>{t("ui.saved", "Saved.")}</p>}
      {error && <p className="message error" role="alert" style={{ marginBottom: 20 }}>{error}</p>}

      <Group foot={web ? t("sso.on.foot.web", "Off: nobody can sign in to it, and everyone in it is signed out. Ready for everyone: it keeps each person's things apart; off, only the owner may use it.") : t("sso.on.foot", "Off: nobody can sign in to it, and everyone in it is signed out.")}>
        <Row title={t("sso.client_id", "Client id")} value={<code>{app.id}</code>} />
        <Row title={t("sso.on", "On")} trailing={<Toggle label={t("sso.on", "On")} checked={flags.enabled} onChange={(v) => setFlags({ ...flags, enabled: v })} />} />
        {web && <Row title={t("sso.multi", "Ready for everyone")} trailing={<Toggle label={t("sso.multi", "Ready for everyone")} checked={flags.multiUser} onChange={(v) => setFlags({ ...flags, multiUser: v })} />} />}
      </Group>

      <Group head={t("sso.consent", "Ask before opening")} foot={consent === "explicit" ? t("sso.consent.foot.explicit", "Each person agrees once to what it may do; again if that grows.") : t("sso.consent.foot.implicit", "Our own apps: opening one needs no question.")}>
        <Row title={t("sso.consent.no", "Don't ask")} check={consent === "implicit"} onClick={() => setConsent("implicit")} />
        <Row title={t("sso.consent.yes", "Ask first")} check={consent === "explicit"} onClick={() => setConsent("explicit")} />
      </Group>

      {entry && (
        <Group head={t("sso.roles", "Roles")} foot={t("sso.roles.foot", "A role is what someone may do in this app. Presets come with the app and are fixed; your own roles can be changed, and everyone who has one is signed in again with the change.")}>
          {roles.map((r) => (
            <Row
              key={r.id}
              icon={<Chip glyph="tag" color={r.builtin ? "gray" : "blue"} />}
              title={coreText(r.name)}
              sub={r.scopes.map((s) => coreText(entry.scopes.find((x) => x.id === s)?.label ?? s)).join(" · ")}
              value={r.builtin ? t("sso.preset", "Preset") : undefined}
              href={`/sso/roles/${encodeURIComponent(r.id)}`}
            />
          ))}
          <Row tone="action" title={t("sso.role.new", "New role…")} href={`/sso/roles/new?app=${encodeURIComponent(app.id)}`} chevron={false} />
        </Group>
      )}
      {entry && defaults.length > 0 && (
        <Group head={t("sso.defaults", "New accounts get")} foot={t("sso.defaults.foot", "The role each kind of account starts with in this app, unless you choose another.")}>
          {defaults.map(([k, r]) => <Row key={k} title={kindLabel(k)} value={coreText(roles.find((x) => x.id === r)?.name ?? r)} />)}
        </Group>
      )}

      <Group head={t("sso.redirects", "Redirect addresses")} foot={t("sso.redirects.foot", "One per line, matched exactly: where a sign-in sends people back with their code.")}>
        <li><div className="row block"><textarea dir="ltr" aria-label={t("sso.redirects", "Redirect addresses")} rows={Math.max(2, lines(redirects).length + 1)} value={redirects} onChange={(e) => setRedirects(e.target.value)} spellCheck={false} /></div></li>
      </Group>
      {web && (
        <Group head={t("sso.logouts", "Sign-out addresses")} foot={t("sso.logouts.foot", "Where \"Sign out\" may send people back afterwards.")}>
          <li><div className="row block"><textarea dir="ltr" aria-label={t("sso.logouts", "Sign-out addresses")} rows={2} value={logouts} onChange={(e) => setLogouts(e.target.value)} spellCheck={false} /></div></li>
        </Group>
      )}
      {web && (
        <Group head={t("sso.events", "Events")} foot={t("sso.events.foot", "On the server's own network: where OwnWing ID tells it to drop someone (POST …/auth/events).")}>
          <FieldRow label={t("server.address", "Address")} value={events} onChange={setEvents} placeholder="http://photos:8080" spellCheck={false} />
        </Group>
      )}

      <Group head={t("sso.tokens", "Tokens")} foot={t("sso.tokens.foot", "Refresh tokens change at every use; one used twice signs that device out everywhere. 0 and 0: none.")}>
        <NumberRow label={t("sso.token.id", "Sign-in token")} unit={t("sso.unit.s", "s")} value={idSeconds} min={30} max={300} onChange={setIdSeconds} />
        <NumberRow label={t("sso.token.access", "Access token")} unit={t("sso.unit.min", "min")} value={accessMinutes} min={1} max={60} onChange={setAccessMinutes} />
        <NumberRow label={t("sso.token.idle", "Signed out when unused for")} unit={t("sso.unit.days", "days")} value={idle} min={0} max={365} onChange={setIdle} />
        <NumberRow label={t("sso.token.max", "Signed out after at most")} unit={t("sso.unit.days", "days")} value={max} min={0} max={365} onChange={setMax} />
      </Group>

      <Group head={t("sso.sessions", "Sessions")} foot={web ? t("sso.sessions.foot.web", "It understands the logout event, so signing one device out leaves the others signed in.") : t("sso.sessions.foot", "Each phone, iPad or Mac is its own session, listed on its person's account page.")}>
        {web ? <Row title={t("sso.session_logout", "Drops one session at a time")} trailing={<Toggle label={t("sso.session_logout", "Drops one session at a time")} checked={flags.sessionLogout} onChange={(v) => setFlags({ ...flags, sessionLogout: v })} />} /> : <Row title={t("sso.per_device", "One session per device")} value={t("sso.always", "Always")} />}
      </Group>

      {web && (
        <Group head={t("sso.secret", "Client secret")} foot={secret ? t("sso.secret.foot.shown", "Shown once. Put it in the app's .env, then redeploy it.") : app.hasSecret ? t("sso.secret.foot.set", "It must send its secret with every code it trades in.") : t("sso.secret.foot.none", "None: the app proves itself with PKCE alone, which is enough for an app on your own server.")}>
          <Row title={t("sso.secret.row", "Secret")} value={app.hasSecret ? t("sso.secret.set", "Set") : t("sso.secret.none", "None")} />
          {secret && (
            <li><div className="row block"><div className="linkbox"><code>{secret}</code><button className="btn primary small" onClick={() => navigator.clipboard.writeText(secret)}>{t("ui.copy", "Copy")}</button></div></div></li>
          )}
          <Row tone="action" title={busy === "secret" ? <Spinner /> : app.hasSecret ? t("sso.secret.new", "New secret") : t("sso.secret.give", "Give it a secret")} onClick={() => newSecret(false)} disabled={busy !== null} />
          {app.hasSecret && <Row tone="danger" title={t("sso.secret.remove", "Remove the secret")} onClick={() => newSecret(true)} disabled={busy !== null} />}
        </Group>
      )}

      <Group>
        <Row icon={<Chip glyph="clock" color="red" />} title={t("activity.title", "Activity")} href="/activity" />
      </Group>
      {dialog}
    </>
  );
}

function NumberRow({ label, unit, value, min, max, onChange }: { label: string; unit: string; value: number; min: number; max: number; onChange: (n: number) => void }) {
  return (
    <li>
      <label className="row">
        <span className="text"><span className="title">{label}</span></span>
        <input className="inline number num" type="number" inputMode="numeric" min={min} max={max} value={value} onChange={(e) => onChange(Math.max(min, Math.min(max, Number(e.target.value) || 0)))} />
        <span className="unit">{unit}</span>
      </label>
    </li>
  );
}

/** A protected site: on or off, who may open it, the proxy snippet, removing it. */
export function SitePage({ id }: PaneProps & { id: string }) {
  const { apps, people, groups, reload } = useSso();
  const app = apps?.find((a) => a.id === id);
  useTitle(app?.name ?? t("sso.kind.proxy", "Protected site"));
  if (!apps) return <NavBar back={sso()} title={<Spinner />} />;
  if (!app || app.kind !== "proxy") return (<><NavBar back={sso()} title={t("sso.kind.proxy", "Protected site")} /><Group><li><div className="row empty">{t("sso.site.none", "No such site.")}</div></li></Group></>);
  return <SiteForm key={app.id} app={app} people={people} groups={groups} onChanged={reload} />;
}

function SiteForm({ app, people, groups, onChanged }: { app: Application; people: Person[]; groups: Team[]; onChanged: () => Promise<void> }) {
  const [allow, setAllow] = useState(app.allow ?? { admins: true, groups: [], people: [] });
  const [enabled, setEnabled] = useState(app.enabled);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const { confirm, dialog } = useConfirm();
  const dirty = JSON.stringify(allow) !== JSON.stringify(app.allow) || enabled !== app.enabled;
  const toggle = (list: string[], id: string, on: boolean) => (on ? [...list, id] : list.filter((x) => x !== id));

  async function save() {
    setBusy("save");
    setError(null);
    const r = await call("PATCH", `/api/admin/apps/${app.id}`, { allow, enabled });
    setBusy(null);
    if (!r.ok) return setError(r.error);
    void onChanged();
  }

  async function remove() {
    if (!(await confirm({ title: t("site.remove.title", "Remove {app}?", { app: app.name }), message: t("site.remove.message", "OwnWing ID stops guarding it. Take its snippet out of your proxy too, or nobody gets in."), confirm: t("ui.remove", "Remove"), destructive: true }))) return;
    const r = await call("DELETE", `/api/admin/apps/${app.id}`);
    if (!r.ok) return setError(r.error);
    await onChanged();
    navigate("/sso");
  }

  return (
    <>
      <NavBar back={sso()} title={<span className="sr">{app.name}</span>} trailing={dirty && <button className="text-btn bold" disabled={busy !== null} onClick={save}>{busy === "save" ? <Spinner /> : t("ui.save", "Save")}</button>} />
      <header className="hero">
        <AppMark id={app.id} size={72} site />
        <h1 className="title-2">{app.name}</h1>
        <p className="footnote"><a href={`https://${app.host}/`} target="_blank" rel="noopener" dir="ltr">{app.host}</a> · {t("sso.changed", "changed {when}", { when: ago(app.updatedAt) })}</p>
      </header>
      {error && <p className="message error" role="alert" style={{ marginBottom: 20 }}>{error}</p>}
      <Group foot={t("site.on.foot", "Off: nobody gets in, even signed in.")}>
        <Row title={t("sso.on", "On")} trailing={<Toggle label={t("sso.on", "On")} checked={enabled} onChange={setEnabled} />} />
      </Group>
      <Group head={t("site.who", "Who may open it")} foot={t("site.who.foot", "Taking someone off shuts the site for them within seconds.")}>
        <Row icon={<Chip glyph="shield" color="blue" />} title={t("site.admins", "Every admin")} sub={t("site.admins.sub", "You and anyone else whose account is an admin's.")} trailing={<Toggle label={t("site.admins", "Every admin")} checked={allow.admins} onChange={(v) => setAllow({ ...allow, admins: v })} />} />
        {groups.map((g) => (
          <Row key={g.id} icon={<Chip glyph="people" color="indigo" />} title={g.name} sub={t("site.group.sub", "Group · {n, plural, one {# person} other {# people}}", { n: g.members.length })} trailing={<Toggle label={g.name} checked={allow.groups.includes(g.id)} onChange={(v) => setAllow({ ...allow, groups: toggle(allow.groups, g.id, v) })} />} />
        ))}
        {people.filter((p) => p.kind !== "admin" && p.status !== "suspended").map((p) => (
          <Row key={p.sub} lead="avatar" icon={<Avatar name={p.name} seed={p.sub} size={29} />} title={p.name} sub={t("people.sub.kind", "@{username} · {kind}", { username: p.username, kind: kindLabel(p.kind) })} trailing={<Toggle label={p.name} checked={allow.people.includes(p.sub)} onChange={(v) => setAllow({ ...allow, people: toggle(allow.people, p.sub, v) })} />} />
        ))}
      </Group>
      <Group head={t("site.proxy", "In your proxy")} foot={t("site.proxy.foot", "If the site's own port is published on the server, it still answers there directly; OwnWing ID only guards its address.")}>
        <li><div className="row block">
          <p className="footnote">{t("site.proxy.how", "Add this to the server block of {host} (in Nginx Proxy Manager: Hosts › Proxy Hosts › {host} › Edit › Advanced › \"Custom Nginx Configuration\") and save. Until then the site isn't protected.", { host: app.host ?? "" })}</p>
          <pre className="well" dir="ltr" style={{ margin: 0 }}>{app.npmSnippet}</pre>
        </div></li>
        <Row tone="action" icon={<span className="chip" style={{ background: "none", color: "var(--accent)" }}><Glyph kind={copied ? "check" : "copy"} size={20} weight={2} /></span>} title={copied ? t("ui.copied", "Copied") : t("site.copy", "Copy the snippet")} onClick={() => { void navigator.clipboard.writeText(app.npmSnippet ?? ""); setCopied(true); setTimeout(() => setCopied(false), 2000); }} />
      </Group>
      {!app.builtin && (
        <Group>
          <Row tone="danger" center title={t("site.remove", "Remove site")} onClick={remove} />
        </Group>
      )}
      {dialog}
    </>
  );
}

function AddSiteSheet({ onClose, onDone }: { onClose: () => void; onDone: (id: string) => void }) {
  const [name, setName] = useState("");
  const [host, setHost] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const id = host.split(".")[0]?.toLowerCase().replace(/[^a-z0-9-]/g, "") ?? "";

  async function create(e?: React.FormEvent) {
    e?.preventDefault();
    setBusy(true);
    setError(null);
    const r = await call<{ app: Application }>("POST", "/api/admin/apps", { id, name, host: host.trim().toLowerCase() });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    onDone(r.data.app.id);
  }

  return (
    <Sheet title={t("site.add.sheet", "Protect a Site")} onClose={onClose} action={<button className="text-btn bold" disabled={busy || !name.trim() || !id} onClick={() => create()}>{busy ? <Spinner /> : t("ui.add", "Add")}</button>}>
      <form onSubmit={create}>
        <Group foot={t("site.add.foot", "A host your proxy serves; never OwnWing ID's own host, or the proxy's admin page. Admins may open it to start with; choose others next, then paste its snippet into your proxy.")} footTone={undefined}>
          <FieldRow label={t("account.name", "Name")} value={name} onChange={setName} placeholder="Pi-hole" autoFocus required maxLength={40} />
          <FieldRow label={t("server.address", "Address")} dir="ltr" value={host} onChange={setHost} placeholder="status.example.com" autoCapitalize="none" spellCheck={false} required />
        </Group>
        {error && <p className="message error" role="alert" style={{ marginTop: 16 }}>{error}</p>}
        <button type="submit" hidden />
      </form>
    </Sheet>
  );
}

/** A role: the app it's for, its name, what it lets people do. Presets are read-only. */
export function RolePage({ id, app }: PaneProps & { id: string; app: string | null }) {
  const { catalog, people, reload } = useSso();
  const existing = id === "new" ? null : catalog?.roles.find((r) => r.id === id) ?? null;
  useTitle(existing?.name ?? t("role.new", "New role"));
  if (!catalog) return <NavBar back={sso()} title={<Spinner />} />;
  if (id !== "new" && !existing) return (<><NavBar back={sso()} title={t("role.one", "Role")} /><Group><li><div className="row empty">{t("role.gone", "This role is gone.")}</div></li></Group></>);
  return <RoleForm key={existing?.id ?? `new:${app}`} existing={existing} start={app} catalog={catalog} people={people} onChanged={reload} />;
}

function RoleForm({ existing, start, catalog, people, onChanged }: { existing: Role | null; start: string | null; catalog: Catalog; people: Person[]; onChanged: () => Promise<void> }) {
  const [app, setApp] = useState(existing?.app ?? (catalog.apps.some((a) => a.id === start) ? start! : catalog.apps[0]?.id ?? ""));
  const [name, setName] = useState(existing?.name ?? "");
  const [scopes, setScopes] = useState<string[]>(existing?.scopes ?? []);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { confirm, dialog } = useConfirm();
  const a = catalog.apps.find((x) => x.id === app)!;
  const using = useMemo(() => (existing ? people.filter((p) => Object.values(p.apps).includes(existing.id)) : []), [existing, people]);
  const locked = !!existing?.builtin;
  const back = { href: `/sso/apps/${encodeURIComponent(app)}`, label: a?.name ?? t("settings.sso", "Single sign-on") };
  const dirty = !existing || name !== existing.name || [...scopes].sort().join() !== [...existing.scopes].sort().join();

  async function save() {
    setBusy(true);
    setError(null);
    const r = existing ? await call("PUT", `/api/admin/roles/${existing.id}`, { name, scopes }) : await call("POST", "/api/admin/roles", { app, name, scopes });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    await onChanged();
    navigate(back.href);
  }

  async function del() {
    if (!existing) return;
    if (!(await confirm({ title: t("group.delete.title", "Delete {name}?", { name: existing.name }), message: t("role.delete.message", "Nobody has it, so nobody is signed out."), confirm: t("ui.delete", "Delete"), destructive: true }))) return;
    const r = await call("DELETE", `/api/admin/roles/${existing.id}`);
    if (!r.ok) return setError(r.error);
    await onChanged();
    navigate(back.href);
  }

  return (
    <>
      <NavBar back={back} title={existing ? coreText(existing.name) : t("role.new", "New role")} sub={locked ? t("role.preset", "A preset of {app}: it comes with the app and can't be changed.", { app: a.name }) : undefined} trailing={!locked && dirty && <button className="text-btn bold" disabled={busy || !name.trim() || scopes.length === 0} onClick={save}>{busy ? <Spinner /> : t("ui.save", "Save")}</button>} />
      {error && <p className="message error" role="alert" style={{ marginBottom: 20 }}>{error}</p>}
      {!existing && (
        <Group head={t("role.app", "App")}>
          {catalog.apps.map((x) => <Row key={x.id} lead="mark" icon={<AppMark id={x.id} size={29} />} title={x.name} check={app === x.id} onClick={() => { setApp(x.id); setScopes([]); }} />)}
        </Group>
      )}
      <Group>
        <FieldRow label={t("account.name", "Name")} value={name} onChange={setName} disabled={locked} maxLength={60} placeholder="Pi-hole only" />
      </Group>
      <Group head={t("role.can", "What it lets them do in {app}", { app: a.name })} foot={using.length > 0 ? t("role.using", "{names} {n, plural, one {has} other {have}} this role{locked, select, yes {} other {; saving signs them in again with the change}}.", { names: tr().list(using.map((p) => p.name)), n: using.length, locked: locked ? "yes" : "no" }) : undefined}>
        {a.scopes.map((s) => (
          <Row key={s.id} title={coreText(s.label)} sub={s.adminOnly ? t("role.admin_only", "Admin accounts only, whatever the role says") : undefined} trailing={<Toggle label={coreText(s.label)} disabled={locked} checked={scopes.includes(s.id)} onChange={(on) => setScopes(on ? [...scopes, s.id] : scopes.filter((x) => x !== s.id))} />} />
        ))}
      </Group>
      {existing && !locked && using.length === 0 && (
        <Group>
          <Row tone="danger" center title={t("role.delete", "Delete role")} onClick={del} />
        </Group>
      )}
      {dialog}
    </>
  );
}
