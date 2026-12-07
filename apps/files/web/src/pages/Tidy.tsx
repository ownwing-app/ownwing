// Tidy up (P4): files left at the top of My Drive or in Downloads, each with the folder it seems to
// belong in (accept or not now, one by one: Files never moves anything by itself), then where the
// space goes: copies, the largest files, old downloads and installers, the trash. Every item opens
// and has its usual menu (trash, move…).
import { useEffect, useRef, useState, type ReactNode } from "react";
import { toast } from "sonner";
import { ai, type DupGroup, type Node, type Suggestion, type Tips } from "../api";
import * as act from "../actions";
import { docTypeOne } from "../ai";
import { Files } from "../Files";
import { Glyph } from "../filelook";
import { bytes } from "../format";
import { ArrowRight, Broom, Check, Copy, Download, FolderAdd, HardDrive, Trash } from "../icons";
import { link } from "../router";
import { PageHead } from "../shell";
import { staleLists, useStoreVersion } from "../store";
import { setTitle } from "../ui";
import { t } from "../i18n";
import { ListSkeleton } from "./FolderPage";
import { Empty } from "./Lists";

export function TidyPage() {
  const v = useStoreVersion();
  const [sugg, setSugg] = useState<Suggestion[] | null>(null);
  const [tips, setTips] = useState<Tips | null>(null);
  const [dups, setDups] = useState<DupGroup[] | null>(null);
  useEffect(() => setTitle(t("files.title.page", "{page} · Files", { page: t("files.place.tidy", "Tidy up") })), []);
  // again when the drive changes (a trash from a row's menu), at most every 2 seconds
  const last = useRef(0);
  useEffect(() => {
    if (Date.now() - last.current < 2000) return;
    last.current = Date.now();
    let live = true;
    ai.suggestions().then((r) => live && setSugg(r.items), () => live && setSugg([]));
    ai.tips().then((r) => live && setTips(r), () => {});
    ai.duplicates().then((r) => live && setDups(r.groups), () => live && setDups([]));
    return () => {
      live = false;
    };
  }, [v]);
  const drop = (id: number) => setSugg((s) => s?.filter((x) => x.item.id !== id) ?? null);
  const accept = (s: Suggestion) => {
    drop(s.item.id);
    ai.accept(s).then(
      () => {
        toast(t("files.tidy.moved", "Moved “{name}” to {folder}", { name: s.item.name, folder: s.folder.path }));
        staleLists();
      },
      (e) => {
        toast.error((e as Error).message);
        setSugg((l) => (l ? [s, ...l] : [s]));
      },
    );
  };
  const later = (s: Suggestion) => {
    drop(s.item.id);
    ai.dismiss(s.item.id).catch((e) => toast.error((e as Error).message));
  };
  return (
    <div className="page tidy-page">
      <PageHead title={t("files.place.tidy", "Tidy up")} sub={t("files.tidy.sub", "Where your files could go, and where your space goes. Nothing moves until you say so.")} />

      <Section icon={<FolderAdd size={18} />} title={t("files.tidy.suggestions", "Put away")} sub={t("files.tidy.suggestions_sub", "Files at the top of My Drive and in Downloads, with the folder they seem to belong in.")}>
        {sugg === null ? (
          <ListSkeleton />
        ) : sugg.length === 0 ? (
          <p className="tidy-none">{t("files.tidy.suggestions_none", "Nothing to put away: every file has a place.")}</p>
        ) : (
          <ul className="sugg-list">
            {sugg.map((s) => (
              <li key={s.item.id} className="sugg panel">
                <button className="sugg-file" onClick={() => act.open(s.item, [s.item])}>
                  <Glyph node={s.item} size={36} />
                  <span className="sugg-text">
                    <strong>
                      <bdi>{s.item.name}</bdi>
                    </strong>
                    <span className="muted">
                      {s.item.doctype ? `${docTypeOne(s.item.doctype)} · ` : ""}
                      {s.why === "meaning" ? t("files.tidy.why_meaning", "Like the files in that folder") : t("files.tidy.why_type", "By its type")}
                    </span>
                  </span>
                </button>
                <span className="sugg-to">
                  <ArrowRight size={15} className="flip-rtl" />
                  <bdi>{s.folder.path}</bdi>
                  {s.folder.new && <span className="sugg-new">{t("files.tidy.new_folder", "new folder")}</span>}
                </span>
                <span className="sugg-actions">
                  <button className="btn pill" onClick={() => later(s)}>
                    {t("files.tidy.not_now", "Not now")}
                  </button>
                  <button className="btn pill primary" onClick={() => accept(s)}>
                    <Check size={16} /> {t("files.tidy.accept", "Move")}
                  </button>
                </span>
              </li>
            ))}
          </ul>
        )}
      </Section>

      <Section icon={<HardDrive size={18} />} title={t("files.tidy.space", "Where your space goes")}>
        {!tips ? (
          <ListSkeleton />
        ) : (
          <div className="tip-cards">
            <Tip icon={<Copy size={18} />} label={t("files.tidy.copies", "Copies")} value={bytes(tips.duplicates.wasted)} note={t("files.tidy.copies_note", "{count, plural, =0 {No exact copies} one {# file kept twice} other {# files kept more than once}}", { count: tips.duplicates.groups })} />
            <Tip icon={<Download size={18} />} label={t("files.tidy.old_downloads", "Old downloads")} value={bytes(tips.oldDownloads.bytes)} note={t("files.tidy.old_downloads_note", "{count, plural, =0 {None untouched for 3 months} one {# untouched for 3 months} other {# untouched for 3 months}}", { count: tips.oldDownloads.items.length })} />
            <Tip icon={<Broom size={18} />} label={t("files.tidy.installers", "Installers")} value={bytes(tips.installers.bytes)} note={t("files.tidy.installers_note", "{count, plural, =0 {No old installers or disk images} one {# installer or disk image} other {# installers and disk images}}", { count: tips.installers.items.length })} />
            <a className="tip panel pressable" href="/trash" onClick={(e) => link(e, "/trash")}>
              <span className="tip-icon">
                <Trash size={18} />
              </span>
              <span className="tip-label">{t("files.place.trash", "Trash")}</span>
              <strong className="tip-value figures">{bytes(tips.trash.bytes)}</strong>
              <span className="tip-note">{t("files.tidy.trash_note", "{count, plural, =0 {Empty} one {# item} other {# items}}", { count: tips.trash.items })}</span>
            </a>
          </div>
        )}
      </Section>

      {dups && dups.length > 0 && (
        <Section icon={<Copy size={18} />} title={t("files.tidy.duplicates", "Copies and look-alikes")} sub={t("files.tidy.duplicates_sub", "Keep one, trash the rest. Look-alikes are near copies: check before you trash.")}>
          {dups.map((g) => (
            <div key={g.items.map((n) => n.id).join("-")} className="dup-group">
              <h3 className="dup-head">
                {g.kind === "copies" ? t("files.tidy.exact", "Exact copies") : t("files.tidy.similar", "Look alike")}
                {g.wasted > 0 && <span className="muted"> · {t("files.tidy.wasted", "{size} to win back", { size: bytes(g.wasted) })}</span>}
              </h3>
              <Files items={g.items} mode="search" empty={null} />
            </div>
          ))}
        </Section>
      )}

      {tips && tips.largest.length > 0 && <ListSection title={t("files.tidy.largest", "Largest files")} items={tips.largest} />}
      {tips && tips.oldDownloads.items.length > 0 && <ListSection title={t("files.tidy.old_downloads", "Old downloads")} items={tips.oldDownloads.items} />}
      {tips && tips.installers.items.length > 0 && <ListSection title={t("files.tidy.installers", "Installers")} items={tips.installers.items} />}
      {tips && sugg?.length === 0 && dups?.length === 0 && tips.largest.length === 0 && (
        <Empty icon={<Broom size={30} />} title={t("files.tidy.all_clear", "All tidy")} text={t("files.tidy.all_clear_text", "No copies, no big forgotten files, nothing to put away.")} />
      )}
    </div>
  );
}

function Section({ icon, title, sub, children }: { icon: ReactNode; title: string; sub?: string; children: ReactNode }) {
  return (
    <section className="tidy-section">
      <h2 className="tidy-head">
        {icon} {title}
      </h2>
      {sub && <p className="tidy-sub">{sub}</p>}
      {children}
    </section>
  );
}

function ListSection({ title, items }: { title: string; items: Node[] }) {
  return (
    <section className="tidy-section">
      <h2 className="tidy-head">{title}</h2>
      <Files items={items} mode="search" empty={null} />
    </section>
  );
}

function Tip({ icon, label, value, note }: { icon: ReactNode; label: string; value: string; note: string }) {
  return (
    <div className="tip panel">
      <span className="tip-icon">{icon}</span>
      <span className="tip-label">{label}</span>
      <strong className="tip-value figures">{value}</strong>
      <span className="tip-note">{note}</span>
    </div>
  );
}
