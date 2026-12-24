// People: faces found on the iGPU, grouped automatically; the owner names, merges and hides them.
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Check, EyeSlash, Eye, UsersThree, Paw, X } from "../icons";
import { api, type Person } from "../api";
import { changed } from "../actions";
import { PhotoList } from "./PhotoList";
import { link, navigate } from "../router";
import { num } from "../format";
import { t } from "../i18n";
import { Empty, PageHead } from "../shell";
import { PeopleSkeleton } from "../skeleton";
import { ask } from "../confirm";
import { useCached } from "../cache";

export function PeoplePage() {
  const [people] = useCached<Person[]>("/api/people");
  const [showHidden, setShowHidden] = useState(false);
  const [merging, setMerging] = useState<Set<number> | null>(null);
  const list = (people ?? []).filter((p) => showHidden || !p.hidden);
  const named = list.filter((p) => p.name);
  const unnamed = list.filter((p) => !p.name);

  const merge = async () => {
    if (!merging || merging.size < 2 || !people) return;
    const ids = [...merging];
    const ok = await ask({
      title: t("photos.people.merge_title", "Merge {count} people into one?", { count: ids.length }),
      body: <p>{t("photos.people.merge_body", "Their faces become one person, keeping the name of the one with a name and the most photos. Searches and their pages follow the merged person.")}</p>,
      action: t("photos.people.merge", "Merge"),
    });
    if (!ok) return;
    // keep the named one with the most photos
    const into = [...ids].sort((a, b) => {
      const pa = people.find((p) => p.id === a)!, pb = people.find((p) => p.id === b)!;
      return Number(!!pb.name) - Number(!!pa.name) || pb.count - pa.count;
    })[0];
    await api.post("/api/people/merge", { ids, into });
    setMerging(null);
    changed();
    toast(t("photos.people.merged", "Merged into one person"));
  };

  const card = (p: Person) => {
    const sel = merging?.has(p.id);
    return (
      <a key={p.id} className={`person${sel ? " selected" : ""}${p.hidden ? " is-hidden" : ""}`} href={`/people/${p.id}`}
        onClick={(e) => {
          if (merging) {
            e.preventDefault();
            const n = new Set(merging);
            if (n.has(p.id)) n.delete(p.id);
            else n.add(p.id);
            setMerging(n);
          } else link(e, `/people/${p.id}`);
        }}>
        <span className="person-face">{p.face && <img src={`/api/face/${p.face}`} alt="" loading="lazy" />}{sel && <Check size={22} weight="bold" className="person-check" />}</span>
        <span className="person-name" dir="auto">{p.name ?? t("photos.people.add_name", "Add a name")}</span>
        <span className="person-count">{num.format(p.count)}</span>
      </a>
    );
  };

  return (
    <>
      <PageHead title={t("photos.people.title", "People")} note={t("photos.people.intro", "Faces are found on your server (nothing leaves it) and grouped automatically. Name someone to search for them; merge the same person found twice.")}>
          {merging ? (
            <>
              <button className="btn" onClick={() => setMerging(null)}>{t("photos.common.cancel", "Cancel")}</button>
              <button className="btn primary" disabled={merging.size < 2} onClick={merge}>{merging.size ? t("photos.people.merge_n", "Merge {count}", { count: merging.size }) : t("photos.people.merge", "Merge")}</button>
            </>
          ) : (
            <>
              <button className="btn" onClick={() => setShowHidden((v) => !v)}>{showHidden ? <Eye size={18} /> : <EyeSlash size={18} />} {showHidden ? t("photos.people.hide_hidden", "Hide hidden") : t("photos.people.show_hidden", "Show hidden")}</button>
              <button className="btn" onClick={() => setMerging(new Set())}><UsersThree size={18} /> {t("photos.people.merge", "Merge")}</button>
              <a className="btn" href="/pets" onClick={(e) => link(e, "/pets")}><Paw size={18} /> {t("photos.people.pets", "Pets")}</a>
            </>
          )}
      </PageHead>
      {!people && <PeopleSkeleton />}
      {!merging && <SamePerson />}
      {people && people.length === 0 && <Empty bird="no-faces" title={t("photos.people.none", "No people yet")}><p>{t("photos.people.empty_hint", "Faces appear here as photos are scanned.")}</p></Empty>}
      {named.length > 0 && <div className="people">{named.map(card)}</div>}
      {unnamed.length > 0 && (
        <>
          <h2 className="people-h">{t("photos.people.not_named", "Not named yet")}</h2>
          <div className="people">{unnamed.map(card)}</div>
        </>
      )}
    </>
  );
}

interface Brief { id: number; name: string | null; face: number; count: number }

