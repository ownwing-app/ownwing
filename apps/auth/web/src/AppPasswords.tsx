// Sign-in & security › App passwords (packages/contracts/auth/README.md § App passwords): one per device for
// the sync clients OwnWing doesn't write (the iPhone's and the Mac's own Calendar, Reminders and
// Contacts, Thunderbird, rclone), each app read or read-write, shown once; and the setup profile that
// puts Calendar, Reminders and Contacts on this iPhone or Mac in one step. The iPhone has the same
// page (clients/ios/OwnWing/App/AppPasswordsView.swift).
import { useEffect, useState } from "react";
import { ago, call, deviceKind, deviceName } from "./api";
import { Glyph, type GlyphKind } from "./marks";
import { Chip, FieldRow, Group, NavBar, Picker, Row, Sheet, Spinner, Toggle, useApi, useConfirm, type ChipColor } from "./ui";
import { t } from "./i18n";

export type AppPasswordApp = "calendar" | "reminders" | "contacts" | "files";
type Access = "read" | "write";
export type AppPassword = { id: string; name: string; apps: Partial<Record<AppPasswordApp, Access>>; createdAt: number; lastUsedAt?: number | null; lastAddress?: string | null };
type List = { passwords: AppPassword[]; apps: AppPasswordApp[]; username: string };
type Created = { password: string; username: string; appPassword: AppPassword };

const ORDER: AppPasswordApp[] = ["calendar", "reminders", "contacts", "files"];
const LOOK: Record<AppPasswordApp, [GlyphKind, ChipColor]> = { calendar: ["clock", "red"], reminders: ["list", "indigo"], contacts: ["person", "gray"], files: ["laptop", "blue"] };

export function appName(a: AppPasswordApp): string {
  switch (a) {
    case "calendar":
      return t("apppw.app.calendar", "Calendar");
    case "reminders":
      return t("apppw.app.reminders", "Reminders");
    case "contacts":
      return t("apppw.app.contacts", "Contacts");
    case "files":
      return t("apppw.app.files", "Files");
  }
}

/** "Calendar, Contacts (read only)": what one opens. */
function summary(p: AppPassword): string {
  return ORDER.filter((a) => p.apps[a])
    .map((a) => (p.apps[a] === "read" ? t("apppw.read_only", "{app} (read only)", { app: appName(a) }) : appName(a)))
    .join(", ");
}

const security = () => ({ href: "/security", label: t("settings.security", "Sign-in & security") });

/** The row on Sign-in & security that leads here. */
export function AppPasswordsRow() {
  const { data } = useApi<List>("/api/account/app-passwords");
  return <Row icon={<Chip glyph="key" color="indigo" />} title={t("apppw.title", "App passwords")} value={data ? String(data.passwords.length) : undefined} href="/security/app-passwords" />;
}

export function AppPasswords() {
  const { data, error, reload } = useApi<List>("/api/account/app-passwords");
  const { confirm, dialog } = useConfirm();
  const [adding, setAdding] = useState(false);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    document.title = t("ui.doc", "{page} · OwnWing ID", { page: t("apppw.title", "App passwords") });
  }, []);

  const profileApps = data ? data.apps.filter((a) => a !== "files") : [];

  async function setUp() {
    setBusy(true);
    setMsg(null);
    const r = await call<{ url: string }>("POST", "/api/account/app-passwords/profile", { name: deviceName(), device: deviceKind() });
    setBusy(false);
    if (!r.ok) return setMsg(r.error);
    void reload();
    location.assign(r.data.url);
  }

  async function revoke(p: AppPassword) {
    if (!(await confirm({ title: t("apppw.revoke.title", "Revoke “{name}”?", { name: p.name }), message: t("apppw.revoke.message", "The apps using it stop syncing until they get a new one."), confirm: t("apppw.revoke", "Revoke"), destructive: true }))) return;
    const r = await call("DELETE", "/api/account/app-passwords", { id: p.id });
    if (!r.ok) return setMsg(r.error);
    void reload();
  }

  async function revokeAll() {
    if (!(await confirm({ title: t("apppw.revoke_all.title", "Revoke every app password?"), message: t("apppw.revoke_all.message", "Every calendar, contacts and files app signed in with one stops syncing."), confirm: t("apppw.revoke_all", "Revoke All"), destructive: true }))) return;
    const r = await call("DELETE", "/api/account/app-passwords", { id: "all" });
    if (!r.ok) return setMsg(r.error);
    void reload();
  }

  const device = deviceKind();
  const setUpTitle = device === "iphone" || device === "ipad" || device === "mac" ? t("apppw.setup.this", "Set up this {device}", { device: deviceName() }) : t("apppw.setup.title", "Set up an iPhone or a Mac");

  return (
    <>
      <NavBar back={security()} title={t("apppw.title", "App passwords")} sub={t("apppw.sub", "For the calendar, contacts and files apps that ask for a password instead of signing in with OwnWing.")} />
      {profileApps.length > 0 && (
        <Group
          head={t("apppw.setup.head", "Calendar, Reminders & Contacts")}
          foot={t("apppw.setup.foot", "Downloads a profile with a new app password. On an iPhone, open Settings › Profile Downloaded; on a Mac, System Settings › Privacy & Security › Profiles. Removing the profile stops the sync.")}
        >
          <Row tone="action" icon={<span className="chip" style={{ background: "none", color: "var(--accent)" }}>{busy ? <Spinner /> : <Glyph kind="phone" size={22} weight={2} />}</span>} title={setUpTitle} onClick={setUp} disabled={busy} />
        </Group>
      )}
      <Group head={t("apppw.head", "Passwords")} foot={msg ?? error ?? t("apppw.foot", "One per device. Each is shown once, when you make it; revoke one when you stop using that device.")} footTone={msg || error ? "error" : undefined}>
        {!data && <Row title={<Spinner />} />}
        {data?.passwords.length === 0 && <li><div className="row empty">{t("apppw.empty", "No app passwords yet.")}</div></li>}
        {data?.passwords.map((p) => (
          <Row
            key={p.id}
            icon={<Chip glyph="key" color="gray" />}
            title={p.name}
            sub={p.lastUsedAt ? t("apppw.used", "{apps} · used {when}{from, select, none {} other { from {from}}}", { apps: summary(p), when: ago(p.lastUsedAt), from: p.lastAddress ?? "none" }) : t("apppw.unused", "{apps} · not used yet", { apps: summary(p) })}
            trailing={<button className="text-btn danger" onClick={() => revoke(p)}>{t("apppw.revoke", "Revoke")}</button>}
          />
        ))}
        {data && data.apps.length > 0 && <Row tone="action" icon={<span className="chip" style={{ background: "none", color: "var(--accent)" }}><Glyph kind="plus" size={22} weight={2.2} /></span>} title={t("apppw.add", "Add App Password")} onClick={() => setAdding(true)} />}
      </Group>
      {data && data.passwords.length > 1 && (
        <Group>
          <Row title={t("apppw.revoke_all", "Revoke All")} tone="danger" center onClick={revokeAll} />
        </Group>
      )}
      {adding && data && <AddSheet apps={data.apps} onClose={() => setAdding(false)} onMade={() => void reload()} />}
      {dialog}
    </>
  );
}

