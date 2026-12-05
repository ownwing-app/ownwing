// Across the apps (packages/contracts/workspace/README.md): the top bar's search in every app the person may
// use, storage per person with a soft quota, and removing a person for good (export, then erase).
import { useEffect, useState } from "react";
import { call, type Person } from "./api";
import { AppMark, Glyph } from "./marks";
import { navigate } from "./router";
import { FieldRow, Group, Picker, Row, Sheet, Spinner, useApi } from "./ui";
import { t, tr } from "./i18n";

export type SearchItem = { id: string; title: string; subtitle?: string; kind: string; url: string; date?: number; thumb?: string };
export type SearchGroup = { app: string; name: string; url: string; items: SearchItem[] };
export type Storage = { sub: string; total: number; quotaBytes: number | null; over: boolean; apps: { app: string; name: string; bytes: number; items?: number }[]; unavailable: string[] };
export type EraseJob = {
  sub: string;
  username: string;
  state: "exporting" | "erasing" | "done" | "failed";
  archive: string;
  apps: { app: string; name: string; exported: boolean; erased: boolean; error?: string }[];
  error?: string;
  startedAt: number;
  finishedAt?: number;
};

/** A size as people read it: "1.2 GB" (powers of 1000, as the disks say). */
export function size(bytes: number): string {
  const units = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"] as const;
  let n = bytes;
  let i = 0;
  while (n >= 1000 && i < units.length - 1) {
    n /= 1000;
    i++;
  }
  return tr().number(n, { style: "unit", unit: units[i], unitDisplay: "short", maximumFractionDigits: i >= 3 ? 1 : 0 });
}

