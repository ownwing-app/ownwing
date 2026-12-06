import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import qrcode from "qrcode-generator";
import { call, deviceKind, initials, rememberApps, tone, type Me } from "./api";
import { LOGO_INK, LOGO_VIEWBOX, LOGO_WING } from "./logo";
import { Glyph, Mark, type GlyphKind } from "./marks";
import { follow } from "./router";
import { t, tr } from "./i18n";

// --- small pieces ------------------------------------------------------------------------------

/** The activity indicator: eight spokes stepping round, label-2 (white on a filled button). */
export function Spinner({ size = 20, onAccent = false, label }: { size?: number; onAccent?: boolean; label?: string }) {
  return (
    <svg className={`spinner${onAccent ? " on-accent" : ""}`} width={size} height={size} viewBox="0 0 20 20" role="img" aria-label={label ?? t("ui.loading", "Loading")}>
      {Array.from({ length: 8 }, (_, i) => (
        <rect key={i} x="9" y="1.5" width="2" height="5" rx="1" fill="currentColor" opacity={0.25 + (i / 8) * 0.75} transform={`rotate(${i * 45} 10 10)`} />
      ))}
    </svg>
  );
}

export function Avatar({ name, seed, size = 40 }: { name: string; seed: string; size?: number }) {
  return (
    <span className="avatar" style={{ width: size, height: size, fontSize: size * 0.4, background: tone(seed) }} aria-hidden>
      {initials(name)}
    </span>
  );
}

/** A settings icon: the glyph in white on a rounded square of one of the family's colours. */
export type ChipColor = "blue" | "green" | "indigo" | "cyan" | "red" | "gray";
export function Chip({ glyph, color = "gray", big = false }: { glyph: GlyphKind; color?: ChipColor; big?: boolean }) {
  return (
    <span className={`chip ${color}${big ? " big" : ""}`} aria-hidden>
      <Glyph kind={glyph} size={big ? 24 : 18} weight={2} />
    </span>
  );
}

/** The full logo (the symbol above the wordmark): the setup welcome and the about page only. */
export function FullLogo({ width = 148 }: { width?: number }) {
  const id = `wing${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  return (
    <svg className="full-logo" style={{ width }} viewBox={LOGO_VIEWBOX} role="img" aria-label="OwnWing">
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1" gradientUnits="objectBoundingBox">
          <stop offset="0" stopColor="#4A94FF" />
          <stop offset="1" stopColor="#1060F0" />
        </linearGradient>
      </defs>
      {LOGO_INK.map((d, i) => <path key={i} fillRule="evenodd" fill="currentColor" d={d} />)}
      {LOGO_WING.map((d, i) => <path key={i} fillRule="evenodd" fill={`url(#${id})`} d={d} />)}
    </svg>
  );
}

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return <input type="checkbox" role="switch" className="switch" aria-label={label} checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />;
}

/** A choice in a row: the value in label-2 with up-down chevrons; the system's own menu opens. */
export function Picker<T extends string>({ value, options, onChange, label, disabled }: { value: T; options: { id: T; label: string }[]; onChange: (v: T) => void; label: string; disabled?: boolean }) {
  return (
    <span className="picker">
      <select aria-label={label} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
      </select>
      <Glyph kind="updown" size={14} weight={2} />
    </span>
  );
}

// --- the inset grouped list ---------------------------------------------------------------------

/** One group: an optional header above, inset rounded rows, a footer that explains. */
export function Group({ head, foot, footTone, children, className }: { head?: ReactNode; foot?: ReactNode; footTone?: "ok" | "error"; children: ReactNode; className?: string }) {
  return (
    <section className={`group${className ? ` ${className}` : ""}`}>
      {head && <h2 className="group-head">{head}</h2>}
      <ul className="cells">{children}</ul>
      {foot && <p className={`group-foot${footTone ? ` ${footTone}` : ""}`} role={footTone ? "status" : undefined}>{foot}</p>}
    </section>
  );
}

type RowProps = {
  icon?: ReactNode;
  /** what the icon is, for the hairline's inset: a 29 px chip or mark, or an avatar */
  lead?: "chip" | "avatar" | "mark";
  title: ReactNode;
  sub?: ReactNode;
  value?: ReactNode;
  /** a page here (the router), or an address elsewhere (`external`) */
  href?: string;
  external?: boolean;
  onClick?: () => void;
  trailing?: ReactNode;
  chevron?: boolean;
  tone?: "action" | "danger";
  center?: boolean;
  disabled?: boolean;
  current?: boolean;
  tall?: boolean;
  check?: boolean;
};

