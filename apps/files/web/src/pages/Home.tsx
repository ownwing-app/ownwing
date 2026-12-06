// Home: a greeting, the storage card in the accent, what you touched lately, your starred things.
import { useEffect } from "react";
import type { Me, Node } from "../api";
import * as act from "../actions";
import { Cover, Glyph } from "../filelook";
import { bytes, greeting, when } from "../format";
import { CaretRight, Clock, Folder, FolderAdd, HardDrive, Star, Upload, UploadFolder } from "../icons";
import { BlurText, useEnter } from "../motion";
import { link, navigate } from "../router";
import { pickFiles, pickFolder } from "../shell";
import { useList } from "../store";
import { t } from "../i18n";

export function Home({ me }: { me: Me }) {
  const recent = useList("/api/recent");
  const starred = useList("/api/starred");
  const ref = useEnter<HTMLDivElement>([!!recent.items, !!starred.items]);
  useEffect(() => void (document.title = t("files.title", "Files")), []);
  const first = me.person.name.split(" ")[0];
  const s = me.storage;
  const used = s ? s.used + s.trash : 0;
  const cap = s ? (s.quota ?? used + s.diskFree) : 1;
  const pct = Math.min(100, Math.max(1.5, (used / Math.max(1, cap)) * 100));
  const recentItems = recent.items?.slice(0, 8) ?? [];
  const starItems = starred.items?.slice(0, 6) ?? [];
  return (
    <div className="page home" ref={ref}>
      <header className="hello">
        <BlurText as="h1" className="hello-title" text={t("files.home.hello", "{greeting}, {name}", { greeting: greeting(), name: first })} />
        <p className="page-sub">{t("files.home.tagline", "Your files, on your own server.")}</p>
      </header>

      <div className="home-grid">
        <a className="accent-card panel-hover" href="/settings" onClick={(e) => link(e, "/settings")} data-enter>
          <span className="accent-kicker">
            <HardDrive size={18} /> {t("files.storage", "Storage")}
          </span>
          <span className="accent-figure figures">{bytes(used)}</span>
          <span className="accent-sub">
            {s?.quota
              ? t("files.home.of_quota", "of {quota} in your drive", { quota: bytes(s.quota) })
              : t("files.home.free_on_server", "in your drive · {free} free on the server", { free: bytes(s?.diskFree ?? 0) })}
          </span>
          <span className="accent-bar" aria-hidden>
            <span style={{ width: `${pct}%` }} />
          </span>
          {s && s.trash > 0 && <span className="accent-note">{t("files.home.in_trash", "{size} of it in the trash", { size: bytes(s.trash) })}</span>}
        </a>

        <div className="quick panel" data-enter>
          <button className="quick-btn" onClick={pickFiles}>
            <span className="quick-icon">
              <Upload size={20} />
            </span>
            {t("files.action.upload_files", "Upload files")}
          </button>
          <button className="quick-btn" onClick={pickFolder}>
            <span className="quick-icon">
              <UploadFolder size={20} />
            </span>
            {t("files.action.upload_folder", "Upload a folder")}
          </button>
          <button className="quick-btn" onClick={() => act.newFolder(1)}>
            <span className="quick-icon">
              <FolderAdd size={20} />
            </span>
            {t("files.action.new_folder", "New folder")}
          </button>
          <button className="quick-btn" onClick={() => navigate("/drive")}>
            <span className="quick-icon dark">
              <Folder size={20} weight="fill" />
            </span>
            {t("files.home.open_drive", "Open My Drive")}
          </button>
        </div>
      </div>

      <section className="home-section">
        <SectionHead icon={<Clock size={18} />} title={t("files.place.recent", "Recent")} to="/recent" />
        {recent.items && !recentItems.length && <p className="muted">{t("files.home.recent_empty", "Files you add or open show up here.")}</p>}
        <div className="cards">
          {recentItems.map((n) => (
            <Card key={n.id} n={n} list={recentItems} />
          ))}
        </div>
      </section>

      {starItems.length > 0 && (
        <section className="home-section">
          <SectionHead icon={<Star size={18} />} title={t("files.place.starred", "Starred")} to="/starred" />
          <div className="rows panel" data-enter>
            {starItems.map((n) => (
              <button key={n.id} className="mini-row" onClick={() => act.open(n, starItems)}>
                <Glyph node={n} size={34} />
                <span className="mini-name">
                  <bdi>{n.name}</bdi>
                </span>
                <span className="muted mini-where">{n.folderName}</span>
                <CaretRight size={16} className="muted" />
              </button>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

function SectionHead({ icon, title, to }: { icon: React.ReactNode; title: string; to: string }) {
  return (
    <div className="section-head">
      <h2>
        {icon} {title}
      </h2>
      <a href={to} className="see-all" onClick={(e) => link(e, to)}>
        {t("files.see_all", "See all")} <CaretRight size={14} />
      </a>
    </div>
  );
}

function Card({ n, list }: { n: Node; list: Node[] }) {
  return (
    <button className="home-card panel-hover" onClick={() => act.open(n, list)} data-enter>
      <Cover node={n} />
      <span className="card-label">
        <span className="card-name">
          <bdi>{n.name}</bdi>
        </span>
        <span className="card-meta">
          {n.folderName ?? ""} · {when(Math.max(n.mtime, n.opened_at ?? 0))}
        </span>
      </span>
    </button>
  );
}
