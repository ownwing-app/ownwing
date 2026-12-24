// Similar photos: moments shot more than once (bursts, retakes). Photos ringed the best shot of each
// (a favourite always wins, then the sharpest and best exposed); tap another to keep it instead,
// then move the rest to the trash, one group at a time or all at once. Nothing leaves without the
// trash's own confirmation and undo.
import { useEffect, useMemo, useRef, useState } from "react";
import { Check, Heart, Trash } from "../icons";
import { thumbUrl } from "../api";
import { useCached } from "../cache";
import { useActions } from "../actions";
import { num, shortDate } from "../format";
import { link } from "../router";
import { t } from "../i18n";
import { Empty, PageHead } from "../shell";
import { CardsSkeleton } from "../skeleton";

interface Photo { id: number; key: string; w: number; h: number; sharp: number; favorite: boolean }
interface Group { taken: number; photos: Photo[] }

const KEPT_KEY = "photos-similar-kept"; // groups the owner chose to keep whole (by first photo id)
const readKept = (): Set<number> => {
  try {
    return new Set(JSON.parse(localStorage.getItem(KEPT_KEY) ?? "[]"));
  } catch {
    return new Set();
  }
};

export function SimilarPage() {
  const [data] = useCached<{ groups: Group[]; extra: number }>("/api/similar");
  const [keepAll, setKeepAll] = useState<Set<number>>(readKept);
  // the photo kept in each group, when the owner picked another than Photos'
  const [pick, setPick] = useState<Record<number, number>>({});
  const [shown, setShown] = useState(30);
  const actions = useActions();
  const more = useRef<HTMLDivElement>(null);

  const groups = useMemo(() => (data?.groups ?? []).filter((g) => !keepAll.has(g.photos[0].id)), [data, keepAll]);
  const keepOf = (g: Group) => pick[g.photos[0].id] ?? g.photos[0].id;
  const extraIds = (g: Group) => g.photos.map((p) => p.id).filter((id) => id !== keepOf(g));
  const totalExtra = groups.reduce((n, g) => n + g.photos.length - 1, 0);

  useEffect(() => {
    const el = more.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => e.isIntersecting && setShown((n) => n + 30), { rootMargin: "800px" });
    io.observe(el);
    return () => io.disconnect();
  }, [groups.length]);

  const keepWhole = (g: Group) => {
    const next = new Set(keepAll).add(g.photos[0].id);
    setKeepAll(next);
    try {
      localStorage.setItem(KEPT_KEY, JSON.stringify([...next]));
    } catch {
      /* private mode */
    }
  };
  const trashAll = () => actions.trash(groups.flatMap(extraIds));

  return (
    <>
      <PageHead
        title={t("photos.similar.title", "Similar photos")}
        note={data ? (groups.length
          ? <span className="figures">{t("photos.similar.note", "{count, plural, one {# moment shot more than once.} other {# moments shot more than once.}} Photos ringed the best of each: a favourite first, then the sharpest. Tap another photo to keep it instead.", { count: groups.length })}</span>
          : undefined) : undefined}
      >
        {groups.length > 0 && (
          <button className="btn primary" onClick={trashAll}><Trash size={18} /> {t("photos.similar.trash_all", "Keep the best, trash {count}", { count: num.format(totalExtra) })}</button>
        )}
      </PageHead>
      {!data && <CardsSkeleton count={4} />}
      {data && !groups.length && <Empty bird="no-duplicates" title={t("photos.similar.done", "No near-duplicates left")}><p>{t("photos.similar.done_hint", "Bursts and retakes show up here as you take them.")}</p></Empty>}
      <div>
        {groups.slice(0, shown).map((g) => <SimilarGroup key={g.photos[0].id} g={g} keep={keepOf(g)} onPick={(id) => setPick((p) => ({ ...p, [g.photos[0].id]: id }))}
          onTrash={() => actions.trash(extraIds(g))} onKeepAll={() => keepWhole(g)} />)}
      </div>
      {shown < groups.length && <div ref={more} className="sim-more" aria-hidden />}
    </>
  );
}

function SimilarGroup({ g, keep, onPick, onTrash, onKeepAll }: { g: Group; keep: number; onPick(id: number): void; onTrash(): void; onKeepAll(): void }) {
  const [open, setOpen] = useState(false);
  const MAX = 12;
  const list = open ? g.photos : g.photos.slice(0, MAX);
  return (
    <section className="sim-group">
      <header className="sim-head">
        <span className="sim-when">{shortDate(g.taken)}</span>
        <span className="sim-count figures">{t("photos.similar.shots", "{count, plural, one {# shot} other {# shots}}", { count: g.photos.length })}</span>
        <span className="sim-actions">
          <button className="btn" onClick={onKeepAll}>{t("photos.similar.keep_all", "Keep all")}</button>
          <button className="btn danger" onClick={onTrash}><Trash size={16} /> {t("photos.similar.trash_group", "Trash {count}", { count: num.format(g.photos.length - 1) })}</button>
        </span>
      </header>
      <div className="sim-row">
        {list.map((p) => {
          const kept = p.id === keep;
          return (
            <button key={p.id} type="button" className={`sim-photo${kept ? " kept" : ""}`} onClick={() => onPick(p.id)}
              style={{ aspectRatio: `${p.w || 3} / ${p.h || 4}` }} aria-pressed={kept} aria-label={kept ? t("photos.similar.kept", "Kept") : t("photos.similar.keep_instead", "Keep this one instead")}
              title={kept ? t("photos.similar.kept", "Kept") : t("photos.similar.keep_instead", "Keep this one instead")}>
              <img src={thumbUrl(p.key, "m")} alt="" loading="lazy" decoding="async" />
              {kept && <span className="sim-keep"><Check size={13} weight="bold" /> {t("photos.similar.keep", "Keep")}</span>}
              {p.favorite && <span className="sim-fav"><Heart size={13} weight="fill" /></span>}
            </button>
          );
        })}
        {!open && g.photos.length > MAX && (
          <button type="button" className="sim-photo sim-rest" onClick={() => setOpen(true)}>+{num.format(g.photos.length - MAX)}</button>
        )}
      </div>
      <a className="sim-open" href={`/like/${keep}`} onClick={(e) => link(e, `/like/${keep}`)}>{t("photos.similar.larger", "See them larger")}</a>
    </section>
  );
}