/** Every app's answer for `q` (debounced), grouped by app; `failed`: the apps that didn't answer. */
export function useAppSearch(q: string): { groups: SearchGroup[]; failed: string[]; loading: boolean } {
  const [state, setState] = useState<{ q: string; groups: SearchGroup[]; failed: string[] }>({ q: "", groups: [], failed: [] });
  const want = q.trim();
  useEffect(() => {
    if (!want) return;
    let live = true;
    const timer = setTimeout(async () => {
      const r = await call<{ groups: SearchGroup[]; unavailable: string[] }>("GET", `/api/search?q=${encodeURIComponent(want)}&limit=5`);
      if (live) setState({ q: want, groups: r.ok ? r.data.groups : [], failed: r.ok ? r.data.unavailable : [] });
    }, 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [want]);
  if (!want) return { groups: [], failed: [], loading: false };
  return { groups: state.q === want ? state.groups : [], failed: state.q === want ? state.failed : [], loading: state.q !== want };
}

/** A storage report as a group: the total (of the quota), then each app. */
function StorageRows({ s, self }: { s: Storage; self: boolean }) {
  const of = s.quotaBytes ? Math.min(1, s.total / s.quotaBytes) : null;
  const foot = s.over
    ? self
      ? t("storage.over.you", "You're over your storage limit. Nothing is refused; your OwnWing admin may ask you to make room.")
      : t("storage.over", "Over the storage limit. Nothing is refused; the limit only shows here.")
    : s.unavailable.length
      ? t("storage.unavailable", "Some apps didn't answer: {apps}.", { apps: s.unavailable.join(", ") })
      : undefined;
  return (
    <Group head={t("storage.head", "Storage")} foot={foot} footTone={s.over ? "error" : undefined}>
      <Row
        title={t("storage.total", "Total")}
        sub={of !== null ? <span className={`meter${s.over ? " over" : ""}`} role="meter" aria-label={t("storage.used", "Storage used")} aria-valuemin={0} aria-valuemax={1} aria-valuenow={of}><span style={{ width: `${of * 100}%` }} /></span> : undefined}
        value={s.quotaBytes ? t("storage.of", "{used} of {quota}", { used: size(s.total), quota: size(s.quotaBytes) }) : size(s.total)}
      />
      {s.apps.map((a) => (
        <Row key={a.app} icon={<AppMark id={a.app} size={29} />} lead="mark" title={a.name} sub={a.items !== undefined ? t("storage.items", "{n, plural, one {# item} other {# items}}", { n: a.items }) : undefined} value={size(a.bytes)} />
      ))}
    </Group>
  );
}

/** Your own storage, on your account page. */
export function YourStorage() {
  const { data } = useApi<Storage>("/api/account/storage");
  if (!data || (data.apps.length === 0 && data.unavailable.length === 0)) return null;
  return <StorageRows s={data} self />;
}

const QUOTAS = [0, 5e9, 1e10, 5e10, 1e11, 2.5e11, 5e11, 1e12, 2e12];

/** A person's storage and their soft limit, on their page (admins). */
export function PersonStorage({ p, onChanged }: { p: Person; onChanged: () => Promise<void> }) {
  const { data, reload } = useApi<Storage>(`/api/admin/people/${p.sub}/storage`);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const current = p.quotaBytes ?? 0;
  const options = (QUOTAS.includes(current) ? QUOTAS : [...QUOTAS, current].sort((a, b) => a - b)).map((q) => ({ id: String(q), label: q ? size(q) : t("storage.no_limit", "No limit") }));
  async function setQuota(v: string) {
    setBusy(true);
    setError(null);
    const r = await call("PATCH", `/api/admin/people/${p.sub}`, { quotaBytes: Number(v) || null });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    await onChanged();
    await reload();
  }
  return (
    <>
      {data && <StorageRows s={data} self={false} />}
      <Group foot={error ?? t("storage.limit.foot", "A soft limit: past it, {name} and the admins see it here. Nothing is refused.", { name: p.name.split(" ")[0] })} footTone={error ? "error" : undefined}>
        <Row title={t("storage.limit", "Storage limit")} trailing={busy ? <Spinner /> : <Picker label={t("storage.limit", "Storage limit")} value={String(current)} options={options} onChange={setQuota} />} />
      </Group>
    </>
  );
}

/** Removing a person for good: what happens, their username typed, then each app's export and erase. */
export function EraseSheet({ p, onClose }: { p: Person; onClose: () => void }) {
  const [typed, setTyped] = useState("");
  const [job, setJob] = useState<EraseJob | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const first = p.name.split(" ")[0];
  const running = job && (job.state === "exporting" || job.state === "erasing");

  useEffect(() => {
    if (!running) return;
    const timer = setTimeout(async () => {
      const r = await call<EraseJob>("GET", `/api/admin/people/${p.sub}/erase`);
      if (r.ok) setJob(r.data);
    }, 1000);
    return () => clearTimeout(timer);
  }, [running, job, p.sub]);

  async function start() {
    setBusy(true);
    setError(null);
    const r = await call<EraseJob>("POST", `/api/admin/people/${p.sub}/erase`, { confirm: typed.trim() });
    setBusy(false);
    if (!r.ok) return setError(r.error);
    setJob(r.data);
  }

  const done = job?.state === "done";
  if (job) {
    const state = (a: EraseJob["apps"][number]) =>
      a.error ? t("erase.app.failed", "Failed: {error}", { error: a.error }) : a.erased ? t("erase.app.erased", "Exported and erased") : a.exported ? t("erase.app.exported", "Exported") : t("erase.app.waiting", "Waiting");
    return (
      <Sheet title={t("erase.title", "Remove for Good")} onClose={() => (done ? navigate("/people") : onClose())} closeLabel={running ? t("erase.hide", "Hide") : t("ui.done", "Done")}>
        <Group
          head={job.state === "exporting" ? t("erase.exporting", "Exporting…") : job.state === "erasing" ? t("erase.erasing", "Erasing…") : done ? t("erase.done", "{name} was removed for good", { name: first }) : t("erase.failed", "Stopped")}
          foot={done ? t("erase.done.foot", "Their archive is in the folder {folder}, in OwnWing ID's archive.", { folder: job.archive }) : job.state === "failed" ? (job.error ?? "") : t("erase.running.foot", "Each app exports first; nothing is erased until every export is saved.")}
          footTone={job.state === "failed" ? "error" : undefined}
        >
          {job.apps.map((a) => <Row key={a.app} icon={<AppMark id={a.app} size={29} />} lead="mark" title={a.name} value={state(a)} />)}
        </Group>
      </Sheet>
    );
  }
  return (
    <Sheet
      title={t("erase.title", "Remove for Good")}
      onClose={onClose}
      action={<button className="text-btn bold danger" disabled={busy || typed.trim() !== p.username} onClick={start}>{busy ? <Spinner /> : t("ui.remove", "Remove")}</button>}
    >
      <Group foot={t("erase.how", "{name} is paused, then every app exports their things into one archive folder. Once every export is saved, each app erases them and their account is removed. This can't be undone.", { name: first })}>
        <FieldRow label={t("erase.type", "Type {username}", { username: p.username })} value={typed} onChange={setTyped} dir="ltr" autoCapitalize="none" autoCorrect="off" spellCheck={false} autoFocus placeholder={p.username} />
      </Group>
      {error && <p className="message error" role="alert" style={{ marginTop: 16 }}>{error}</p>}
    </Sheet>
  );
}

type TodayItem = { app: string; id: string; title: string; subtitle?: string; kind: "event" | "reminder"; url: string; start?: number; end?: number; allDay?: boolean; due?: number; color?: string };
type Hub = {
  today: TodayItem[];
  recent: { app: string; name: string; url: string; items: SearchItem[] } | null;
  memory: { app: string; name: string; url: string; cover: string; yearsAgo?: number; place?: string | null; count?: number } | null;
  note: string | null;
};

/** When a Today line is: an event's time (or all day), a reminder's (overdue, or today). */
function when(x: TodayItem, now: number): string | undefined {
  if (x.kind === "event") return x.allDay ? t("hub.all_day", "All day") : x.start ? tr().date(x.start, { hour: "numeric", minute: "2-digit" }) : undefined;
  if (!x.due) return t("hub.today", "Today");
  return x.due < now ? t("hub.overdue", "Overdue") : tr().date(x.due, { hour: "numeric", minute: "2-digit" });
}

/** The cards above the launcher's apps: Today, a quick note, recent files, a Photos memory; each
 * one only when its app is there and has something (`GET /api/hub`). */
export function HubCards() {
  const { data } = useApi<Hub>("/api/hub");
  const [now] = useState(() => Date.now());
  if (!data) return null;
  const dot = (c?: string) => <span className="dot" style={{ margin: "0 9px", background: c && /^#[0-9a-f]{6}$/i.test(c) ? c : "var(--accent)" }} aria-hidden />;
  const recent = data.recent;
  return (
    <>
      {data.today.length > 0 && (
        <Group head={t("hub.today_head", "Today")}>
          {data.today.slice(0, 6).map((x) => <Row key={`${x.app}-${x.id}`} icon={dot(x.color)} title={x.title} sub={x.subtitle} value={when(x, now)} href={x.url} external />)}
        </Group>
      )}
      {data.note && (
        <section className="group">
          <a className="btn primary quick-note" href={data.note}>
            <Glyph kind="plus" size={15} weight={2.4} />
            {t("hub.quick_note", "Quick note")}
          </a>
        </section>
      )}
      {recent && (
        <Group head={t("hub.recent", "Recent files")}>
          {recent.items.map((f) => (
            <Row key={f.id} lead="mark" icon={f.thumb ? <img className="search-thumb" src={f.thumb} alt="" loading="lazy" /> : <AppMark id={recent.app} size={29} />} title={f.title} sub={f.subtitle} href={f.url} external />
          ))}
        </Group>
      )}
      {data.memory && (
        <Group head={t("hub.memory", "Memory")}>
          <Row
            lead="mark"
            icon={<img className="search-thumb" src={data.memory.cover} alt="" loading="lazy" />}
            title={data.memory.yearsAgo ? t("hub.years_ago", "{n, plural, one {# year ago} other {# years ago}}", { n: data.memory.yearsAgo }) : t("hub.memory_title", "On this day")}
            sub={[data.memory.place, data.memory.count ? t("hub.photos", "{n, plural, one {# photo} other {# photos}}", { n: data.memory.count }) : null].filter(Boolean).join(" · ")}
            href={data.memory.url}
            external
          />
        </Group>
      )}
    </>
  );
}
