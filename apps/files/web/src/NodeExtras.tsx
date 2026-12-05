// The details pane's P3 sections: Tags (add, remove), Versions (download, restore, keep forever,
// delete) and Comments (write, delete your own). Each speaks to the server directly; the pane
// reloads when the drive changes.
import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { ai, api, ApiError, download, type AiNode, type Comment, type Node, type SnapshotDay, type SnapshotItem, type Version } from "./api";
import { docTypeOne, openById, sensitiveLabel, useAiStatus } from "./ai";
import { Glyph } from "./filelook";
import { bytes, dayName, longDate, when } from "./format";
import { Download, Restore, ShieldWarning, Sparkle, Star, Trash, X } from "./icons";
import { patchNode, staleLists } from "./store";
import { t } from "./i18n";

export function NodeExtras({ node, version }: { node: Node; version: number }) {
  return (
    <>
      {!node.folder && !node.trashed_at && <AiSection key={node.id} node={node} />}
      {!node.trashed_at && <Tags node={node} />}
      {!node.folder && <Versions node={node} version={version} />}
      {node.folder && !node.trashed_at && !node.readonly && !node.vault && <EarlierDays key={node.id} node={node} version={version} />}
      <Comments node={node} version={version} />
    </>
  );
}

function Tags({ node }: { node: Node }) {
  const [draft, setDraft] = useState("");
  const tags = node.tags ?? [];
  const save = (next: string[]) =>
    api.putJson<{ node: Node }>(`/api/nodes/${node.id}/tags`, { tags: next }).then(
      (r) => {
        patchNode(node.id, { tags: r.node.tags ?? [] });
        staleLists();
      },
      (e) => toast.error((e as Error).message),
    );
  const add = () => {
    const tg = draft.trim();
    if (!tg) return;
    setDraft("");
    if (tags.some((x) => x.toLocaleLowerCase() === tg.toLocaleLowerCase())) return;
    void save([...tags, tg]);
  };
  return (
    <section className="extra">
      <h3>{t("files.tags", "Tags")}</h3>
      <div className="tag-row">
        {tags.map((tg) => (
          <span key={tg} className="tag">
            <bdi>{tg}</bdi>
            {!node.readonly && (
              <button className="tag-x" onClick={() => void save(tags.filter((x) => x !== tg))} aria-label={t("files.tags.remove", "Remove the tag {tag}", { tag: tg })}>
                <X size={12} weight="bold" />
              </button>
            )}
          </span>
        ))}
        {!node.readonly && (
          <input
            className="tag-input"
            value={draft}
            maxLength={40}
            placeholder={tags.length ? t("files.tags.add_more", "Add a tag") : t("files.tags.add_first", "Add a tag, then Enter")}
            aria-label={t("files.tags.add", "Add a tag")}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === ",") {
                e.preventDefault();
                add();
              }
            }}
            onBlur={add}
          />
        )}
      </div>
    </section>
  );
}

