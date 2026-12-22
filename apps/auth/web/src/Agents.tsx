// Coding agents (packages/contracts/auth/README.md § Coding agents, tools/agent/design/mcp.md § 2): the consent page
// an agent sends the browser to (`/agent`, a brand page), and Sign-in & security › Connected agents,
// where each one is listed with what it may do, when it last acted and on what, edited or
// disconnected. The iPhone has the same page (clients/ios/OwnWing/App/AgentsView.swift).
import { useEffect, useState, useRef } from "react";
import { ago, call, safeReturn } from "./api";
import { AppMark } from "./marks";
import { Copy, CopyDone } from "./icons";
import { Redirecting } from "./SignIn";
import { BrandPage, Chip, Group, Loading, NavBar, Picker, Row, Sheet, Spinner, Toggle, WithOwnWing, useApi, useConfirm } from "./ui";
import { t } from "./i18n";

type Access = "read" | "write";
type Choice = Access | "off";
export type AgentApp = { id: string; name: string; detail?: string; icon?: string; color?: string };
export type LastAction = { at: number; app: string; tool: string; targets: string[]; result: string };
export type Agent = {
  id: string;
  name: string;
  host: string;
  loopback: boolean;
  /** it signs in through the code page: it runs on another computer than the browser */
  remote?: boolean;
  clientUri?: string | null;
  apps: Record<string, Access>;
  admin: boolean;
  scopes: string[];
  createdAt: number;
  connectedAt?: number | null;
  lastUsedAt?: number | null;
  lastAction?: LastAction | null;
};
type Grant = { apps: Record<string, Access>; admin: boolean };
type ConsentInfo = { agent: Agent; redirect: string; software?: string | null; apps: AgentApp[]; canAdmin: boolean; connected: boolean; fresh: boolean };
type List = { agents: Agent[]; apps: AgentApp[]; canAdmin: boolean };

const security = () => ({ href: "/security", label: t("settings.security", "Sign-in & security") });

/** "On this computer (127.0.0.1)", "On another computer" or "The app cursor:": where the agent runs. */
export function runsOn(a: Agent): string {
  if (a.remote) return t("agents.runs.remote", "On another computer (you paste a code into it)");
  return a.loopback ? t("agents.runs.loopback", "On this computer ({host})", { host: a.host }) : t("agents.runs.app", "In the app {host}", { host: a.host });
}

/** "Photos (read only), Files": what it may use. */
function summary(a: Agent, apps: AgentApp[]): string {
  const name = (id: string) => apps.find((x) => x.id === id)?.name ?? id;
  const parts = Object.entries(a.apps).map(([id, x]) => (x === "read" ? t("agents.read_only", "{app} (read only)", { app: name(id) }) : name(id)));
  if (a.admin) parts.push(t("agents.admin.short", "OwnWing admin"));
  return parts.length ? parts.join(", ") : t("agents.nothing", "No apps");
}

/** "Used 5 minutes ago · create_album in Photos": its last activity. */
function lastSeen(a: Agent, apps: AgentApp[]): string {
  const act = a.lastAction;
  if (act) return t("agents.last_action", "{tool} in {app} {when}", { tool: act.tool, app: apps.find((x) => x.id === act.app)?.name ?? act.app, when: ago(act.at) });
  if (a.lastUsedAt) return t("agents.last_used", "Used {when}", { when: ago(a.lastUsedAt) });
  return t("agents.never_used", "Not used yet");
}

