import { useEffect, useState } from "react";
import { startRegistration } from "@simplewebauthn/browser";
import { ago, call, coreText, deviceKind, deviceName, deviceSecurity, kindLabel, kindName, kindUnlock, unlockEnglish, unlockMethod, type AppAccess, type AuditEvent, type Browser, type Device, type Kind, type Passkey } from "./api";
import { describe } from "./Activity";
import { AppMark, deviceGlyph, Glyph, unlockGlyph } from "./marks";
import { navigate } from "./router";
import type { PaneProps } from "./Settings";
import { Avatar, Chip, FieldRow, Group, NavBar, QR, Row, Sheet, Spinner, Toggle, signOut, useApi, useConfirm } from "./ui";
import { getTheme, setTheme, type Theme } from "./theme";
import { LanguageGroup } from "./i18n/LanguageSetting";
import { AppPasswordsRow } from "./AppPasswords";
import { AgentsRow } from "./Agents";
import { t, tr } from "./i18n";
import { HubCards, YourStorage } from "./workspace";

const at = (s?: number) => (s ? tr().date(s * 1000, { hour: "numeric", minute: "2-digit" }) : null);
const when = (ms?: number | null) => (ms ? tr().date(ms, { month: "short", day: "numeric", year: "numeric" }) : t("time.never", "never"));
const security = () => ({ href: "/security", label: t("settings.security", "Sign-in & security") });

function useTitle(title: string) {
  useEffect(() => {
    document.title = title === "OwnWing ID" ? title : t("ui.doc", "{page} · OwnWing ID", { page: title });
  }, [title]);
}

// --- the launcher: your apps ------------------------------------------------------------------------

/** The launcher, OwnWing ID's home: the apps this person may open, as tiles with their marks, and
 * the protected sites they may open. */