function Versions({ node, version }: { node: Node; version: number }) {
  const [items, setItems] = useState<Version[] | null>(null);
  const [days, setDays] = useState(30);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let live = true;
    api.get<{ items: Version[]; keepDays: number }>(`/api/nodes/${node.id}/versions`).then(
      (r) => live && (setItems(r.items), setDays(r.keepDays)),
      () => live && setItems([]),
    );
    return () => {
      live = false;
    };
  }, [node.id, node.ver, version, again]);
  const reload = () => setAgain((n) => n + 1);
  const restore = (v: Version) =>
    api.post<{ node: Node }>(`/api/nodes/${node.id}/versions/${v.id}/restore`).then(
      (r) => {
        patchNode(node.id, r.node);
        toast(t("files.versions.restored", "The version from {date} is back. What was there is kept as a version.", { date: longDate(v.mtime) }));
        reload();
      },
      (e) => toast.error((e as Error).message),
    );
  const keep = (v: Version) =>
    api.patch(`/api/nodes/${node.id}/versions/${v.id}`, { keep: !v.keep }).then(reload, (e) => toast.error((e as Error).message));
  const remove = (v: Version) =>
    api.del(`/api/nodes/${node.id}/versions/${v.id}`).then(reload, (e) => toast.error((e as Error).message));
  return (
    <section className="extra">
      <h3>{t("files.versions", "Versions")}</h3>
      {items === null ? (
        <div className="extra-skel" />
      ) : items.length === 0 ? (
        <p className="extra-note">{t("files.versions.none", "No earlier versions. When you replace this file or edit it here, what it had is kept for {days, plural, one {# day} other {# days}}.", { days })}</p>
      ) : (
        <ul className="version-list">
          {items.map((v) => (
            <li key={v.id} className="version">
              <div className="version-what">
                <strong>{longDate(v.mtime)}</strong>
                <span>
                  {bytes(v.size)} · {v.keep ? t("files.versions.kept", "Kept forever") : t("files.versions.replaced", "Replaced {when}", { when: when(v.created) })}
                </span>
                {v.via && <span>{t("files.versions.via", "Through {tool}", { tool: v.via })}</span>}
              </div>
              <div className="version-tools">
                <button className="icon-btn small" onClick={() => download(`/api/nodes/${node.id}/versions/${v.id}/file`)} aria-label={t("files.versions.download", "Download this version")} title={t("files.download", "Download")}>
                  <Download size={16} />
                </button>
                {!node.readonly && (
                  <>
                    <button className="icon-btn small" onClick={() => void keep(v)} aria-pressed={v.keep} aria-label={v.keep ? t("files.versions.unkeep", "Don't keep forever") : t("files.versions.keep", "Keep forever")} title={v.keep ? t("files.versions.unkeep", "Don't keep forever") : t("files.versions.keep", "Keep forever")}>
                      <Star size={16} weight={v.keep ? "fill" : "regular"} className={v.keep ? "star-on" : undefined} />
                    </button>
                    <button className="icon-btn small" onClick={() => void restore(v)} aria-label={t("files.versions.restore", "Restore this version")} title={t("files.versions.restore", "Restore this version")}>
                      <Restore size={16} />
                    </button>
                    <button className="icon-btn small danger" onClick={() => void remove(v)} aria-label={t("files.versions.delete", "Delete this version")} title={t("files.versions.delete", "Delete this version")}>
                      <Trash size={16} />
                    </button>
                  </>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** Earlier days of a folder, when the server shows the filesystem's snapshots to Files (otherwise nothing). */
function EarlierDays({ node, version }: { node: Node; version: number }) {
  const [days, setDays] = useState<SnapshotDay[]>([]);
  const [open, setOpen] = useState<SnapshotDay | null>(null);
  useEffect(() => {
    let live = true;
    api.get<{ enabled: boolean; days: SnapshotDay[] }>(`/api/nodes/${node.id}/snapshots`).then(
      (r) => live && setDays(r.enabled ? r.days : []),
      () => live && setDays([]),
    );
    return () => {
      live = false;
    };
  }, [node.id, version]);
  const close = useCallback(() => setOpen(null), []);
  if (days.length === 0) return null;
  return (
    <section className="extra">
      <h3>{t("files.snapshots", "Earlier days")}</h3>
      {open ? (
        <DayView node={node} day={open} onDone={close} />
      ) : (
        <>
          <p className="extra-note">{t("files.snapshots.note", "See this folder as it was on an earlier day and bring back what is missing or changed. Nothing is deleted, and a file that changed is kept as a version.")}</p>
          <ul className="day-list">
            {days.map((d) => (
              <li key={d.snapshot}>
                <button className="day" onClick={() => setOpen(d)}>
                  <strong>{dayName(d.day)}</strong>
                  <span>{t("files.count.items", "{count, plural, one {# item} other {# items}}", { count: d.items })}</span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

function DayView({ node, day, onDone }: { node: Node; day: SnapshotDay; onDone: () => void }) {
  const [items, setItems] = useState<SnapshotItem[] | null>(null);
  const [off, setOff] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    api.get<{ items: SnapshotItem[] }>(`/api/nodes/${node.id}/snapshots/${encodeURIComponent(day.snapshot)}`).then(
      (r) => live && setItems(r.items),
      (e) => {
        toast.error((e as Error).message);
        onDone();
      },
    );
    return () => {
      live = false;
    };
  }, [node.id, day.snapshot, onDone]);
  const differs = (items ?? []).filter((i) => i.state !== "same");
  const picked = differs.filter((i) => !off.has(i.name));
  const restore = () => {
    setBusy(true);
    api.post<{ restored: number; replaced: number; skipped: number }>(`/api/nodes/${node.id}/snapshots/${encodeURIComponent(day.snapshot)}/restore`, { names: picked.map((i) => i.name) }).then(
      (r) => {
        toast(t("files.snapshots.done", "{count, plural, one {# item is} other {# items are}} back from {day}.", { count: r.restored + r.replaced, day: dayName(day.day) }));
        staleLists();
        onDone();
      },
      (e) => {
        setBusy(false);
        toast.error((e as Error).message);
      },
    );
  };
  return (
    <div className="day-view">
      <div className="day-head">
        <strong>{dayName(day.day)}</strong>
        <button className="btn pill small" onClick={onDone}>
          {t("files.snapshots.back", "Back")}
        </button>
      </div>
      {items === null ? (
        <div className="extra-skel" />
      ) : differs.length === 0 ? (
        <p className="extra-note">{t("files.snapshots.same", "This folder already has everything it had that day.")}</p>
      ) : (
        <>
          <ul className="version-list">
            {differs.map((i) => (
              <li key={i.name} className="version">
                <label className="day-pick">
                  <input type="checkbox" checked={!off.has(i.name)} onChange={(e) => setOff((s) => { const n = new Set(s); if (e.target.checked) n.delete(i.name); else n.add(i.name); return n; })} />
                  <span className="version-what">
                    <strong><bdi>{i.name}</bdi></strong>
                    <span>{i.state === "missing" ? t("files.snapshots.missing", "Not here now") : t("files.snapshots.changed", "Changed since")}{i.folder ? "" : ` · ${bytes(i.size)}`}</span>
                  </span>
                </label>
              </li>
            ))}
          </ul>
          <button className="btn pill primary small day-go" onClick={restore} disabled={busy || picked.length === 0}>
            {t("files.snapshots.restore", "{count, plural, one {Bring back # item} other {Bring back # items}}", { count: picked.length })}
          </button>
        </>
      )}
    </div>
  );
}

function Comments({ node, version }: { node: Node; version: number }) {
  const [items, setItems] = useState<Comment[] | null>(null);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let live = true;
    api.get<{ items: Comment[] }>(`/api/nodes/${node.id}/comments`).then(
      (r) => live && setItems(r.items),
      () => live && setItems([]),
    );
    return () => {
      live = false;
    };
  }, [node.id, version, again]);
  const send = () => {
    const body = draft.trim();
    if (!body || busy) return;
    setBusy(true);
    api.post<{ comment: Comment }>(`/api/nodes/${node.id}/comments`, { body }).then(
      () => {
        setBusy(false);
        setDraft("");
        setAgain((n) => n + 1);
      },
      (e) => {
        setBusy(false);
        toast.error((e as Error).message);
      },
    );
  };
  const remove = (c: Comment) => api.del(`/api/nodes/${node.id}/comments/${c.id}`).then(() => setAgain((n) => n + 1), (e) => toast.error((e as Error).message));
  return (
    <section className="extra">
      <h3>{t("files.comments", "Comments")}</h3>
      {items === null ? (
        <div className="extra-skel" />
      ) : (
        <ul className="comment-list">
          {items.map((c) => (
            <li key={c.id} className="comment">
              <div className="comment-head">
                <strong>{c.author.name}</strong>
                <span title={longDate(c.created)}>{when(c.created)}</span>
                {c.mine && (
                  <button className="icon-btn small" onClick={() => void remove(c)} aria-label={t("files.comments.delete", "Delete your comment")} title={t("files.comments.delete", "Delete your comment")}>
                    <Trash size={14} />
                  </button>
                )}
              </div>
              <p>{c.body}</p>
            </li>
          ))}
        </ul>
      )}
      <div className="comment-new">
        <textarea
          value={draft}
          maxLength={4000}
          rows={2}
          placeholder={t("files.comments.placeholder", "Add a comment")}
          aria-label={t("files.comments.placeholder", "Add a comment")}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
              e.preventDefault();
              send();
            }
          }}
        />
        <button className="btn pill primary small" onClick={send} disabled={!draft.trim() || busy}>
          {t("files.comments.send", "Comment")}
        </button>
      </div>
    </section>
  );
}

/** What Files' AI knows of a file (P4): its type, the guard's flags, text read by OCR, a summary
 *  (GPU only) and the files like it. */
function AiSection({ node }: { node: Node }) {
  const [status] = useAiStatus();
  const [info, setInfo] = useState<AiNode | null>(null);
  const [similar, setSimilar] = useState<Node[] | null>(null);
  const [summary, setSummary] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let live = true;
    ai.node(node.id).then(
      (r) => live && (setInfo(r), setSummary(r.summary ?? null)),
      () => live && setInfo(null),
    );
    ai.similar(node.id).then(
      (r) => live && setSimilar(r.items),
      () => live && setSimilar([]),
    );
    return () => {
      live = false;
    };
  }, [node.id, node.ver]);
  if (!status?.on || !info || info.vault) return null;
  const summarise = () => {
    setBusy(true);
    ai.summary(node.id)
      .then(
        (r) => setSummary(r.summary),
        (e) => toast.error(e instanceof ApiError && e.status === 409 ? t("files.ai.needs_gpu_short", "Summaries need a GPU on the server.") : (e as Error).message),
      )
      .finally(() => setBusy(false));
  };
  const empty = !info.doctype && !info.sensitive.length && !info.ocr && !summary && !similar?.length;
  return (
    <section className="extra ai-extra">
      <h3>
        <Sparkle size={15} /> {t("files.ai.section", "Smart")}
      </h3>
      {info.doctype && (
        <p className="ai-line">
          <span className="muted">{t("files.ai.type", "Type")}</span> <strong>{docTypeOne(info.doctype)}</strong>
        </p>
      )}
      {info.sensitive.length > 0 && (
        <div className="ai-warn" role="note">
          <ShieldWarning size={17} />
          <span>
            <strong>{t("files.ai.looks_sensitive", "Looks sensitive")}</strong>
            <span>{info.sensitive.map(sensitiveLabel).join(" · ")}</span>
            <span className="muted">{t("files.ai.sensitive_note", "Checked on your server only. It's never given to the language model; think twice before sharing it.")}</span>
          </span>
        </div>
      )}
      {info.ocr && <p className="ai-line muted">{t("files.ai.ocr", "Text found by OCR: search finds its words.")}</p>}
      {summary ? (
        <p className="ai-summary">{summary}</p>
      ) : status.gpu ? (
        info.sensitive.length === 0 && (
          <button className="btn pill" onClick={summarise} disabled={busy}>
            <Sparkle size={15} /> {busy ? t("files.ai.summarising", "Summarising…") : t("files.ai.summarise", "Summarise")}
          </button>
        )
      ) : (
        <p className="extra-note">{t("files.ai.summary_needs_gpu", "Summaries need a GPU on the server.")}</p>
      )}
      {similar && similar.length > 0 && (
        <>
          <h4 className="ai-sub">{t("files.ai.similar", "Similar files")}</h4>
          <ul className="ai-similar">
            {similar.slice(0, 6).map((n) => (
              <li key={n.id}>
                <button className="ai-sim pressable" onClick={() => openById(n.id)}>
                  <Glyph node={n} size={26} />
                  <span>
                    <bdi>{n.name}</bdi>
                    <span className="muted">{n.copy ? t("files.ai.exact_copy", "Exact copy") : n.folderName ? <bdi>{n.folderName}</bdi> : null}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      {empty && !info.indexed && <p className="extra-note">{t("files.ai.not_yet", "Not read yet: the server is still going through your files.")}</p>}
    </section>
  );
}
