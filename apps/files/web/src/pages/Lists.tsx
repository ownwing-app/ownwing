// Recent, Starred, Trash and search: one list each, with the folder every item is in.
import { useEffect, useMemo } from "react";
import * as act from "../actions";
import { Files } from "../Files";
import { sortNodes } from "../format";
import { ShieldWarning, Star, Trash } from "../icons";
import { docTypeLabel, useAiStatus } from "../ai";
import { navigate, useLocation } from "../router";
import { PageHead } from "../shell";
import { useList } from "../store";
import { setTitle } from "../ui";
import { ListSkeleton, Tools } from "./FolderPage";
import { useSort } from "./sort";
import { t } from "../i18n";

export function Recent() {
  const l = useList("/api/recent");
  useEffect(() => void (document.title = t("files.title.page", "{page} · Files", { page: t("files.place.recent", "Recent") })), []);
  return (
    <div className="page">
      <PageHead title={t("files.place.recent", "Recent")} sub={t("files.recent.sub", "What you added, changed or opened lately.")} />
      {!l.items ? (
        <ListSkeleton />
      ) : (
        <Files items={l.items} mode="recent" empty={<Empty bird="owen" title={t("files.recent.empty.title", "Nothing yet")} text={t("files.recent.empty.text", "Files you add, change or open show up here.")} />} />
      )}
    </div>
  );
}

export function Starred() {
  const l = useList("/api/starred");
  const { sort, desc, setSort } = useSort();
  const items = useMemo(() => (l.items ? sortNodes(l.items, sort, desc) : null), [l.items, sort, desc]);
  useEffect(() => void (document.title = t("files.title.page", "{page} · Files", { page: t("files.place.starred", "Starred") })), []);
  return (
    <div className="page">
      <PageHead title={t("files.place.starred", "Starred")} sub={t("files.starred.sub", "Files and folders you keep close.")} tools={<Tools sort={sort} desc={desc} setSort={setSort} />} />
      {!items ? (
        <ListSkeleton />
      ) : (
        <Files items={items} mode="starred" empty={<Empty bird="owen" title={t("files.starred.empty.title", "No stars yet")} text={t("files.starred.empty.text", "Star a file or a folder (S) to find it here in one click.")} />} />
      )}
    </div>
  );
}

export function TrashPage({ days }: { days: number }) {
  const l = useList("/api/trash");
  useEffect(() => void (document.title = t("files.title.page", "{page} · Files", { page: t("files.place.trash", "Trash") })), []);
  return (
    <div className="page">
      <PageHead
        title={t("files.place.trash", "Trash")}
        sub={t("files.trash.sub", "{days, plural, one {Items are deleted for good # day after they were trashed. Restore puts them back where they were.} other {Items are deleted for good # days after they were trashed. Restore puts them back where they were.}}", { days })}
        tools={
          l.items && l.items.length > 0 ? (
            <button className="btn pill danger-soft" onClick={() => act.emptyTrash(l.items!.length)}>
              <Trash size={17} /> {t("files.empty_trash", "Empty trash")}
            </button>
          ) : undefined
        }
      />
      {!l.items ? (
        <ListSkeleton />
      ) : (
        <Files items={l.items} mode="trash" empty={<Empty bird="owen-cheer" title={t("files.trash.empty.title", "The trash is empty")} text={t("files.trash.empty.text", "What you delete waits here before it leaves your server.")} />} />
      )}
    </div>
  );
}

const types = (): [string, string][] => [
  ["folder", t("files.folders", "Folders")],
  ["doc", t("files.type.docs", "Documents")],
  ["sheet", t("files.type.sheets", "Spreadsheets")],
  ["slides", t("files.type.slides", "Presentations")],
  ["pdf", t("files.type.pdfs", "PDFs")],
  ["image", t("files.type.images", "Images")],
  ["video", t("files.type.videos", "Videos")],
  ["audio", t("files.kind.audio", "Audio")],
  ["archive", t("files.type.archives", "Archives")],
  ["code", t("files.kind.code", "Code")],
  ["text", t("files.kind.text", "Text")],
];
const whens = (): [string, string, number][] => [
  ["today", t("files.when.today", "Today"), 1],
  ["week", t("files.when.week", "Last 7 days"), 7],
  ["month", t("files.when.month", "Last 30 days"), 30],
  ["year", t("files.when.year", "Last 12 months"), 365],
];