export function Launcher({ me }: PaneProps) {
  useTitle("OwnWing ID");
  const apps = me.apps ?? [];
  return (
    <>
      <NavBar title={t("settings.apps", "Apps")} sub={t("apps.signed_in_as", "Signed in as @{username}", { username: me.user!.username })} />
      <HubCards />
      {apps.length === 0 && (
        <section className="group">
          <ul className="cells"><li><div className="row empty">{t("apps.empty", "No apps yet. Your OwnWing admin chooses which apps you get.")}</div></li></ul>
        </section>
      )}
      <AppTiles head={t("apps.ownwing", "OwnWing apps")} apps={apps.filter((a) => a.core)} />
      <AppTiles head={t("apps.more", "More apps")} apps={apps.filter((a) => !a.core)} />
      {apps.length > 0 && <p className="group-foot">{t("apps.foot", "They open without another sign-in.")}</p>}
      {me.sites && me.sites.length > 0 && (
        <Group head={t("sites.yours", "Your sites")} foot={t("sites.yours.foot", "Sites OwnWing ID guards for you: they open once you're signed in here.")}>
          {me.sites.map((s) => (
            <Row key={s.id} lead="mark" icon={<AppMark id={s.id} size={29} site />} title={s.name} sub={s.url.replace(/^https?:\/\//, "").replace(/\/$/, "")} href={s.url} external />
          ))}
        </Group>
      )}
    </>
  );
}

/** One group of the launcher's tiles (OwnWing's own apps, or the extensions added to this install). */
function AppTiles({ head, apps }: { head: string; apps: AppAccess[] }) {
  if (apps.length === 0) return null;
  return (
    <section className="group">
      <h2 className="group-head">{head}</h2>
      <ul className="tiles">
        {apps.map((a) => (
          <li key={a.id}>
            <a className="tile panel" href={a.url}>
              <AppMark id={a.id} size={56} />
              <span className="tile-text">
                <span className="name">{a.name}</span>
                <span className="sub">{coreText(a.detail)}</span>
              </span>
              <span className="tile-go" aria-hidden><Glyph kind="arrow" size={15} weight={2} /></span>
            </a>
          </li>
        ))}
      </ul>
    </section>
  );
}

// --- you -----------------------------------------------------------------------------------------------

/** The account itself: who you are, how you signed in, where it leads, what happened lately. */
export function Profile({ me }: PaneProps) {
  useTitle(t("account.title", "Your account"));
  const user = me.user!;
  const method = unlockMethod();
  const { data: devs } = useApi<{ devices: Device[]; browsers: Browser[] }>("/api/devices");
  const { data: act } = useApi<{ events: AuditEvent[] }>("/api/account/activity?limit=8");
  const { confirm, dialog } = useConfirm();
  const count = devs ? devs.devices.length + (devs.browsers ?? []).length : null;
  const how = me.amr === "passkey" ? method : t("account.your_passcode", "your passcode");
  return (
    <>
      <NavBar title={<span className="sr">{t("account.title", "Your account")}</span>} />
      <header className="hero">
        <Avatar name={user.name} seed={user.sub} size={84} />
        <h1 className="title-2">{user.name}</h1>
        <p className="footnote"><bdi>@{user.username}</bdi> · {kindLabel(user.kind)}{user.sub === "owner" ? <> · {t("account.owner", "owner")}</> : null}</p>
      </header>
      <Group foot={t("account.foot", "Your name and username are set by your OwnWing admin. Your username is what you type with your passcode on a new device.")}>
        <Row title={t("account.name", "Name")} value={user.name} />
        <Row title={t("account.username", "Username")} value={<bdi dir="ltr">@{user.username}</bdi>} />
        <Row title={t("account.kind", "Account")} value={kindLabel(user.kind)} />
      </Group>
      <Group>
        <Row icon={<Chip glyph="lock" color="green" />} title={t("settings.security", "Sign-in & security")} sub={t("account.signed_in_with", "Signed in with {how}{time, select, none {} other { at {time}}}", { how, time: at(me.authTime) ?? "none" })} href="/security" />
        <Row icon={<Chip glyph="laptop" color="gray" />} title={t("devices.title", "Devices and sessions")} value={count === null ? undefined : tr().number(count)} href="/security/devices" />
      </Group>
      <YourStorage />
      {act && act.events.length > 0 && (
        <Group head={t("account.recent", "Recent activity")}>
          {act.events.map((e, i) => {
            const d = describe(e, {}, user.sub, t("activity.an_admin", "An admin"));
            return <Row key={i} icon={<span className={`dot ${d.tone}`} style={{ margin: "0 4px" }} />} title={d.text} sub={e.ip ? t("activity.from_ip", "from {ip}", { ip: e.ip }) : undefined} value={<span className="caption">{ago(e.at)}</span>} />;
          })}
        </Group>
      )}
      <Group>
        <Row title={t("signout.row", "Sign out")} tone="danger" center onClick={async () => {
          if (await confirm({ title: t("signout.title", "Sign out of OwnWing ID?"), message: t("signout.message", "This browser signs out. Apps already open keep their own session until it runs out."), confirm: t("signout.confirm", "Sign Out"), destructive: true })) await signOut();
        }} />
      </Group>
      {dialog}
    </>
  );
}

// --- sign-in & security ----------------------------------------------------------------------------

type Passkeys = { passkeys: Passkey[]; canAdd: boolean };
type Devs = { devices: Device[]; browsers: Browser[]; current: string | null };

/** Every device a passkey has been on: where it was made, then where it signed in, latest first. */
function passkeyDevices(p: Passkey): { device: Kind; lastUsedAt?: number }[] {
  const out: { device: Kind; lastUsedAt?: number }[] = [...p.usedOn];
  if (!out.some((u) => u.device === p.device)) out.push({ device: p.device });
  return out;
}
const apple = (p: Passkey) => p.synced && ["iphone", "ipad", "mac"].includes(p.device);
const passkeyTitle = (p: Passkey) => (apple(p) ? t("passkey.icloud", "iCloud Keychain passkey") : t("passkey.title", "{unlock} on {device}", { unlock: kindUnlock(p.device), device: kindName(p.device) }));
const lastUse = (p: Passkey) => Math.max(0, ...p.usedOn.map((u) => u.lastUsedAt));

/** Passcode, two-step codes, passkeys, devices: the same groups and words as the iPhone app's. */
export function Security({ me, reload }: PaneProps) {
  useTitle(t("settings.security", "Sign-in & security"));
  const method = unlockMethod();
  const child = me.user!.kind === "child";
  const keys = useApi<Passkeys>("/api/passkeys");
  const { data: devs } = useApi<Devs>("/api/devices");
  const { confirm, dialog } = useConfirm();
  const [sheet, setSheet] = useState<"passcode" | "totp" | null>(null);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const count = devs ? devs.devices.length + (devs.browsers ?? []).length : null;

  async function addPasskey() {
    setAdding(true);
    setError(null);
    const o = await call<{ options: Parameters<typeof startRegistration>[0]["optionsJSON"] }>("POST", "/api/passkeys/options");
    if (!o.ok) {
      setAdding(false);
      return setError(o.error);
    }
    try {
      const response = await startRegistration({ optionsJSON: o.data.options });
      const r = await call("POST", "/api/passkeys", { response, name: deviceName(), device: deviceKind() });
      if (!r.ok) return setError(r.error);
      void keys.reload();
    } catch {
      setError(t("security.passkey_failed", "{method} wasn't turned on.", { method }));
    } finally {
      setAdding(false);
    }
  }

  async function twoStep(on: boolean) {
    if (on) return setSheet("totp");
    if (!(await confirm({ title: t("totp.off.title", "Turn off two-step codes?"), message: t("totp.off.message", "A passcode alone will sign you in again."), confirm: t("totp.off.confirm", "Turn Off"), destructive: true }))) return;
    const r = await call("DELETE", "/api/account/totp");
    if (!r.ok) return setError(r.error);
    void reload();
  }

  return (
    <>
      <NavBar title={t("settings.security", "Sign-in & security")} />
      <Group head={t("passcode.head", "Passcode")} foot={child ? t("passcode.foot.child", "Your OwnWing admin looks after your passcode.") : t("passcode.foot", "For a new device, and to add a passkey. A short sentence is easy to remember.")}>
        <Row icon={<Chip glyph="asterisk" color="gray" />} title={t("passcode.change", "Change passcode")} value={child ? t("passcode.managed", "Managed by your admin") : undefined} onClick={child ? undefined : () => setSheet("passcode")} chevron={!child} />
      </Group>
      <Group head={t("totp.head", "Two-step codes")} foot={me.mfa ? t("totp.foot.on", "On: a passcode sign-in also asks for the 6-digit code from your authenticator app.") : t("totp.foot.off", "With it on, a passcode alone can't sign anyone in as you.")}>
        <Row icon={<Chip glyph="shield" color="blue" />} title={t("totp.head", "Two-step codes")} trailing={<Toggle label={t("totp.head", "Two-step codes")} checked={!!me.mfa} disabled={!!me.mfa && child} onChange={twoStep} />} />
      </Group>
      <Group
        head={t("passkeys.head", "Passkeys")}
        foot={t("passkeys.foot", "A passkey signs you in to OwnWing ID in a browser with {method}. An iCloud Keychain passkey reaches your iPhone, iPad and Mac by itself.{cannotAdd, select, yes { To add one on a device without it, sign in there with your passcode.} other {}} The OwnWing app on your iPhone has its own lock, set in the app.", { method, cannotAdd: keys.data && !keys.data.canAdd ? "yes" : "no" })}
      >
        {!keys.data && <Row title={<Spinner />} />}
        {keys.data?.passkeys.length === 0 && <li><div className="row empty">{t("passkeys.empty", "No passkeys yet.")}</div></li>}
        {keys.data?.passkeys.map((p) => (
          <Row
            key={p.id}
            icon={<Chip glyph={unlockGlyph(unlockEnglish(p.device))} color="green" />}
            title={passkeyTitle(p)}
            sub={t("passkey.made", "{generic, select, yes {Made on a device {date}} other {Made on the {device} {date}}}{synced, select, yes { · syncs} other {}}", { generic: p.device === "other" ? "yes" : "no", device: kindName(p.device), date: when(p.createdAt), synced: p.synced ? "yes" : "no" })}
            href={`/security/passkeys/${encodeURIComponent(p.id)}`}
          />
        ))}
        {keys.data?.canAdd && (
          <Row tone="action" icon={<span className="chip" style={{ background: "none", color: "var(--accent)" }}>{adding ? <Spinner /> : <Glyph kind="plus" size={22} weight={2.2} />}</span>} title={t("passkeys.add", "Add {method} on this {device}", { method, device: deviceName() })} onClick={addPasskey} disabled={adding} />
        )}
      </Group>
      <Group foot={t("devices.foot", "Each browser and each iPhone, iPad or Mac with the OwnWing app that is signed in as you.")}>
        <Row icon={<Chip glyph="laptop" color="gray" />} title={t("devices.title", "Devices and sessions")} value={count === null ? undefined : tr().number(count)} href="/security/devices" />
      </Group>
      <Group foot={t("apppw.row.foot", "For the iPhone's and the Mac's own Calendar, Reminders and Contacts, and other apps that ask for a password.")}>
        <AppPasswordsRow />
      </Group>
      <Group foot={t("agents.row.foot", "Coding agents such as Claude Code that use your apps through OwnWing's MCP server.")}>
        <AgentsRow />
      </Group>
      {error && <p className="message error" role="alert" style={{ marginTop: 16 }}>{error}</p>}
      {sheet === "passcode" && <PasscodeSheet onClose={() => setSheet(null)} />}
      {sheet === "totp" && <TotpSheet onClose={() => setSheet(null)} onDone={() => { setSheet(null); void reload(); }} />}
      {dialog}
    </>
  );
}

/** One passkey: what it is, where it signs in, removing it. */
export function PasskeyDetail({ me, id }: PaneProps & { id: string }) {
  const { data, reload } = useApi<Passkeys>("/api/passkeys");
  const { confirm, dialog } = useConfirm();
  const [error, setError] = useState<string | null>(null);
  const p = data?.passkeys.find((x) => x.id === id);
  useTitle(p ? passkeyTitle(p) : t("passkey.one", "Passkey"));
  if (!data) return <NavBar back={security()} title={<Spinner />} />;
  if (!p) return (<><NavBar back={security()} title={t("passkey.one", "Passkey")} /><Group><li><div className="row empty">{t("passkey.gone", "This passkey is gone.")}</div></li></Group></>);
  async function remove() {
    if (!(await confirm({ title: t("passkey.remove.title", "Remove this passkey?"), message: t("passkey.remove.message", "{unlock} won't sign you in to OwnWing with it any more.", { unlock: kindUnlock(p!.device) }), confirm: t("ui.remove", "Remove"), destructive: true }))) return;
    const r = await call<{ signedOut?: boolean }>("DELETE", "/api/passkeys", { id });
    if (!r.ok) return setError(r.error);
    if (r.data.signedOut) return location.replace("/signin");
    await reload();
    navigate("/security");
  }
  return (
    <>
      <NavBar back={security()} title={passkeyTitle(p)} />
      <Group>
        <Row title={t("passkey.kind", "Kind")} value={apple(p) ? t("passkey.kind.icloud", "iCloud Keychain") : p.synced ? t("passkey.kind.synced", "Synced passkey") : t("passkey.kind.local", "On this device only")} />
        <Row title={t("passkey.made_on", "Made on")} value={t("passkey.made_on.value", "{device}, {date}", { device: kindName(p.device), date: when(p.createdAt) })} />
        <Row title={t("passkey.last_used", "Last used")} value={lastUse(p) ? ago(lastUse(p)) : t("passkey.not_yet", "Not yet")} />
      </Group>
      <Group head={t("passkey.signs_in_on", "Signs in on")} foot={p.synced ? t("passkey.foot.synced", "It syncs to your other Apple devices by itself.") : t("passkey.foot.local", "It stays on the device it was made on.")}>
        {passkeyDevices(p).map((u) => (
          <Row key={u.device} icon={<Chip glyph={deviceGlyph(u.device)} color="gray" />} title={kindName(u.device)} value={u.lastUsedAt ? ago(u.lastUsedAt) : t("devices.not_used", "Not used yet")} />
        ))}
      </Group>
      {me.user!.kind !== "child" && (
        <Group foot={error ?? undefined} footTone={error ? "error" : undefined}>
          <Row title={t("passkey.remove", "Remove passkey")} tone="danger" center onClick={remove} />
        </Group>
      )}
      {dialog}
    </>
  );
}

/** One list for everything signed in: the OwnWing app on each iPhone / iPad / Mac, and each browser. */
type Signed = { id: string; kind: Kind; title: string; badge: string; how?: string; detail: string | null; since: number; lastUsedAt?: number | null; secure?: string | null; current: boolean; app: boolean };

function signedIn(devices: Device[], browsers: Browser[], current: string | null): Signed[] {
  const how = (b: Browser) => (b.amr === "passkey" ? kindUnlock(b.device) : t("device.a_passcode", "a passcode"));
  const rows: Signed[] = [
    ...browsers.map((b) => ({
      id: b.id,
      kind: b.device,
      title: t("device.browser_on", "{browser} on {device}", { browser: b.browser, device: b.device === "other" ? t("device.a_device", "a device") : kindName(b.device) }),
      badge: b.id === current ? t("device.this_browser", "This browser") : t("device.browser", "Browser"),
      how: how(b),
      detail: t("device.signed_in_with", "Signed in with {how}", { how: how(b) }),
      since: b.createdAt,
      lastUsedAt: b.lastUsedAt,
      current: b.id === current,
      app: false,
    })),
    ...devices.map((d) => ({
      id: d.id,
      kind: d.kind ?? "iphone",
      title: d.name,
      badge: t("device.app", "OwnWing app"),
      detail: null,
      secure: deviceSecurity(d),
      since: d.createdAt,
      lastUsedAt: d.lastUsedAt,
      current: false,
      app: true,
    })),
  ];
  return rows.sort((a, b) => Number(b.current) - Number(a.current) || (b.lastUsedAt ?? 0) - (a.lastUsedAt ?? 0));
}

const deviceRow = (d: Signed) => (
  <Row
    key={d.id}
    icon={<Chip glyph={deviceGlyph(d.kind)} color={d.current ? "blue" : d.app ? "indigo" : "gray"} />}
    title={d.title}
    sub={d.secure ?? d.detail ?? undefined}
    value={<span className="caption">{d.current ? t("time.now.cap", "Now") : d.lastUsedAt ? ago(d.lastUsedAt) : t("devices.not_used", "Not used yet")}</span>}
    href={`/security/devices/${encodeURIComponent(d.id)}`}
  />
);

/** Where you're signed in: this browser, the OwnWing app on each device, other browsers. */
export function Devices({ me }: PaneProps) {
  useTitle(t("devices.title", "Devices and sessions"));
  const method = unlockMethod();
  const child = me.user!.kind === "child";
  const { data, reload } = useApi<Devs>("/api/devices");
  const { confirm, dialog } = useConfirm();
  const [error, setError] = useState<string | null>(null);
  if (!data) return <NavBar back={security()} title={t("devices.title", "Devices and sessions")} />;
  const signed = signedIn(data.devices, data.browsers ?? [], data.current ?? null);
  const here = signed.filter((d) => d.current);
  const apps = signed.filter((d) => d.app);
  const others = signed.filter((d) => !d.current && !d.app);

  async function signOutOthers() {
    if (!(await confirm({ title: t("devices.others.title", "Sign out everywhere else?"), message: t("devices.others.message", "Every other browser and device needs {method} or your passcode again. This browser stays signed in.", { method }), confirm: t("signout.confirm", "Sign Out"), destructive: true }))) return;
    const r = await call<{ count: number }>("DELETE", "/api/devices", { id: "others" });
    if (!r.ok) return setError(r.error);
    void reload();
  }

  return (
    <>
      <NavBar back={security()} title={t("devices.title", "Devices and sessions")} />
      {here.length > 0 && <Group head={t("device.this_browser", "This browser")}>{here.map(deviceRow)}</Group>}
      {apps.length > 0 && <Group head={t("devices.app.head", "The OwnWing app")} foot={t("devices.app.foot", "The app on each iPhone, iPad or Mac; its lock (Face ID, Touch ID or fingerprint) is set in the app.")}>{apps.map(deviceRow)}</Group>}
      {others.length > 0 && <Group head={t("devices.others.head", "Other browsers")}>{others.map(deviceRow)}</Group>}
      {!child && signed.length > 1 && (
        <Group foot={error ?? t("devices.signout.foot", "Signing a device out ends its OwnWing ID sign-in, so it needs {method} or your passcode again. In a browser, an app already open keeps its own session until it runs out.", { method })} footTone={error ? "error" : undefined}>
          <Row title={t("devices.others.row", "Sign out everywhere else")} tone="danger" center onClick={signOutOthers} />
        </Group>
      )}
      {dialog}
    </>
  );
}

/** One browser or device: what it is, since when, signing it out. */
export function DeviceDetail({ me, id }: PaneProps & { id: string }) {
  const child = me.user!.kind === "child";
  const { data, reload } = useApi<Devs>("/api/devices");
  const { confirm, dialog } = useConfirm();
  const [error, setError] = useState<string | null>(null);
  const back = { href: "/security/devices", label: t("device.back", "Devices") };
  const d = data ? signedIn(data.devices, data.browsers ?? [], data.current ?? null).find((x) => x.id === id) : undefined;
  useTitle(d?.title ?? t("device.one", "Device"));
  if (!data) return <NavBar back={back} title={<Spinner />} />;
  if (!d) return (<><NavBar back={back} title={t("device.one", "Device")} /><Group><li><div className="row empty">{t("device.gone", "It isn't signed in any more.")}</div></li></Group></>);
  async function out() {
    const ok = await confirm({
      title: d!.current ? t("device.signout.this.title", "Sign out of this browser?") : t("device.signout.title", "Sign out {title}?", { title: d!.title }),
      message: d!.current ? t("device.signout.this.message", "You'll be on the sign-in page next.") : t("device.signout.message", "It needs a passkey or the passcode again to sign in."),
      confirm: t("signout.confirm", "Sign Out"),
      destructive: true,
    });
    if (!ok) return;
    const r = await call<{ signedOut?: boolean }>("DELETE", "/api/devices", { id });
    if (!r.ok) return setError(r.error);
    if (r.data.signedOut) return location.replace("/signin");
    await reload();
    navigate("/security/devices");
  }
  return (
    <>
      <NavBar back={back} title={d.title} />
      <header className="hero" style={{ paddingTop: 0 }}>
        <Chip glyph={deviceGlyph(d.kind)} color={d.current ? "blue" : d.app ? "indigo" : "gray"} big />
        <p className="footnote">{d.badge}</p>
      </header>
      <Group>
        {d.how && <Row title={t("device.signed_in_with.row", "Signed in with")} value={d.how} />}
        {d.secure && <Row title={t("device.security", "Security")} sub={d.secure} />}
        <Row title={t("device.since", "Since")} value={when(d.since)} />
        <Row title={t("device.last_active", "Last active")} value={d.current ? t("time.now.cap", "Now") : d.lastUsedAt ? ago(d.lastUsedAt) : t("devices.not_used", "Not used yet")} />
      </Group>
      {(!child || d.current) && (
        <Group foot={error ?? (d.app ? t("device.foot.app", "The app signs out of OwnWing ID and every module in it.") : t("device.foot.browser", "An app already open in that browser keeps its own session until it runs out."))} footTone={error ? "error" : undefined}>
          <Row title={d.current ? t("device.signout.this.row", "Sign out of this browser") : t("device.signout.row", "Sign out this device")} tone="danger" center onClick={out} />
        </Group>
      )}
      {dialog}
    </>
  );
}

/** Change the passcode: the current one, then the new one. */
function PasscodeSheet({ onClose }: { onClose: () => void }) {
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  async function save(e?: React.FormEvent) {
    e?.preventDefault();
    setBusy(true);
    setMsg(null);
    const r = await call("POST", "/api/account/passcode", { current, passcode: next });
    setBusy(false);
    if (!r.ok) return setMsg({ ok: false, text: r.error });
    setCurrent("");
    setNext("");
    setMsg({ ok: true, text: t("passcode.changed", "Your passcode is changed. Use it next time on a new device.") });
    setTimeout(onClose, 1800);
  }
  const ready = !busy && !!current && next.length >= 8;
  return (
    <Sheet title={t("passcode.sheet", "Change Passcode")} onClose={onClose} action={<button className="text-btn bold" disabled={!ready} onClick={() => save()}>{busy ? <Spinner /> : t("ui.save", "Save")}</button>}>
      <form onSubmit={save}>
        <Group foot={msg?.text ?? t("passcode.min", "At least 8 characters.")} footTone={msg ? (msg.ok ? "ok" : "error") : undefined}>
          <FieldRow label={t("passcode.current", "Current")} type="password" autoComplete="current-password" value={current} onChange={setCurrent} required autoFocus placeholder={t("ui.required", "Required")} />
          <FieldRow label={t("passcode.new", "New")} type="password" autoComplete="new-password" minLength={8} value={next} onChange={setNext} required placeholder={t("passcode.min.placeholder", "At least 8 characters")} />
        </Group>
        <button type="submit" hidden />
      </form>
    </Sheet>
  );
}

/** Two-step codes: a secret for their authenticator app (QR code, or typed), then its first code. */
function TotpSheet({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [setup, setSetup] = useState<{ secret: string; uri: string } | null>(null);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => {
    void call<{ secret: string; uri: string }>("POST", "/api/account/totp").then((r) => (r.ok ? setSetup(r.data) : setMsg({ ok: false, text: r.error })));
  }, []);
  async function confirm(e?: React.FormEvent) {
    e?.preventDefault();
    setBusy(true);
    setMsg(null);
    const r = await call("POST", "/api/account/totp/confirm", { code: code.replace(/\s/g, "") });
    setBusy(false);
    if (!r.ok) return setMsg({ ok: false, text: r.error });
    setMsg({ ok: true, text: t("totp.on", "Two-step codes are on. A passcode sign-in now asks for one.") });
    setTimeout(onDone, 1800);
  }
  const ready = !busy && code.replace(/\s/g, "").length === 6;
  return (
    <Sheet title={t("totp.sheet", "Two-Step Codes")} onClose={onClose} action={<button className="text-btn bold" disabled={!ready} onClick={() => confirm()}>{busy ? <Spinner /> : t("totp.turn_on", "Turn On")}</button>}>
      {!setup ? (
        <Group foot={msg?.text} footTone="error"><li><div className="row empty" style={{ justifyContent: "center" }}><Spinner /></div></li></Group>
      ) : (
        <form onSubmit={confirm}>
          <Group head={t("totp.scan", "Scan with your authenticator")} foot={t("totp.scan.foot", "Your iPhone's camera adds it to Passwords, which keeps the codes and fills them in. Any authenticator app works too.")}>
            <li>
              <div className="invite">
                <a href={setup.uri} aria-label={t("totp.add", "Add to an authenticator app on this device")}><QR text={setup.uri} /></a>
                <p className="footnote">{t("totp.key", "Or type this key:")} <code dir="ltr" style={{ wordBreak: "break-all", color: "var(--ink)" }}>{setup.secret.replace(/(.{4})/g, "$1 ").trim()}</code></p>
              </div>
            </li>
          </Group>
          <Group head={t("totp.then", "Then the 6-digit code it shows")} foot={msg?.text} footTone={msg ? (msg.ok ? "ok" : "error") : undefined}>
            <FieldRow label={t("totp.code", "Code")} autoComplete="one-time-code" inputMode="numeric" maxLength={7} value={code} onChange={setCode} required autoFocus placeholder="000000" />
          </Group>
          <button type="submit" hidden />
        </form>
      )}
    </Sheet>
  );
}

// --- general -------------------------------------------------------------------------------------------

const looks = (): { id: Theme; label: string }[] => [
  { id: "system", label: t("general.language.automatic", "Automatic") },
  { id: "light", label: t("general.look.light", "Light") },
  { id: "dark", label: t("general.look.dark", "Dark") },
];
const shade = { light: ["#E5E4E7", "#FDFDFE", "#D5D4D8"], dark: ["#0B0A0D", "#1C1B1F", "#38373C"] };

/** One little screen per look: Automatic is half light, half dark. */
function LookScreen({ id }: { id: Theme }) {
  const half = (s: string[]) => (
    <span style={{ background: s[0] }}>
      <i style={{ background: "#1068F0", width: "70%" }} />
      <i style={{ background: s[1] }} />
      <i style={{ background: s[2], width: "80%" }} />
    </span>
  );
  const a = id === "dark" ? shade.dark : shade.light;
  const b = id === "light" ? shade.light : shade.dark;
  return <span className="screen" aria-hidden>{half(a)}{half(b)}</span>;
}

/** Appearance (light, dark or the system's), then the language. */
export function General({ me }: PaneProps) {
  useTitle(t("general.title", "General"));
  const [theme, setThemeState] = useState<Theme>(getTheme());
  function choose(look: Theme) {
    setTheme(look);
    setThemeState(look);
    void call("PUT", "/api/prefs", { theme: look });
  }
  return (
    <>
      <NavBar title={t("general.title", "General")} />
      <Group head={t("general.appearance", "Appearance")} foot={t("general.appearance.foot", "For every OwnWing app, here and on your iPhone. Automatic follows the device.")}>
        <li>
          <div className="looks" role="group" aria-label={t("general.appearance", "Appearance")}>
            {looks().map((l) => (
              <button key={l.id} type="button" className="look" aria-pressed={theme === l.id} onClick={() => choose(l.id)}>
                <LookScreen id={l.id} />
                <span>{l.label}</span>
                <span className="check"><Glyph kind="check" size={13} weight={3} /></span>
              </button>
            ))}
          </div>
        </li>
      </Group>
      <LanguageGroup me={me} />
    </>
  );
}