/** A row: chip, title (and a line under it), a value in label-2, a chevron when it opens a page; a
 * toggle or a picker sits where the chevron would. */
export function Row({ icon, lead = "chip", title, sub, value, href, external, onClick, trailing, chevron, tone: rowTone, center, disabled, current, tall, check }: RowProps) {
  const cls = ["row", rowTone, center && "center", tall && "tall"].filter(Boolean).join(" ");
  const showChevron = chevron ?? (!!href && !external);
  const inner = (
    <>
      {icon}
      <span className="text">
        <span className="title">{title}</span>
        {sub && <span className="sub">{sub}</span>}
      </span>
      {value !== undefined && value !== null && value !== false && <span className="value">{value}</span>}
      {trailing}
      {check !== undefined && <span className="check" style={{ visibility: check ? "visible" : "hidden" }}><Glyph kind="check" size={20} weight={2.2} /></span>}
      {external && <span className="chev"><Glyph kind="arrow" size={16} weight={2} /></span>}
      {showChevron && <span className="chev"><Glyph kind="chevron" size={16} weight={2.2} /></span>}
    </>
  );
  const li = icon ? `with-${lead}` : undefined;
  if (href && !disabled) {
    return (
      <li className={li}>
        <a className={cls} href={href} onClick={external ? undefined : follow} aria-current={current ? "page" : undefined}>{inner}</a>
      </li>
    );
  }
  if (onClick) {
    return (
      <li className={li}>
        <button type="button" className={cls} onClick={onClick} disabled={disabled}>{inner}</button>
      </li>
    );
  }
  return (
    <li className={li}>
      <div className={cls}>{inner}</div>
    </li>
  );
}

/** A labelled text field as a row: the label on the left, the text on the right. */
export function FieldRow({ label, value, onChange, ...rest }: { label: string; value: string; onChange: (v: string) => void } & Omit<React.InputHTMLAttributes<HTMLInputElement>, "value" | "onChange">) {
  const id = useId();
  return (
    <li>
      <label className="row" htmlFor={id}>
        <span>{label}</span>
        <input id={id} className="inline" value={value} onChange={(e) => onChange(e.target.value)} {...rest} />
      </label>
    </li>
  );
}

/** A page's top, under the frame's top bar: back to where it came from (a detail page), the title,
 * a line under it, and the page's own action at the end. */
export function NavBar({ back, title, sub, trailing }: { back?: { href: string; label: string }; title: ReactNode; sub?: ReactNode; trailing?: ReactNode }) {
  return (
    <div className="page-head">
      <div className="page-head-text">
        {back && (
          <a className="back" href={back.href} onClick={follow}>
            <Glyph kind="back" size={15} weight={2.4} />
            {back.label}
          </a>
        )}
        <h1 className="page-title">{title}</h1>
        {sub && <p className="page-sub">{sub}</p>}
      </div>
      {trailing && <div className="page-tools">{trailing}</div>}
    </div>
  );
}

// --- brand moments: sign-in, waiting, errors ------------------------------------------------------

export function Foot() {
  return (
    <p className="brand-foot">
      <Glyph kind="lock" size={12} weight={2} /> OwnWing ID · <bdi>{location.host}</bdi> · {t("brand.private", "private to your server")}
    </p>
  );
}

/** The small line under a title when an app sent you: "with OwnWing". */
export function WithOwnWing() {
  return (
    <span className="with-ownwing">
      {t("brand.with", "with")} <Mark kind="home" size={16} bare /> OwnWing
    </span>
  );
}

/** The sign-in pages' frame: a centred column on the grouped background, the footnote at the bottom. */
export function BrandPage({ children }: { children: ReactNode }) {
  return (
    <main className="brand-page">
      <div className="brand-col">{children}</div>
      <Foot />
    </main>
  );
}

/** Waiting or redirecting: the mark of where you're going, a spinner and one sentence; "Cancel"
 * after three seconds. Never a blank page. */
