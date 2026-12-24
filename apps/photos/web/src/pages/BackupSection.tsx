// The Backup page (More › Backup, Settings › Phone backup): the phones that back up into this library (GET /api/backup), where
// their photos land, and pause / rename / forget. The backing up itself happens in the OwnWing
// iPhone app (Photos › Backup); this is the web's view of it (docs/decisions/0006-phone-backup.md).
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { PencilSimple, Play, Trash } from "../icons";
import { api } from "../api";
import { ask } from "../confirm";
import { bytes, num } from "../format";
import { t } from "../i18n";
import { Empty } from "../shell";
import { ago } from "./ago";

/** Marks where a code-styled value goes in a message (the placeholder is swapped for it after formatting). */
const MARK = "\u0001";
const withCode = (msg: string, value: string) => {
  const [a, b = ""] = msg.split(MARK);
  return <>{a}<code>{value}</code>{b}</>;
};

export interface BackupDevice {
  id: number;
  name: string;
  folder: string;
  model: string | null;
  created: number;
  last_seen: number;
  paused: boolean;
  report: { state: string; pending: number; pending_bytes: number; issues: number; current: string | null } | null;
  report_at: number | null;
  backed_up: number;
  bytes: number;
  last_backup: number | null;
  in_flight: number;
  failed: number;
}
export interface BackupOverview {
  destination: string;
  sorter_mode: string;
  chunk_size: number;
  max_parallel: number;
  max_file: number;
  storage: { free: number; floor: number; quota: number | null; used: number };
  devices: BackupDevice[];
}

/** The phone's own words for where it stands (its last report). */
export function backupState(d: BackupDevice): string {
  if (d.paused) return t("photos.backup.state_paused_here", "Paused here");
  const r = d.report;
  if (!r) return d.backed_up ? t("photos.backup.state_backed_up", "Backed up") : t("photos.backup.state_not_started", "Not started yet");
  const left = t("photos.backup.left", "{count, plural, one {# left} other {# left}}", { count: r.pending });
  switch (r.state) {
    case "uploading": return t("photos.backup.state_uploading", "Backing up · {left}", { left });
    case "waiting": return t("photos.backup.state_ready", "Ready · {left}", { left });
    case "idle": return t("photos.backup.state_up_to_date", "Up to date");
    case "off": return t("photos.backup.state_off", "Backup is off on the phone");
    case "paused": return r.pending ? t("photos.backup.state_paused_phone_left", "Paused on the phone · {left}", { left }) : t("photos.backup.state_paused_phone", "Paused on the phone");
    case "waiting_for_wifi": return t("photos.backup.state_wifi", "Waiting for Wi-Fi · {left}", { left });
    case "low_power": return t("photos.backup.state_low_power", "Low Power Mode · {left}", { left });
    case "low_data": return t("photos.backup.state_low_data", "Low Data Mode · {left}", { left });
    case "waiting_for_power": return t("photos.backup.state_power", "Waiting to charge · {left}", { left });
    case "unreachable": case "offline": return t("photos.backup.state_away", "Away from home · {left}", { left });
    case "no_access": return t("photos.backup.state_no_access", "No access to its photos");
    case "signed_out": return t("photos.backup.state_signed_out", "Signed out on the phone");
    case "no_library": return t("photos.backup.state_no_library", "No library of their own to back up to");
    case "nas_full": return t("photos.backup.state_full", "The server is full");
    default: return r.pending ? left : t("photos.backup.state_up_to_date", "Up to date");
  }
}