export function Search() {
  const path = useLocation();
  const p = new URLSearchParams(path.split("?")[1] ?? "");
  const q = p.get("q") ?? "";
  const type = p.get("type") ?? "";
  const whenKey = p.get("when") ?? "";
  const starred = p.get("starred") === "1";
  const tag = p.get("tag") ?? "";
  const doctype = p.get("doctype") ?? "";
  const sensitive = p.get("sensitive") === "1";
  const tags = useList("/api/tags") as { items?: unknown[] };
  const [aiStatus] = useAiStatus();
  const url = (() => {
    const u = new URLSearchParams();
    if (q) u.set("q", q);
    if (type) u.set("type", type);
    const w = whens().find((x) => x[0] === whenKey);
    if (w) {
      const d = new Date();
      d.setHours(0, 0, 0, 0);
      d.setDate(d.getDate() - (w[2] - 1));
      u.set("after", String(d.getTime()));
    }
    if (starred) u.set("starred", "true");
    if (tag) u.set("tag", tag);
    if (doctype) u.set("doctype", doctype);
    if (sensitive) u.set("sensitive", "true");
    return q || type || w || starred || tag || doctype || sensitive ? `/api/search?${u}` : null;
  })();
  const l = useList(url);
  useEffect(() => {
    setTitle(t("files.title.page", "{page} · Files", { page: q || t("files.search", "Search") }));
  }, [q]);
  const set = (k: string, v: string | null) => {
    const n = new URLSearchParams(p);
    if (v === null || n.get(k) === v) n.delete(k);
    else n.set(k, v);
    navigate(`/search?${n}`, { replace: true });
  };
  return (
    <div className="page">
      <PageHead kicker={t("files.search", "Search")}
        title={q ? t("files.search.query", "“{query}”", { query: q }) : t("files.search.everything", "Everything")}
        sub={l.items ? (l.items.length >= 500 ? t("files.search.first_500", "The first 500 matches") : t("files.search.matches", "{count, plural, one {# match} other {# matches}}", { count: l.items.length })) : " "}
      >
        <div className="chips" role="group" aria-label={t("files.filters", "Filters")}>
          {types().map(([k, label]) => (
            <button key={k} className={`chip${type === k ? " on" : ""}`} onClick={() => set("type", k)} aria-pressed={type === k}>
              {label}
            </button>
          ))}
        </div>
        <div className="chips" role="group" aria-label={t("files.when", "When")}>
          {whens().map(([k, label]) => (
            <button key={k} className={`chip${whenKey === k ? " on" : ""}`} onClick={() => set("when", k)} aria-pressed={whenKey === k}>
              {label}
            </button>
          ))}
          <button className={`chip${starred ? " on" : ""}`} onClick={() => set("starred", "1")} aria-pressed={starred}>
            <Star size={14} weight={starred ? "fill" : "regular"} /> {t("files.starred", "Starred")}
          </button>
        </div>
        {aiStatus?.on && (aiStatus.types.length > 0 || aiStatus.sensitive > 0) && (
          <div className="chips" role="group" aria-label={t("files.ai.doc_types", "Document types")}>
            {aiStatus.types.map((x) => (
              <button key={x.type} className={`chip${doctype === x.type ? " on" : ""}`} onClick={() => set("doctype", x.type)} aria-pressed={doctype === x.type}>
                {docTypeLabel(x.type)}
              </button>
            ))}
            {aiStatus.sensitive > 0 && (
              <button className={`chip${sensitive ? " on" : ""}`} onClick={() => set("sensitive", "1")} aria-pressed={sensitive}>
                <ShieldWarning size={14} /> {t("files.ai.sensitive", "Sensitive")}
              </button>
            )}
          </div>
        )}
        {(tags.items?.length ?? 0) > 0 && (
          <div className="chips" role="group" aria-label={t("files.tags", "Tags")}>
            {(tags.items as { tag: string; count: number }[]).map((x) => (
              <button key={x.tag} className={`chip tag-chip${tag.toLocaleLowerCase() === x.tag.toLocaleLowerCase() ? " on" : ""}`} onClick={() => set("tag", x.tag)} aria-pressed={tag.toLocaleLowerCase() === x.tag.toLocaleLowerCase()}>
                # <bdi>{x.tag}</bdi>
              </button>
            ))}
          </div>
        )}
      </PageHead>
      {!l.items ? (
        <ListSkeleton />
      ) : (
        <Files
          items={l.items}
          mode="search"
          empty={<Empty bird="owen-think" title={t("files.search.none", "No matches")} text={q.length < 3 ? t("files.search.short", "Names are searched in any part; try a longer word.") : aiStatus?.ml && aiStatus.on ? t("files.search.other_words_meaning", "Names, the words inside documents and what they're about are searched. Try other words, or fewer filters.") : t("files.search.other_words", "Names and the words inside documents are searched. Try another word, or fewer filters.")} />}
        />
      )}
    </div>
  );
}

/** Nothing here: a bird, a line, a way on. Owen waits; Luna sleeps when search or sharing has nothing. */
export function Empty({ bird = "owen", title, text }: { bird?: "owen" | "owen-think" | "owen-cheer" | "owen-sleep" | "luna" | "bill"; title: string; text: string }) {
  return (
    <div className="empty">
      <div className="empty-art" aria-hidden>
        <img src={`/flock/${bird}.svg`} alt="" />
      </div>
      <strong>{title}</strong>
      <p>{text}</p>
    </div>
  );
}
