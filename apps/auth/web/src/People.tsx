import { useEffect, useState } from "react";
import { t, tr } from "./i18n";
import { call, coreText, kindAbout, kindAllows, kindLabel, type AccountKind, type AppCatalog, type AppId, type Group as Team, type Person, type Role } from "./api";
import { AppMark, Glyph, Mark } from "./marks";
import { navigate } from "./router";
import type { PaneProps } from "./Settings";
import { Avatar, Chip, FieldRow, Group, InviteLink, NavBar, Picker, Row, Sheet, Spinner, Toggle, useApi, useConfirm } from "./ui";
import { EraseSheet, PersonStorage } from "./workspace";

type Apps = Partial<Record<AppId, string>>;
export type Catalog = { apps: AppCatalog[]; roles: Role[] };
type Link = { link: string; expiresAt: number; purpose: "invite" | "reset"; name: string };

const kinds: AccountKind[] = ["member", "child", "guest", "admin"];
const people_ = () => ({ href: "/people", label: t("settings.people", "People & groups") });

/** The role a new account of each kind gets in each app unless you choose otherwise (the server's
 * `default_apps`: the core apps' own, an extension's from its manifest). */
function defaultsFor(kind: AccountKind, catalog: Catalog): Apps {
  const out: Apps = {};
  for (const a of catalog.apps) {
    const role = a.defaults?.[kind];
    if (role) out[a.id] = role;
  }
  return out;
}