/** "Same person?": two people Photos found close but not close enough to merge by itself. */
function SamePerson() {
  const [data, reload] = useCached<{ pairs: { a: Brief; b: Brief; sim: number }[] }>("/api/people/suggestions");
  const [gone, setGone] = useState<Set<string>>(new Set());
  const pairs = (data?.pairs ?? []).filter((p) => !gone.has(`${p.a.id}-${p.b.id}`));
  if (!pairs.length) return null;
  const done = (a: number, b: number) => setGone((g) => new Set(g).add(`${a}-${b}`));
  const merge = async (a: Brief, b: Brief) => {
    // the named one keeps the faces; between two unnamed, the one with more photos
    const into = (Number(!!b.name) - Number(!!a.name) || b.count - a.count) > 0 ? b.id : a.id;
    done(a.id, b.id);
    await api.post("/api/people/merge", { ids: [a.id, b.id], into });
    changed();
    reload();
    toast(t("photos.people.merged", "Merged into one person"));
  };
  const notSame = async (a: Brief, b: Brief) => {
    done(a.id, b.id);
    await api.post("/api/people/not-same", { a: a.id, b: b.id });
  };
  const who = (p: Brief) => (
    <a className="same-who" href={`/people/${p.id}`} onClick={(e) => link(e, `/people/${p.id}`)}>
      <img src={`/api/face/${p.face}`} alt="" loading="lazy" />
      <span dir="auto">{p.name ?? t("photos.people.no_name", "No name")}</span>
      <small className="figures">{num.format(p.count)}</small>
    </a>
  );
  return (
    <section className="same-person">
      <h2 className="people-h">{t("photos.people.same_title", "Same person?")}</h2>
      <div className="same-row">
        {pairs.map(({ a, b }) => (
          <div key={`${a.id}-${b.id}`} className="same-card">
            <div className="same-pair">{who(a)}{who(b)}</div>
            <div className="same-actions">
              <button className="btn" onClick={() => notSame(a, b)}><X size={16} /> {t("photos.people.not_same", "Not the same")}</button>
              <button className="btn primary" onClick={() => merge(a, b)}><Check size={16} weight="bold" /> {t("photos.people.same", "Same person")}</button>
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}

/** Faces nobody has been given yet that come close to this person: confirm or dismiss each. */
function MaybeFaces({ id, name }: { id: number; name: string | null }) {
  const [data, reload] = useCached<{ faces: { face: number; asset: number; sim: number }[] }>(`/api/people/${id}/maybe`);
  const [gone, setGone] = useState<Set<number>>(new Set());
  const faces = (data?.faces ?? []).filter((f) => !gone.has(f.face));
  if (!faces.length) return null;
  const answer = async (face: number, yes: boolean) => {
    setGone((g) => new Set(g).add(face));
    if (yes) await api.post(`/api/faces/${face}/assign`, { person_id: id });
    else await api.post(`/api/faces/${face}/not`, { person_id: id });
    if (yes) changed();
  };
  const all = async () => {
    const list = faces.map((f) => f.face);
    setGone((g) => new Set([...g, ...list]));
    for (const f of list) await api.post(`/api/faces/${f}/assign`, { person_id: id });
    changed();
    reload();
    toast(name
      ? t("photos.people.added_named", "{count, plural, one {# photo added to {name}} other {# photos added to {name}}}", { count: list.length, name })
      : t("photos.people.added", "{count, plural, one {# photo added to this person} other {# photos added to this person}}", { count: list.length }));
  };
  return (
    <section className="maybe">
      <div className="maybe-head">
        <h2 className="people-h">{name ? t("photos.people.maybe_named", "Maybe {name} too", { name }) : t("photos.people.maybe", "Maybe this person too")}</h2>
        <button className="btn" onClick={all}><Check size={16} weight="bold" /> {t("photos.people.all_are", "All {count} are", { count: faces.length })}</button>
      </div>
      <div className="maybe-row">
        {faces.map((f) => (
          <span key={f.face} className="maybe-face">
            <img src={`/api/face/${f.face}`} alt="" loading="lazy" />
            <span className="maybe-tools">
              <button type="button" aria-label={t("photos.people.not_this", "Not this person")} title={t("photos.people.not_this", "Not this person")} onClick={() => answer(f.face, false)}><X size={14} weight="bold" /></button>
              <button type="button" aria-label={t("photos.people.yes_this", "Yes, this person")} title={t("photos.people.yes", "Yes")} onClick={() => answer(f.face, true)}><Check size={14} weight="bold" /></button>
            </span>
          </span>
        ))}
      </div>
    </section>
  );
}

export function PersonPage({ id }: { id: number }) {
  const [p, setP] = useState<Person | null>(null);
  const [name, setName] = useState("");
  useEffect(() => {
    api.get<Person>(`/api/people/${id}`).then((x) => {
      setP(x);
      setName(x.name ?? "");
    }).catch(() => setP(null));
  }, [id]);
  const save = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (!p || (p.name ?? "") === name.trim()) return;
    await api.patch(`/api/people/${id}`, { name: name.trim() });
    setP({ ...p, name: name.trim() || null });
    changed();
    toast(name.trim() ? t("photos.people.named", "Named {name}", { name: name.trim() }) : t("photos.people.name_removed", "Name removed"));
  };
  const hide = async () => {
    if (!p) return;
    await api.patch(`/api/people/${id}`, { hidden: !p.hidden });
    setP({ ...p, hidden: !p.hidden });
    changed();
    if (!p.hidden) navigate("/people");
  };
  return (
    <PhotoList query={`view=person&person=${id}`} emptyBird="no-faces" head={
      <>
        <PageHead
          title={
            <form onSubmit={save} className="person-form">
              {p?.face && <img className="person-big" src={`/api/face/${p.face}`} alt="" />}
              <input className="person-input" value={name} onChange={(e) => setName(e.target.value)} onBlur={() => save()} placeholder={t("photos.people.add_name", "Add a name")} aria-label={t("photos.people.name", "Name")} dir="auto" />
            </form>
          }
          note={p ? t("photos.people.photos", "{count, plural, one {# photo} other {# photos}}", { count: p.count }) : undefined}
        >
          <button className="btn" onClick={hide}>{p?.hidden ? t("photos.people.show_in", "Show in People") : t("photos.people.hide", "Hide this person")}</button>
        </PageHead>
        <MaybeFaces id={id} name={p?.name ?? null} />
      </>
    } />
  );
}