export function Waiting({ mark, text, sub, onCancel }: { mark?: ReactNode; text: string; sub?: string; onCancel?: () => void }) {
  const [late, setLate] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setLate(true), 3000);
    return () => clearTimeout(t);
  }, []);
  return (
    <BrandPage>
      <div className="waiting" role="status" aria-live="polite">
        {mark ?? <Mark kind="home" size={64} />}
        <p className="line"><Spinner label="" /> {text}</p>
        {sub && <p className="sub">{sub}</p>}
        {onCancel && <button className={`text-btn cancel${late ? " shown" : ""}`} onClick={onCancel} tabIndex={late ? 0 : -1}>{t("brand.cancel", "Cancel")}</button>}
      </div>
    </BrandPage>
  );
}

/** Something went wrong, or isn't possible: a symbol in a soft circle (red only for real
 * failures), what happened, what to do, one button. */
export function ErrorView({ symbol = "info", danger = false, art, title, text, action, secondary }: { symbol?: GlyphKind; danger?: boolean; art?: ReactNode; title: string; text: ReactNode; action: { label: string; href?: string; onClick?: () => void }; secondary?: { label: string; href?: string; onClick?: () => void } }) {
  return (
    <BrandPage>
      <header className="brand-head">
        {art ?? <span className={`symbol${danger ? " danger" : ""}`}><Glyph kind={symbol} size={36} weight={2} /></span>}
        <h1 className="large-title">{title}</h1>
        <p className="body">{text}</p>
      </header>
      <div className="brand-actions">
        {action.href ? <a className="btn primary block" href={action.href}>{action.label}</a> : <button className="btn primary block" onClick={action.onClick}>{action.label}</button>}
        {secondary && (secondary.href ? <a className="text-btn" href={secondary.href}>{secondary.label}</a> : <button className="text-btn" onClick={secondary.onClick}>{secondary.label}</button>)}
      </div>
    </BrandPage>
  );
}

/** The first moment of any page: the OwnWing tile and a spinner; or why it can't go on. */
export function Loading({ error }: { error?: string | null }) {
  if (error) {
    return <ErrorView symbol="alert" danger title={t("brand.offline", "Can't reach OwnWing ID")} text={error} action={{ label: t("brand.try_again", "Try again"), onClick: () => location.reload() }} />;
  }
  return (
    <BrandPage>
      <div className="waiting">
        <Mark kind="home" size={64} />
        <Spinner />
      </div>
    </BrandPage>
  );
}

// --- sheets and confirmations -----------------------------------------------------------------------

/** A sheet over the page (from the bottom on a phone, centred on a wider screen): Cancel on the
 * left, the title, the action on the right. Escape or the scrim closes it. */
export function Sheet({ title, onClose, action, children, closeLabel }: { title: string; onClose: () => void; action?: ReactNode; children: ReactNode; closeLabel?: string }) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      window.removeEventListener("keydown", k);
      document.body.style.overflow = prev;
    };
  }, [onClose]);
  return (
    <div className="scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <section className="sheet" role="dialog" aria-modal="true" aria-label={title}>
        <header>
          <button className="text-btn" onClick={onClose} style={{ justifySelf: "start" }}>{closeLabel ?? t("brand.cancel", "Cancel")}</button>
          <h2>{title}</h2>
          <span style={{ justifySelf: "end" }}>{action}</span>
        </header>
        {children}
      </section>
    </div>
  );
}

type Ask = { title: string; message?: string; confirm: string; destructive?: boolean };

/** An alert before anything that can't be undone: `await confirm({…})` is true when they agree. */
export function useConfirm(): { confirm: (a: Ask) => Promise<boolean>; dialog: ReactNode } {
  const [ask, setAsk] = useState<(Ask & { done: (v: boolean) => void }) | null>(null);
  const confirm = useCallback((a: Ask) => new Promise<boolean>((done) => setAsk({ ...a, done })), []);
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!ask) return;
    ref.current?.focus();
    const k = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        ask.done(false);
        setAsk(null);
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [ask]);
  const answer = (v: boolean) => {
    ask?.done(v);
    setAsk(null);
  };
  const dialog = ask && (
    <div className="alert-scrim">
      <div className="alert" role="alertdialog" aria-modal="true" aria-label={ask.title}>
        <div className="body-text">
          <h2>{ask.title}</h2>
          {ask.message && <p>{ask.message}</p>}
        </div>
        <div className="buttons">
          <button className="cancel" ref={ref} onClick={() => answer(false)}>{t("brand.cancel", "Cancel")}</button>
          <button className={ask.destructive ? "destructive" : undefined} onClick={() => answer(true)}>{ask.confirm}</button>
        </div>
      </div>
    </div>
  );
  return { confirm, dialog };
}