/** Each app with Off, Read or Read and write, then the admin switch for an admin. */
function GrantGroups({ apps, canAdmin, grant, onChange, foot }: { apps: AgentApp[]; canAdmin: boolean; grant: Grant; onChange: (g: Grant) => void; foot?: string | null }) {
  const options = (): { id: Choice; label: string }[] => [
    { id: "off", label: t("agents.access.off", "Off") },
    { id: "read", label: t("agents.access.read", "Read") },
    { id: "write", label: t("agents.access.write", "Read and write") },
  ];
  const set = (id: string, v: Choice) => {
    const next = { ...grant.apps };
    if (v === "off") delete next[id];
    else next[id] = v;
    onChange({ ...grant, apps: next });
  };
  // "All apps": one choice for every app; "Mixed" while they differ
  const each = apps.map((a) => grant.apps[a.id] ?? "off");
  const common: Choice | "mixed" = each.every((x) => x === each[0]) ? (each[0] ?? "off") : "mixed";
  const setAll = (v: Choice | "mixed") => {
    if (v === "mixed") return;
    onChange({ ...grant, apps: v === "off" ? {} : Object.fromEntries(apps.map((a) => [a.id, v])) });
  };
  const allOptions = (): { id: Choice | "mixed"; label: string }[] => [...options(), ...(common === "mixed" ? [{ id: "mixed" as const, label: t("agents.access.mixed", "Mixed") }] : [])];
  return (
    <>
      <Group head={t("agents.apps", "Apps")} foot={foot ?? t("agents.apps.foot", "Read lets it look and search; read and write lets it change and delete too, as you. It never sees the Vault, locked notes or anyone else's things.")} footTone={foot ? "error" : undefined}>
        {apps.length === 0 && <li><div className="row empty">{t("agents.no_apps", "You have no apps to give it.")}</div></li>}
        {apps.length > 1 && <Row icon={<Chip glyph="apps" color="blue" />} title={t("agents.access.all", "All apps")} trailing={<Picker label={t("agents.access.all", "All apps")} value={common} options={allOptions()} onChange={setAll} />} />}
        {apps.map((a) => (
          <Row key={a.id} lead="mark" icon={<AppMark id={a.id} size={29} />} title={a.name} trailing={<Picker label={a.name} value={grant.apps[a.id] ?? "off"} options={options()} onChange={(v) => set(a.id, v)} />} />
        ))}
      </Group>
      {canAdmin && (
        <Group foot={t("agents.admin.foot", "People, roles, invitations and app passwords. Leave it off unless you ask the agent to manage OwnWing.")}>
          <Row icon={<Chip glyph="shield" color="red" />} title={t("agents.admin", "Administer OwnWing")} trailing={<Toggle label={t("agents.admin", "Administer OwnWing")} checked={grant.admin} onChange={(admin) => onChange({ ...grant, admin })} />} />
        </Group>
      )}
    </>
  );
}

/** `/agent?client=<id>&return=<the authorize request>`: connect a coding agent. Who it is and the
 * exact address this request sends it back to, then each app with Off, Read or Read and write;
 * "Connect" needs a sign-in from the last five minutes (a step-up: the passkey or Face ID again)
 * and binds the agent to that address. */
export function AgentConsent() {
  const q = new URLSearchParams(location.search);
  const client = q.get("client") ?? "";
  const back = safeReturn(q.get("return"));
  const inner = back ? new URL(back, location.origin).searchParams : new URLSearchParams();
  const redirectUri = inner.get("redirect_uri") ?? "";
  const [info, setInfo] = useState<ConsentInfo | null>(null);
  const [grant, setGrant] = useState<Grant>({ apps: {}, admin: false });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [leaving, setLeaving] = useState<string | null>(null);

  useEffect(() => {
    document.title = t("agents.consent.doc", "Connect an agent · OwnWing");
    void call<ConsentInfo>("GET", `/api/agents/consent?client=${encodeURIComponent(client)}&redirect=${encodeURIComponent(redirectUri)}`).then((r) => {
      if (!r.ok) {
        if (r.status === 401) return location.replace(`/signin?return=${encodeURIComponent(location.pathname + location.search)}`);
        return setError(r.error);
      }
      // connecting is a step-up: sign in again first, so the choices are made once, not lost to it
      if (!r.data.fresh) return location.replace(`/signin?return=${encodeURIComponent(location.pathname + location.search)}`);
      setInfo(r.data);
      if (r.data.connected) setGrant({ apps: r.data.agent.apps, admin: r.data.agent.admin });
    });
  }, [client, redirectUri]);

  async function connect() {
    setBusy(true);
    setError(null);
    // a 403 with reauth sends them to sign in again, then back here (`call`)
    const r = await call("POST", "/api/agents/consent", { client, redirectUri, apps: grant.apps, admin: grant.admin });
    if (!r.ok) {
      setBusy(false);
      return setError(r.error);
    }
    setLeaving(back ?? "/security/agents");
  }

  async function deny() {
    const r = await call<{ redirect: string }>("POST", "/api/agents/consent", { client, deny: true, redirectUri, state: inner.get("state") ?? "" });
    location.replace(r.ok ? r.data.redirect : "/");
  }

  if (!info) return <Loading error={error} />;
  if (leaving) return <Redirecting to={leaving} text={t("agents.consent.returning", "Returning to {agent}…", { agent: info.agent.name })} />;
  const a = info.agent;
  return (
    <BrandPage>
      <header className="brand-head">
        <Chip glyph="code" color="blue" big />
        <h1 className="large-title">{t("agents.consent.title", "Connect {agent}?", { agent: a.name })}</h1>
        <WithOwnWing />
        <p className="body">{t("agents.consent.lede", "{agent} will use your apps as you, through OwnWing's MCP server: only the ones you choose, and only as far as you allow.", { agent: a.name })}</p>
      </header>
      <Group>
        <Row icon={<Chip glyph="code" color="gray" />} title={t("agents.consent.agent", "Agent")} value={a.name} />
        <Row icon={<Chip glyph="laptop" color="gray" />} title={t("agents.consent.where", "Runs")} sub={info.redirect} value={runsOn(a)} />
        {info.software && <Row icon={<Chip glyph="tag" color="gray" />} title={t("agents.consent.client", "Client")} value={info.software} />}
      </Group>
      <GrantGroups apps={info.apps} canAdmin={info.canAdmin} grant={grant} onChange={setGrant} foot={error} />
      <div className="brand-actions">
        <button className="btn primary block" disabled={busy} onClick={connect}>{busy ? <Spinner onAccent label={t("agents.consent.connecting", "Connecting")} /> : t("agents.consent.connect", "Connect")}</button>
        <button className="text-btn" onClick={deny}>{t("agents.consent.deny", "Don't Connect")}</button>
        <p className="footnote">{info.fresh ? t("agents.consent.foot", "You can change or disconnect it any time in Sign-in & security › Connected agents.") : t("agents.consent.stepup", "You'll confirm it's you first.")}</p>
      </div>
    </BrandPage>
  );
}