const until = (ms: number) => tr().date(ms, { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

function useTitle(title: string) {
  useEffect(() => {
    document.title = t("ui.doc", "{page} · OwnWing ID", { page: title });
  }, [title]);
}

/** Everything the people pages read: people, the apps' roles, groups. */
function useAdmin() {
  const people = useApi<{ people: Person[] }>("/api/admin/people");
  const catalog = useApi<Catalog>("/api/admin/roles");
  const groups = useApi<{ groups: Team[] }>("/api/admin/groups");
  const reload = async () => {
    await Promise.all([people.reload(), catalog.reload(), groups.reload()]);
  };
  return { people: people.data?.people ?? null, catalog: catalog.data, groups: groups.data?.groups ?? [], reload };
}

/** A person's state, as a dot and a word. */
function State({ p }: { p: Person }) {
  if (p.owner) return <>{t("people.owner", "Owner")}</>;
  if (p.status === "invited") return <span className="state"><span className="dot warn" />{t("people.invited", "Invited")}</span>;
  if (p.status === "suspended") return <span className="state"><span className="dot" />{t("people.paused", "Paused")}</span>;
  return <>{kindLabel(p.kind)}</>;
}

/** Admins: everyone with an account, and the groups that give several people the same apps. */
export function People({ me }: PaneProps) {
  useTitle(t("settings.people", "People & groups"));
  const { people, catalog, groups, reload } = useAdmin();
  const [adding, setAdding] = useState(false);
  if (!people || !catalog) return <NavBar title={t("settings.people", "People & groups")} />;
  const waiting = people.filter((p) => p.status === "invited").length;
  const paused = people.filter((p) => p.status === "suspended").length;
  const summary = [people.length === 1 ? t("people.just_you", "Just you, so far") : t("people.count", "{n, plural, one {# person} other {# people}}", { n: people.length }), waiting && t("people.waiting", "{n, plural, one {# invite waiting} other {# invites waiting}}", { n: waiting }), paused && t("people.paused_count", "{n} paused", { n: paused })].filter(Boolean).join(" · ");

  return (
    <>
      <NavBar title={t("settings.people", "People & groups")} trailing={<button className="text-btn" onClick={() => setAdding(true)} aria-label={t("people.add.label", "Add a person")}><Glyph kind="plus" size={22} weight={2.2} /></button>} />
      <Group>
        <Row lead="mark" tall icon={<Mark kind="home" size={44} />} title={<strong>{t("people.yours", "Your OwnWing")}</strong>} sub={<><bdi dir="ltr">{location.host}</bdi> · {summary}</>} />
      </Group>
      <Group head={t("people.head", "People")} foot={t("people.foot", "Each person has their own private apps and data; you choose which apps they get and what they may do there.")}>
        {people.map((p) => (
          <Row
            key={p.sub}
            lead="avatar"
            icon={<Avatar name={p.name} seed={p.sub} size={36} />}
            title={p.sub === me.user!.sub ? t("people.name_you", "{name} (you)", { name: p.name }) : p.name}
            sub={Object.keys(p.apps).length ? t("people.sub.apps", "@{username} · {apps}", { username: p.username, apps: tr().list(catalog.apps.filter((a) => p.apps[a.id]).map((a) => a.name), { type: "unit" }) }) : t("people.sub.no_apps", "@{username} · no apps", { username: p.username })}
            value={<State p={p} />}
            href={`/people/${p.sub}`}
          />
        ))}
        <Row tone="action" title={t("people.add", "Add a person…")} onClick={() => setAdding(true)} />
      </Group>
      <Group head={t("people.groups", "Groups")} foot={t("people.groups.foot", "Someone in a group gets its apps on top of their own, still within what their kind of account allows (a child never gets public links).")}>
        {groups.length === 0 && <li><div className="row empty">{t("people.groups.empty", "No groups yet. A group gives everyone in it the same apps, such as \"Family\" with Photos and Files.")}</div></li>}
        {groups.map((g) => (
          <Row
            key={g.id}
            icon={<Chip glyph="people" color="indigo" />}
            title={g.name}
            sub={Object.keys(g.apps).length ? catalog.apps.filter((a) => g.apps[a.id]).map((a) => `${a.name} (${coreText(catalog.roles.find((r) => r.id === g.apps[a.id])?.name ?? "?")})`).join(" · ") : t("people.no_apps", "No apps")}
            value={t("people.count", "{n, plural, one {# person} other {# people}}", { n: g.members.length })}
            href={`/people/groups/${g.id}`}
          />
        ))}
        <Row tone="action" title={t("people.group.new", "New group…")} href="/people/groups/new" chevron={false} />
      </Group>
      {adding && <AddSheet catalog={catalog} onClose={() => setAdding(false)} onDone={reload} />}
    </>
  );
}

/** Per app: no access, or one of the roles a person of `kind` can use; and what that lets them do. */
function AppsPicker({ kind, apps, catalog, onChange, owner }: { kind: AccountKind; apps: Apps; catalog: Catalog; onChange: (a: Apps) => void; owner?: boolean }) {
  return (
    <>
      {catalog.apps.map((a) => {
        const adminOnly = (s: string) => a.scopes.find((x) => x.id === s)?.adminOnly ?? false;
        const usable = catalog.roles.filter((r) => r.app === a.id && r.scopes.some((s) => kindAllows(kind, a.id, s, adminOnly(s))));
        const chosen = catalog.roles.find((r) => r.id === apps[a.id]);
        const gets = chosen ? chosen.scopes.filter((s) => kindAllows(kind, a.id, s, adminOnly(s))) : [];
        return (
          <Row
            key={a.id}
            lead="mark"
            icon={<span style={{ opacity: !a.ready && !owner ? 0.5 : 1 }}><AppMark id={a.id} size={29} /></span>}
            title={<>{a.name}{!a.ready && !owner && <span className="caption"> · {t("people.coming_soon", "coming soon")}</span>}</>}
            sub={gets.length ? gets.map((s) => coreText(a.scopes.find((x) => x.id === s)?.label ?? s)).join(" · ") : undefined}
            trailing={
              <Picker
                label={t("people.role_of", "{app} role", { app: a.name })}
                value={apps[a.id] ?? ""}
                disabled={usable.length === 0}
                options={[{ id: "", label: t("people.no_access", "No access") }, ...usable.map((r) => ({ id: r.id, label: coreText(r.name) }))]}
                onChange={(v) => {
                  const next = { ...apps };
                  if (v) next[a.id] = v;
                  else delete next[a.id];
                  onChange(next);
                }}
              />
            }
          />
        );
      })}
    </>
  );
}
const comingSoon = (catalog: Catalog, owner?: boolean) => (catalog.apps.some((a) => !a.ready) && !owner ? "yes" : "no");

/** Keep only the roles a person of `kind` can still use. */
function fitApps(kind: AccountKind, apps: Apps, catalog: Catalog): Apps {
  const out: Apps = {};
  for (const [app, roleId] of Object.entries(apps) as [AppId, string][]) {
    const a = catalog.apps.find((x) => x.id === app);
    const r = catalog.roles.find((x) => x.id === roleId);
    if (a && r && r.scopes.some((s) => kindAllows(kind, app, s, a.scopes.find((x) => x.id === s)?.adminOnly ?? false))) out[app] = roleId;
  }
  return out;
}

const slug = (name: string) => name.trim().split(/\s+/)[0]?.toLowerCase().normalize("NFD").replace(/[^a-z0-9-]/g, "") ?? "";

/** Kind of account as checkmark rows; its footer says what it means. */
function KindPicker({ kind, onChange }: { kind: AccountKind; onChange: (k: AccountKind) => void }) {
  return (
    <Group head={t("people.kind", "Kind of account")} foot={kindAbout(kind)}>
      {kinds.map((k) => <Row key={k} title={kindLabel(k)} check={kind === k} onClick={() => onChange(k)} />)}
    </Group>
  );
}

function AddSheet({ catalog, onClose, onDone }: { catalog: Catalog; onClose: () => void; onDone: () => void }) {
  const [name, setName] = useState("");
  const [username, setUsername] = useState("");
  const [typed, setTyped] = useState(false);
  const [kind, setKind] = useState<AccountKind>("member");
  const [apps, setApps] = useState<Apps>(() => defaultsFor("member", catalog));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [link, setLink] = useState<Link | null>(null);

  async function create(e?: React.FormEvent) {
    e?.preventDefault();
    setBusy(true);
    setError(null);
    const r = await call<{ person: Person; setupLink: string; expiresAt: number }>("POST", "/api/admin/people", { name, username: username || slug(name), kind, apps });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    setLink({ link: r.data.setupLink, expiresAt: r.data.expiresAt, purpose: "invite", name: r.data.person.name.split(" ")[0] });
    onDone();
  }

  if (link) {
    return (
      <Sheet title={t("people.invite_ready", "Invite Ready")} onClose={onClose} closeLabel={t("ui.done", "Done")}>
        <InviteLink {...link} />
        <p className="group-foot" style={{ marginTop: 12 }}>{t("people.invite_ready.foot", "They open it, choose a passcode, and can add a passkey (Face ID, Touch ID, Windows Hello or their phone) right after. On their iPhone's OwnWing app they then sign in with their username and passcode.")}</p>
      </Sheet>
    );
  }
  return (
    <Sheet title={t("people.new", "New Person")} onClose={onClose} action={<button className="text-btn bold" disabled={busy || !name.trim()} onClick={() => create()}>{busy ? <Spinner /> : t("people.invite", "Invite")}</button>}>
      <form onSubmit={create}>
        <Group foot={t("people.username.foot", "Their username is what they type with their passcode. Lowercase letters, digits or hyphens.")}>
          <FieldRow label={t("account.name", "Name")} value={name} onChange={(v) => { setName(v); if (!typed) setUsername(slug(v)); }} autoFocus required maxLength={60} placeholder="Sam Lee" />
          <FieldRow label={t("account.username", "Username")} dir="ltr" value={username} onChange={(v) => { setTyped(true); setUsername(v.toLowerCase()); }} autoCapitalize="none" autoCorrect="off" spellCheck={false} required pattern="[a-z][a-z0-9\-]{1,23}" placeholder="sam" />
        </Group>
        <div style={{ height: 28 }} />
        <KindPicker kind={kind} onChange={(k) => { setKind(k); setApps(defaultsFor(k, catalog)); }} />
        <Group head={t("settings.apps", "Apps")} foot={t("people.apps.foot", "What they may do in each app.{soon, select, yes { \"Coming soon\": that app doesn't keep everyone's things apart yet. Their access is saved and starts when it does.} other {}}", { soon: comingSoon(catalog) })}>
          <AppsPicker kind={kind} apps={apps} catalog={catalog} onChange={setApps} />
        </Group>
        {error && <p className="message error" role="alert" style={{ marginTop: 16 }}>{error}</p>}
        <button type="submit" hidden />
      </form>
    </Sheet>
  );
}

/** One person: their name, kind and apps, groups, a sign-in link, pausing and removing. */
export function PersonPage({ me, sub }: PaneProps & { sub: string }) {
  const { people, catalog, groups, reload } = useAdmin();
  const p = people?.find((x) => x.sub === sub);
  useTitle(p?.name ?? t("person.one", "Person"));
  if (!people || !catalog) return <NavBar back={people_()} title={<Spinner />} />;
  if (!p) return (<><NavBar back={people_()} title={t("person.one", "Person")} /><Group><li><div className="row empty">{t("person.gone", "No one with this account any more.")}</div></li></Group></>);
  return <PersonForm key={p.sub} p={p} me={me.user!.sub} catalog={catalog} groups={groups} onChanged={reload} />;
}

function PersonForm({ p, me, catalog, groups, onChanged }: { p: Person; me: string; catalog: Catalog; groups: Team[]; onChanged: () => Promise<void> }) {
  const [name, setName] = useState(p.name);
  const [kind, setKind] = useState<AccountKind>(p.kind);
  const [apps, setApps] = useState<Apps>(p.apps);
  const [inGroups, setInGroups] = useState<string[]>(p.groups ?? []);
  const [forgetTotp, setForgetTotp] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [link, setLink] = useState<Link | null>(null);
  const [signOutEverywhere, setSignOutEverywhere] = useState(false);
  const [forgetPasskeys, setForgetPasskeys] = useState(false);
  const { confirm, dialog } = useConfirm();
  const self = p.sub === me;
  const groupsChanged = [...inGroups].sort().join() !== [...(p.groups ?? [])].sort().join();
  const dirty = name !== p.name || kind !== p.kind || JSON.stringify(apps) !== JSON.stringify(p.apps) || groupsChanged;
  const first = p.name.split(" ")[0];

  async function act<T>(id: string, method: string, path: string, body?: unknown): Promise<T | null> {
    setBusy(id);
    setError(null);
    const r = await call<T>(method, path, body);
    setBusy(null);
    if (!r.ok) {
      setError(r.error);
      return null;
    }
    void onChanged();
    return r.data;
  }

  async function save() {
    const body: Record<string, unknown> = { apps };
    if (name !== p.name) body.name = name;
    if (kind !== p.kind) body.kind = kind;
    if (groupsChanged) body.groups = inGroups;
    if (await act("save", "PATCH", `/api/admin/people/${p.sub}`, body)) {
      setSaved(true);
      setTimeout(() => setSaved(false), 2500);
    }
  }

  async function reset() {
    const d = await act<{ setupLink: string; expiresAt: number; person: Person }>("reset", "POST", `/api/admin/people/${p.sub}/reset`, { signOutEverywhere, forgetPasskeys, forgetTotp });
    if (d) setLink({ link: d.setupLink, expiresAt: d.expiresAt, purpose: d.person.setup?.purpose ?? "reset", name: first });
  }

  async function pause() {
    if (!(await confirm({ title: t("person.pause.title", "Pause {name}'s account?", { name: first }), message: t("person.pause.message", "{name} is signed out of every browser, phone and app at once. Nothing of theirs is deleted.", { name: first }), confirm: t("person.pause.confirm", "Pause"), destructive: true }))) return;
    await act("pause", "POST", `/api/admin/people/${p.sub}/suspend`);
  }

  const [erasing, setErasing] = useState(false);

  const sinceLine = p.status === "invited" && p.setup
    ? t("person.since.invited", "Invite not opened yet; the link works until {until}.", { until: until(p.setup.expiresAt) })
    : t("person.since", "{passkeys, plural, one {# passkey} other {# passkeys}} · {mfa, select, yes {two-step codes on} other {no two-step codes}} · {devices, plural, one {# signed-in device} other {# signed-in devices}}{link, select, yes { · a sign-in link is waiting (until {until})} other {}}", { passkeys: p.passkeys, mfa: p.mfa ? "yes" : "no", devices: p.devices, link: p.setup ? "yes" : "no", until: p.setup ? until(p.setup.expiresAt) : "" });

  return (
    <>
      <NavBar back={people_()} title={<span className="sr">{p.name}</span>} trailing={dirty && <button className="text-btn bold" disabled={busy !== null || !name.trim()} onClick={save}>{busy === "save" ? <Spinner /> : t("ui.save", "Save")}</button>} />
      <header className="hero">
        <Avatar name={p.name} seed={p.sub} size={84} />
        <h1 className="title-2">{self ? t("people.name_you", "{name} (you)", { name: p.name }) : p.name}</h1>
        <p className="footnote"><bdi>@{p.username}</bdi> · <State p={p} /></p>
      </header>
      {saved && <p className="message ok" role="status" style={{ marginBottom: 20 }}>{t("person.saved", "Saved. {name} is signed in again everywhere with the new access.", { name: first })}</p>}
      {error && <p className="message error" role="alert" style={{ marginBottom: 20 }}>{error}</p>}

      <Group foot={sinceLine}>
        <FieldRow label={t("account.name", "Name")} value={name} onChange={setName} maxLength={60} />
        <Row title={t("account.username", "Username")} value={<bdi dir="ltr">@{p.username}</bdi>} />
      </Group>

      {!p.owner && <div style={{ height: 28 }} />}
      {!p.owner && <KindPicker kind={kind} onChange={(k) => { setKind(k); setApps(fitApps(k, apps, catalog)); }} />}

      <Group head={t("settings.apps", "Apps")} foot={t("person.apps.foot", "What {name} may do in each app.{soon, select, yes { \"Coming soon\": that app doesn't keep everyone's things apart yet. Their access is saved and starts when it does.} other {}}", { name: first, soon: comingSoon(catalog, p.owner) })}>
        <AppsPicker kind={kind} apps={apps} catalog={catalog} onChange={setApps} owner={p.owner} />
      </Group>

      <PersonStorage p={p} onChanged={onChanged} />

      {groups.length > 0 && (
        <Group head={t("people.groups", "Groups")} foot={t("person.groups.foot", "A group's apps come on top of their own.")}>
          {groups.map((g) => (
            <Row
              key={g.id}
              icon={<Chip glyph="people" color="indigo" />}
              title={g.name}
              sub={catalog.apps.filter((a) => g.apps[a.id]).map((a) => a.name).join(" · ") || t("people.no_apps", "No apps")}
              trailing={<Toggle label={t("person.in_group", "In {group}", { group: g.name })} checked={inGroups.includes(g.id)} onChange={(on) => setInGroups(on ? [...inGroups, g.id] : inGroups.filter((x) => x !== g.id))} />}
            />
          ))}
        </Group>
      )}

      {link && <><div style={{ height: 28 }} /><InviteLink {...link} /></>}

      {p.status !== "suspended" && (
        <Group
          head={p.status === "invited" ? t("people.invite", "Invite") : t("person.cant_signin", "Can't sign in?")}
          foot={p.status === "invited" ? t("person.invite.foot", "Make a new invite link if the first one was lost or ran out.") : t("person.reset.foot", "A single-use link lets {name} choose a new passcode. Their old one keeps working until then, unless you sign them out.", { name: first })}
        >
          {p.status === "active" && !self && (
            <>
              <Row title={t("person.signout_all", "Sign out everywhere now")} sub={t("person.signout_all.sub", "Their passcode stops working too. For a lost or stolen phone.")} trailing={<Toggle label={t("person.signout_all", "Sign out everywhere now")} checked={signOutEverywhere} onChange={setSignOutEverywhere} />} />
              <Row title={t("person.forget_passkeys", "Forget their passkeys")} sub={t("person.forget_passkeys.sub", "They add a passkey again after.")} trailing={<Toggle label={t("person.forget_passkeys", "Forget their passkeys")} checked={forgetPasskeys} onChange={setForgetPasskeys} />} />
              {p.mfa && <Row title={t("person.forget_totp", "Turn off their two-step codes")} sub={t("person.forget_totp.sub", "For a lost authenticator; they can turn them on again.")} trailing={<Toggle label={t("person.forget_totp", "Turn off their two-step codes")} checked={forgetTotp} onChange={setForgetTotp} />} />}
            </>
          )}
          <Row tone="action" title={busy === "reset" ? <Spinner /> : p.status === "invited" ? t("person.new_invite", "New invite link") : t("person.new_link", "Make a sign-in link")} onClick={reset} disabled={busy !== null} />
        </Group>
      )}

      <Group>
        <Row icon={<Chip glyph="clock" color="red" />} title={self ? t("person.activity.you", "Your activity") : t("person.activity", "{name}'s activity", { name: first })} href={`/activity?sub=${p.sub}`} />
      </Group>

      {!p.owner && !self && (
        <Group foot={p.status === "suspended" ? t("person.paused_erase.foot", "Paused: {name} can't sign in, and their data is kept. Removing the account exports their things from every app into an archive folder, then erases them.", { name: first }) : t("person.pause_erase.foot", "Pausing signs {name} out of every browser, phone and app at once; nothing of theirs is deleted. Removing the account exports their things from every app into an archive folder, then erases them.", { name: first })}>
          {p.status === "suspended" ? (
            <>
              <Row tone="action" center title={busy === "resume" ? <Spinner /> : t("person.resume", "Resume account")} onClick={() => act("resume", "POST", `/api/admin/people/${p.sub}/resume`)} disabled={busy !== null} />
              <Row tone="danger" center title={t("person.remove", "Remove account")} onClick={() => setErasing(true)} disabled={busy !== null} />
            </>
          ) : (
            <>
              <Row tone="danger" center title={busy === "pause" ? <Spinner /> : t("person.pause", "Pause account")} onClick={pause} disabled={busy !== null} />
              <Row tone="danger" center title={t("person.remove", "Remove account")} onClick={() => setErasing(true)} disabled={busy !== null} />
            </>
          )}
        </Group>
      )}
      {erasing && <EraseSheet p={p} onClose={() => { setErasing(false); void onChanged(); }} />}
      {dialog}
    </>
  );
}

/** A group: its name, the apps it gives, who is in it. */
export function GroupPage({ id }: PaneProps & { id: string }) {
  const { people, catalog, groups, reload } = useAdmin();
  const existing = id === "new" ? null : groups.find((g) => g.id === id);
  useTitle(existing?.name ?? t("group.new", "New group"));
  if (!people || !catalog || (id !== "new" && !existing && groups.length === 0)) return <NavBar back={people_()} title={<Spinner />} />;
  if (id !== "new" && !existing) return (<><NavBar back={people_()} title={t("group.one", "Group")} /><Group><li><div className="row empty">{t("group.gone", "This group is gone.")}</div></li></Group></>);
  return <GroupForm key={existing?.id ?? "new"} existing={existing ?? null} catalog={catalog} people={people} onChanged={reload} />;
}

function GroupForm({ existing, catalog, people, onChanged }: { existing: Team | null; catalog: Catalog; people: Person[]; onChanged: () => Promise<void> }) {
  const [name, setName] = useState(existing?.name ?? "");
  const [apps, setApps] = useState<Apps>(existing?.apps ?? {});
  const [members, setMembers] = useState<string[]>(existing?.members ?? []);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { confirm, dialog } = useConfirm();
  const dirty = !existing || name !== existing.name || JSON.stringify(apps) !== JSON.stringify(existing.apps) || [...members].sort().join() !== [...existing.members].sort().join();

  async function save() {
    setBusy(true);
    setError(null);
    const body = { name, apps, members };
    const r = existing ? await call("PUT", `/api/admin/groups/${existing.id}`, body) : await call("POST", "/api/admin/groups", body);
    setBusy(false);
    if (!r.ok) return setError(r.error);
    await onChanged();
    navigate("/people");
  }

  async function del() {
    if (!existing) return;
    if (!(await confirm({ title: t("group.delete.title", "Delete {name}?", { name: existing.name }), message: t("group.delete.message", "Everyone in it loses the apps it gave them, and is signed in again with what's left."), confirm: t("ui.delete", "Delete"), destructive: true }))) return;
    const r = await call("DELETE", `/api/admin/groups/${existing.id}`);
    if (!r.ok) return setError(r.error);
    await onChanged();
    navigate("/people");
  }

  return (
    <>
      <NavBar back={people_()} title={existing ? existing.name : t("group.new", "New group")} trailing={dirty && <button className="text-btn bold" disabled={busy || !name.trim()} onClick={save}>{busy ? <Spinner /> : t("ui.save", "Save")}</button>} />
      {error && <p className="message error" role="alert" style={{ marginBottom: 20 }}>{error}</p>}
      <Group>
        <FieldRow label={t("account.name", "Name")} value={name} onChange={setName} maxLength={60} placeholder={t("group.name.placeholder", "Family")} autoFocus={!existing} />
      </Group>
      <Group head={t("group.apps", "Apps it gives")}>
        {catalog.apps.map((a) => (
          <Row
            key={a.id}
            lead="mark"
            icon={<AppMark id={a.id} size={29} />}
            title={a.name}
            trailing={
              <Picker
                label={t("people.role_of", "{app} role", { app: a.name })}
                value={apps[a.id] ?? ""}
                options={[{ id: "", label: t("group.nothing", "Nothing") }, ...catalog.roles.filter((r) => r.app === a.id).map((r) => ({ id: r.id, label: coreText(r.name) }))]}
                onChange={(v) => {
                  const next = { ...apps };
                  if (v) next[a.id] = v;
                  else delete next[a.id];
                  setApps(next);
                }}
              />
            }
          />
        ))}
      </Group>
      <Group head={t("group.members", "Who is in it")} foot={t("group.members.foot", "Saving signs everyone whose access changes in again, everywhere, with their new apps.")}>
        {people.filter((p) => p.status !== "suspended").map((p) => (
          <Row
            key={p.sub}
            lead="avatar"
            icon={<Avatar name={p.name} seed={p.sub} size={32} />}
            title={p.name}
            sub={t("people.sub.kind", "@{username} · {kind}", { username: p.username, kind: kindLabel(p.kind) })}
            trailing={<Toggle label={t("group.member_toggle", "{name} in the group", { name: p.name })} checked={members.includes(p.sub)} onChange={(on) => setMembers(on ? [...members, p.sub] : members.filter((x) => x !== p.sub))} />}
          />
        ))}
      </Group>
      {existing && (
        <Group>
          <Row tone="danger" center title={t("group.delete", "Delete group")} onClick={del} />
        </Group>
      )}
      {dialog}
    </>
  );
}