// --- QR codes and invite links -----------------------------------------------------------------------

/** A QR code drawn as squares in the page's own SVG (dark on white, always). */
export function QR({ text }: { text: string }) {
  const q = qrcode(0, "M");
  q.addData(text);
  q.make();
  const n = q.getModuleCount();
  let d = "";
  for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) if (q.isDark(r, c)) d += `M${c} ${r}h1v1h-1z`;
  return (
    <div className="qr" role="img" aria-label={t("ui.qr", "QR code of the link")}>
      <svg viewBox={`0 0 ${n} ${n}`} shapeRendering="crispEdges">
        <path d={d} fill="#000" />
      </svg>
    </div>
  );
}

/** A setup link to hand over: QR code for their phone's camera, copy, share. */
export function InviteLink({ link, name, expiresAt, purpose }: { link: string; name: string; expiresAt: number; purpose: "invite" | "reset" }) {
  const [copied, setCopied] = useState(false);
  const until = tr().date(expiresAt, { weekday: "short", hour: "numeric", minute: "2-digit" });
  async function copy() {
    await navigator.clipboard.writeText(link).catch(() => undefined);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }
  async function share() {
    const text = purpose === "invite" ? t("invite.share.invite", "{name}, here is your OwnWing invite.", { name }) : t("invite.share.reset", "{name}, here is your OwnWing sign-in link.", { name });
    await navigator.share?.({ title: "OwnWing", text, url: link }).catch(() => undefined);
  }
  return (
    <Group head={purpose === "invite" ? t("invite.head.invite", "Invite for {name}", { name }) : t("invite.head.reset", "Sign-in link for {name}", { name })} foot={t("invite.foot", "Scan it with {name}'s phone camera, or send the link. It works once, until {until}.", { name, until })}>
      <li>
        <div className="invite">
          <QR text={link} />
          <div className="linkbox">
            <code>{link}</code>
            <button className="btn primary small" onClick={copy}>{copied ? t("ui.copied", "Copied") : t("ui.copy", "Copy")}</button>
            {"share" in navigator && <button className="btn gray small" onClick={share}>{t("ui.share", "Share")}</button>}
          </div>
        </div>
      </li>
    </Group>
  );
}

// --- who is signed in ---------------------------------------------------------------------------------

/** The signed-in person, or off to /signin. */
export function useMe(): { me: Me | null; error: string | null; reload: () => Promise<void> } {
  const [me, setMe] = useState<Me | null>(null);
  const [error, setError] = useState<string | null>(null);
  const reload = useCallback(async () => {
    const m = await call<Me>("GET", `/api/me?device=${deviceKind()}`);
    if (!m.ok) return setError(m.error);
    if (!m.data.signedIn) return location.replace(`/signin?return=${encodeURIComponent(location.pathname + location.search)}`);
    rememberApps(m.data.apps);
    setMe(m.data);
  }, []);
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void reload();
  }, [reload]);
  return { me, error, reload };
}

/** Sign out of OwnWing ID in this browser, then to the sign-in page. */
export async function signOut() {
  await call("POST", "/api/signout");
  location.replace("/signin");
}

// --- data for a page ------------------------------------------------------------------------------------

const cache = new Map<string, unknown>();

/** `GET path` for a page, shown at once from the last answer (moving between pages stays instant),
 * then refreshed. `null`: nothing to load yet. */
export function useApi<T>(path: string | null): { data: T | null; error: string | null; reload: () => Promise<void> } {
  const [state, setState] = useState<{ path: string | null; data: T | null; error: string | null }>(() => ({ path, data: path ? ((cache.get(path) as T) ?? null) : null, error: null }));
  const reload = useCallback(async () => {
    if (!path) return;
    const r = await call<T>("GET", path);
    if (r.ok) {
      cache.set(path, r.data);
      setState({ path, data: r.data, error: null });
    } else setState((s) => ({ ...s, path, error: r.error }));
  }, [path]);
  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void reload();
  }, [reload]);
  const data = state.path === path ? state.data : path ? ((cache.get(path) as T) ?? null) : null;
  return { data, error: state.error, reload };
}