/** `/agent/code`: where OwnWing sends the code of an agent that runs on another computer than this
 * browser (over SSH, on a server; packages/contracts/auth/README.md § Coding agents). The person copies
 * `<code>#<state>` into the terminal where the agent waits; it works once, within five minutes. The
 * address bar forgets it at once. */
export function AgentCode() {
  const [q] = useState(() => new URLSearchParams(location.search));
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    document.title = t("agents.code.doc", "Your agent's code · OwnWing");
    history.replaceState(null, "", location.pathname);
  }, []);
  const code = q.get("code");
  const value = code ? `${code}#${q.get("state") ?? ""}` : "";
  const copy = () => {
    void navigator.clipboard.writeText(value).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }, () => undefined);
  };
  return (
    <BrandPage>
      <header className="brand-head">
        <Chip glyph="code" color={code ? "blue" : "gray"} big />
        <h1 className="large-title">{code ? t("agents.code.title", "Paste this code into your agent") : t("agents.code.none_title", "The agent wasn't connected")}</h1>
        <WithOwnWing />
        <p className="body">
          {code
            ? t("agents.code.lede", "Go back to the terminal where the agent is waiting and paste it there. It works once, in the next five minutes.")
            : (q.get("error_description") ?? t("agents.code.none_text", "There's no code here. Start the sign-in again from the agent."))}
        </p>
      </header>
      {code && (
        <div className="brand-actions">
          {/* a code block: the whole code, wrapped (it is one long word), its copy button in the corner */}
          <div className="codeblock">
            <code dir="ltr" className="cmd">{value}</code>
            <button className="codeblock-copy" aria-label={copied ? t("ui.copied", "Copied") : t("ui.copy", "Copy")} title={copied ? t("ui.copied", "Copied") : t("ui.copy", "Copy")} onClick={copy}>
              {copied ? <CopyDone size={18} /> : <Copy size={18} />}
            </button>
          </div>
          <p className="footnote" style={{ textAlign: "center" }}>{t("agents.code.foot", "Only paste it into an agent you started yourself, just now.")}</p>
        </div>
      )}
    </BrandPage>
  );
}

/** The row on Sign-in & security that leads here. */
export function AgentsRow() {
  const { data } = useApi<List>("/api/account/agents");
  return <Row icon={<Chip glyph="code" color="blue" />} title={t("agents.title", "Connected agents")} value={data ? String(data.agents.length) : undefined} href="/security/agents" />;
}

/** A change that Save sent to a fresh sign-in (`call` leaves the page): kept for this tab, ten minutes, and saved when
 * they are back. They pressed Save, then confirmed it's them for it: there is nothing left to ask. */
const pendingEdit = {
  key: "ownwing.agents.edit",
  keep(id: string, grant: Grant) {
    sessionStorage.setItem(this.key, JSON.stringify({ id, grant, at: Date.now() }));
  },
  forget() {
    sessionStorage.removeItem(this.key);
  },
  read(): { id: string; grant: Grant } | null {
    try {
      const p = JSON.parse(sessionStorage.getItem(this.key) ?? "null") as { id: string; grant: Grant; at: number } | null;
      return p && Date.now() - p.at < 600_000 ? { id: p.id, grant: p.grant } : null;
    } catch {
      return null;
    }
  },
};