export function BackupSection() {
  const [ov, setOv] = useState<BackupOverview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [name, setName] = useState("");

  const load = () => api.get<BackupOverview>("/api/backup").then((o) => { setOv(o); setError(null); }).catch((e) => setError((e as Error).message));
  useEffect(() => {
    load();
    const timer = window.setInterval(load, 15000);
    return () => window.clearInterval(timer);
  }, []);

  const patch = async (d: BackupDevice, body: { name?: string; paused?: boolean }, what: string) => {
    try {
      await api.patch(`/api/backup/devices/${d.id}`, body);
      toast(what);
      load();
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  const forget = async (d: BackupDevice) => {
    if (!(await ask({ title: t("photos.backup.forget_title", "Forget “{name}”?", { name: d.name }), body: <p>{t("photos.backup.forget_body", "Its unfinished uploads stop and it is no longer listed. {count, plural, one {The # photo it backed up stays} other {The # photos it backed up stay}} in the library, and the same photos are never sent again. Turning backup on again on the phone brings it back.", { count: d.backed_up })}</p>, action: t("photos.backup.forget", "Forget"), danger: true, icon: <Trash size={22} /> }))) return;
    await api.del(`/api/backup/devices/${d.id}`).catch((e) => toast.error((e as Error).message));
    toast(t("photos.backup.forgotten", "{name} forgotten", { name: d.name }));
    load();
  };
  const saveName = async (d: BackupDevice) => {
    const n = name.trim();
    setRenaming(null);
    if (n && n !== d.name) await patch(d, { name: n }, t("photos.backup.renamed", "Renamed to {name}; new photos go to its new folder", { name: n }));
  };

  if (error) return <Empty bird="offline" title={error} />;
  if (!ov) return <div className="notif-wait" aria-busy />;
  return (
    <div>
      {ov.devices.length === 0 && (
        <Empty bird="no-phone" title={t("photos.backup.none_title", "No phone backs up here yet")}>
          <p>{t("photos.backup.none_hint", "In the OwnWing app on your iPhone, open Photos › Backup and turn on Back up this iPhone. Photos already on your server are recognised and not sent again.")}</p>
        </Empty>
      )}
      {ov.devices.map((d) => {
        const left = d.report?.pending ?? 0;
        const issues = d.report?.issues ?? 0;
        return (
          <section key={d.id} className="phone">
            <div className="phone-head">
              {renaming === d.id ? (
                <input className="field" autoFocus value={name} aria-label={t("photos.backup.device_name", "Device name")} onChange={(e) => setName(e.target.value)}
                  onKeyDown={(e) => { if (e.key === "Enter") saveName(d); if (e.key === "Escape") setRenaming(null); }} onBlur={() => saveName(d)} />
              ) : (
                <h2><bdi>{d.name}</bdi>{d.model && <small> <bdi>{d.model}</bdi></small>}</h2>
              )}
              <span className={`status${d.paused || issues > 0 ? "" : " ok"}`}>
                {d.paused ? t("photos.backup.pill_paused", "Paused") : issues > 0 ? t("photos.backup.pill_issues", "{count} to look at", { count: issues }) : left ? t("photos.backup.pill_working", "Working") : t("photos.backup.state_up_to_date", "Up to date")}
              </span>
            </div>
            <p className="phone-num figures">{t("photos.backup.backed_up_count", "{count} backed up", { count: num.format(d.backed_up) })}</p>
            {left > 0 && <div className="meter" aria-hidden><span style={{ width: `${(d.backed_up / (d.backed_up + left)) * 100}%` }} /></div>}
            <p>{backupState(d)}{d.report?.current && d.report.state === "uploading" ? ` · ${d.report.current}` : ""}{d.report_at ? ` · ${t("photos.backup.heard_from", "heard from {when}", { when: ago(d.report_at) })}` : ""}</p>
            <p className="phone-facts figures">
              <span>{bytes(d.bytes)}</span>
              <span>{t("photos.backup.last", "Last backup: {when}", { when: d.last_backup ? ago(d.last_backup) : t("photos.backup.never", "never") })}</span>
              {left ? <span>{t("photos.backup.to_go", "{count} to go · {size}", { count: num.format(left), size: bytes(d.report!.pending_bytes) })}</span> : null}
            </p>
            <p className="phone-facts">{withCode(ov.sorter_mode === "active" ? t("photos.backup.into_sorted", "Into {folder}, then filed by the sorter.", { folder: MARK }) : t("photos.backup.into_left", "Into {folder}, then left there while the sorter is not filing.", { folder: MARK }), d.folder)}</p>
            <div className="phone-actions">
              {d.paused
                ? <button type="button" className="btn primary" onClick={() => patch(d, { paused: false }, t("photos.backup.resumed", "{name} backs up again", { name: d.name }))}><Play size={18} weight="fill" /> {t("photos.backup.resume", "Resume")}</button>
                : <button type="button" className="btn" onClick={() => patch(d, { paused: true }, t("photos.backup.paused", "{name} paused", { name: d.name }))}>{t("photos.backup.pause", "Pause")}</button>}
              <button type="button" className="btn" onClick={() => { setName(d.name); setRenaming(d.id); }}><PencilSimple size={18} /> {t("photos.common.rename", "Rename")}</button>
              <button type="button" className="btn danger" onClick={() => forget(d)}><Trash size={18} /> {t("photos.backup.forget", "Forget")}</button>
            </div>
          </section>
        );
      })}
      <ul className="cells">
        <li>
          <div className="row wrap">
            <span className="text">
              <span className="strong">{t("photos.backup.space", "Space")}</span>
              <span className="sub">{ov.storage.quota ? t("photos.backup.space_note_quota", "Backup pauses by itself when the server gets close to full, or when this library''s backup space is used up.") : t("photos.backup.space_note", "Backup pauses by itself when the server gets close to full.")}</span>
            </span>
            <span className="value figures">{ov.storage.quota ? t("photos.backup.space_value_quota", "{used} backed up · {free} free · {quota} allowed", { used: bytes(ov.storage.used), free: bytes(ov.storage.free), quota: bytes(ov.storage.quota) }) : t("photos.backup.space_value", "{used} backed up · {free} free", { used: bytes(ov.storage.used), free: bytes(ov.storage.free) })}</span>
          </div>
        </li>
        {ov.devices.length > 0 && (
          <li>
            <div className="row">
              <span className="text">
                <span className="strong">{t("photos.backup.phone_space", "Space on the phone")}</span>
                <span className="sub">{t("photos.backup.phone_space_note", "Once photos are here, the phone can let them go: in the OwnWing app, Photos › Backup › Free up space deletes from the iPhone what this library holds, after checking each file with it. They stay here; the phone keeps them in Recently Deleted for 30 days.")}</span>
              </span>
            </div>
          </li>
        )}
      </ul>
    </div>
  );
}