/** A name, the apps with read or read-write, then the letters shown once. */
function AddSheet({ apps, onClose, onMade }: { apps: AppPasswordApp[]; onClose: () => void; onMade: () => void }) {
  const [name, setName] = useState("");
  const [chosen, setChosen] = useState<Partial<Record<AppPasswordApp, Access>>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [made, setMade] = useState<Created | null>(null);
  const [copied, setCopied] = useState(false);
  const ready = !busy && name.trim() !== "" && Object.keys(chosen).length > 0;
  const access = () => [
    { id: "write" as Access, label: t("apppw.access.write", "Read & write") },
    { id: "read" as Access, label: t("apppw.access.read", "Read only") },
  ];

  async function create(e?: React.FormEvent) {
    e?.preventDefault();
    if (!ready) return;
    setBusy(true);
    setError(null);
    const r = await call<Created>("POST", "/api/account/app-passwords", { name: name.trim(), apps: chosen });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    setMade(r.data);
    onMade();
  }

  if (made) {
    return (
      <Sheet title={t("apppw.made.title", "App Password")} onClose={onClose} closeLabel={t("ui.done", "Done")}>
        <Group head={made.appPassword.name} foot={t("apppw.made.foot", "Type it in the app's password field, with your username. It won't be shown again.")}>
          <Row title={t("apppw.username", "Username")} value={<code>{made.username}</code>} />
          <li>
            <div className="row block">
              <div className="linkbox">
                <code dir="ltr" style={{ fontSize: 17, color: "var(--ink)" }}>{made.password}</code>
                <button className="btn primary small" onClick={() => { void navigator.clipboard.writeText(made.password); setCopied(true); }}>{copied ? t("ui.copied", "Copied") : t("ui.copy", "Copy")}</button>
              </div>
            </div>
          </li>
        </Group>
      </Sheet>
    );
  }

  return (
    <Sheet title={t("apppw.add.title", "New App Password")} onClose={onClose} action={<button className="text-btn bold" disabled={!ready} onClick={() => create()}>{busy ? <Spinner /> : t("apppw.create", "Create")}</button>}>
      <form onSubmit={create}>
        <Group foot={t("apppw.name.foot", "The device it's for, so you know which to revoke.")}>
          <FieldRow label={t("apppw.name", "Name")} value={name} onChange={setName} placeholder={t("apppw.name.placeholder", "Alice's iPhone")} maxLength={60} autoFocus required />
        </Group>
        <Group head={t("apppw.apps", "Apps")} foot={error ?? t("apppw.apps.foot", "Read only lets it see, never change.")} footTone={error ? "error" : undefined}>
          {apps.map((a) => (
            <Row
              key={a}
              icon={<Chip glyph={LOOK[a][0]} color={LOOK[a][1]} />}
              title={appName(a)}
              trailing={
                <span style={{ display: "flex", gap: 12, alignItems: "center" }}>
                  {chosen[a] && <Picker label={t("apppw.access", "Access")} value={chosen[a]!} options={access()} onChange={(v) => setChosen((c) => ({ ...c, [a]: v }))} />}
                  <Toggle label={appName(a)} checked={!!chosen[a]} onChange={(on) => setChosen((c) => { const n = { ...c }; if (on) n[a] = "write"; else delete n[a]; return n; })} />
                </span>
              }
            />
          ))}
        </Group>
        <button type="submit" hidden />
      </form>
    </Sheet>
  );
}