/** Sign-in & security › Connected agents. */
export function Agents() {
  const { data, error, reload } = useApi<List>("/api/account/agents");
  const { confirm, dialog } = useConfirm();
  const [editing, setEditing] = useState<Agent | null>(null);
  const [left, setLeft] = useState(() => pendingEdit.read());
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    document.title = t("ui.doc", "{page} · OwnWing", { page: t("agents.title", "Connected agents") });
  }, []);
  // back from confirming it's them: the Save they pressed goes through, once; refused, its sheet comes back as they left it
  const [refused, setRefused] = useState(false);
  const resumed = useRef(false);
  useEffect(() => {
    if (!left || resumed.current) return;
    resumed.current = true;
    pendingEdit.forget();
    void call("PATCH", `/api/account/agents/${encodeURIComponent(left.id)}`, left.grant).then((r) => {
      if (r.ok) {
        setLeft(null);
        void reload();
      } else {
        setMsg(r.error);
        setRefused(true);
      }
    });
  }, [left, reload]);
  const shown = editing ?? (refused && left && data?.agents.find((a) => a.id === left.id)) ?? null;
  const edit = (a: Agent | null) => {
    pendingEdit.forget();
    setLeft(null);
    setEditing(a);
  };

  async function disconnect(a: Agent) {
    if (!(await confirm({ title: t("agents.revoke.title", "Disconnect “{name}”?", { name: a.name }), message: t("agents.revoke.message", "It stops at once; to use it again, connect it again from the agent."), confirm: t("agents.revoke", "Disconnect"), destructive: true }))) return;
    const r = await call("DELETE", `/api/account/agents/${encodeURIComponent(a.id)}`);
    if (!r.ok) return setMsg(r.error);
    edit(null);
    void reload();
  }

  return (
    <>
      <NavBar back={security()} title={t("agents.title", "Connected agents")} sub={t("agents.sub", "Coding agents such as Claude Code that use your apps through OwnWing's MCP server.")} />
      <Group foot={msg ?? error ?? t("agents.foot", "An agent asks to connect the first time you add OwnWing to it. Each one acts as you, in the apps you gave it.")} footTone={msg || error ? "error" : undefined}>
        {!data && <Row title={<Spinner />} />}
        {data?.agents.length === 0 && <li><div className="row empty">{t("agents.empty", "No agents connected.")}</div></li>}
        {data?.agents.map((a) => (
          <Row key={a.id} icon={<Chip glyph="code" color="blue" />} title={a.name} sub={`${summary(a, data.apps)} · ${lastSeen(a, data.apps)}`} onClick={() => edit(a)} chevron />
        ))}
      </Group>
      {shown && data && <EditSheet key={shown.id} agent={shown} left={editing ? null : (left?.grant ?? null)} apps={data.apps} canAdmin={data.canAdmin} onClose={() => edit(null)} onSaved={() => { edit(null); void reload(); }} onDisconnect={() => disconnect(shown)} />}
      {dialog}
    </>
  );
}

/** One agent: where it runs, its last action, what it may do (saved behind a fresh check), disconnect. */
function EditSheet({ agent, left, apps, canAdmin, onClose, onSaved, onDisconnect }: { agent: Agent; left: Grant | null; apps: AgentApp[]; canAdmin: boolean; onClose: () => void; onSaved: () => void; onDisconnect: () => void }) {
  const [grant, setGrant] = useState<Grant>(left ?? { apps: agent.apps, admin: agent.admin });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function save() {
    setBusy(true);
    setError(null);
    pendingEdit.keep(agent.id, grant);
    const r = await call("PATCH", `/api/account/agents/${encodeURIComponent(agent.id)}`, grant);
    // confirming it's them: the page is leaving, and comes back to this sheet
    if (!r.ok && r.reauth) return;
    pendingEdit.forget();
    setBusy(false);
    if (!r.ok) return setError(r.error);
    onSaved();
  }

  const act = agent.lastAction;
  return (
    <Sheet title={agent.name} onClose={onClose} action={<button className="text-btn bold" disabled={busy} onClick={save}>{busy ? <Spinner /> : t("ui.save", "Save")}</button>}>
      <Group>
        <Row title={t("agents.consent.where", "Runs")} value={runsOn(agent)} />
        {agent.connectedAt && <Row title={t("agents.connected", "Connected")} value={ago(agent.connectedAt)} />}
        <Row title={t("agents.last", "Last activity")} value={lastSeen(agent, apps)} />
        {act && act.targets.length > 0 && <Row title={t("agents.touched", "Touched")} value={<code>{act.targets.join(", ")}</code>} />}
      </Group>
      <GrantGroups apps={apps} canAdmin={canAdmin} grant={grant} onChange={setGrant} foot={error} />
      <Group>
        <Row title={t("agents.revoke", "Disconnect")} tone="danger" center onClick={onDisconnect} />
      </Group>
    </Sheet>
  );
}
