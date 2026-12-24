// Living together (the gateway's spaces.rs): the family library beside your own (Personal, Family
// or Both on the library), shared albums between the people of the install, and what moves
// photos between them. The iPhone has the same screens (PhotosFeature/Screens/TogetherScreens.swift).
import { useState, useSyncExternalStore, type FormEvent } from "react";
import { toast } from "sonner";
import { api, isFamily, type Grant, type SharedAlbum, type SharedAlbumDetail, type SharedRole, type SharingPerson } from "../api";
import { changed } from "../actions";
import { useCached } from "../cache";
import { link, navigate } from "../router";
import { PageHead } from "../shell";
import { PhotoList } from "./PhotoList";
import { CardsSkeleton } from "../skeleton";
import { ask } from "../confirm";
import { shortDate } from "../format";
import { t } from "../i18n";
import { Plus, SignOut, Trash, UsersThree, X } from "../icons";

// ---------- who takes part (from /api/session) ----------

let together = { family: false, sharing: false };
const subs = new Set<() => void>();
export const setTogether = (v: { family?: boolean; sharing?: boolean }) => {
  together = { family: !!v.family, sharing: !!v.sharing };
  subs.forEach((f) => f());
};
export const useTogether = () => useSyncExternalStore((f) => (subs.add(f), () => subs.delete(f)), () => together);

// ---------- Personal, Family or Both ----------

export type Space = "personal" | "family" | "both";
const SPACE_KEY = "photos-space";
let space: Space = (() => {
  try {
    const v = localStorage.getItem(SPACE_KEY);
    return v === "family" || v === "both" ? v : "personal";
  } catch {
    return "personal";
  }
})();
const spaceSubs = new Set<() => void>();
const setSpace = (s: Space) => {
  space = s;
  try {
    localStorage.setItem(SPACE_KEY, s);
  } catch {
    /* private window */
  }
  spaceSubs.forEach((f) => f());
};
/** The library's space on this device; always Personal for someone outside the family. */
export function useSpace(): Space {
  const s = useSyncExternalStore((f) => (spaceSubs.add(f), () => spaceSubs.delete(f)), () => space);
  return useTogether().family ? s : "personal";
}

export function SpaceSwitch() {
  const s = useSpace();
  const opts: [Space, string][] = [
    ["personal", t("photos.family.personal", "Personal")],
    ["family", t("photos.family.family", "Family")],
    ["both", t("photos.family.both", "Both")],
  ];
  return (
    <span className="seg space-seg" role="radiogroup" aria-label={t("photos.family.space", "Which library")}>
      {opts.map(([v, l]) => (
        <button key={v} type="button" role="radio" aria-checked={s === v} onClick={() => setSpace(v)}>{l}</button>
      ))}
    </span>
  );
}

/** Moves photos into the family library or back into your own; true when it went. */
export async function moveFamily(ids: number[], to: "family" | "personal"): Promise<boolean> {
  const n = ids.filter((id) => (to === "family" ? !isFamily(id) : isFamily(id))).length;
  const ok = await ask({
    title: to === "family"
      ? t("photos.family.move_in_title", "{count, plural, one {Move this photo to the family library?} other {Move # photos to the family library?}}", { count: n })
      : t("photos.family.move_out_title", "{count, plural, one {Move this photo to your library?} other {Move # photos to your library?}}", { count: n }),
    body: <p>{to === "family"
      ? t("photos.family.move_in_body", "Everyone in the family sees them and can change them. Their files move to the family's folder.")
      : t("photos.family.move_out_body", "Only you see them again. Their files move to the Family folder of your library.")}</p>,
    action: t("photos.family.move", "Move"),
    icon: <UsersThree size={22} />,
  });
  if (!ok) return false;
  try {
    const r = await api.post<{ moved: number }>("/api/family/move", { ids, to });
    changed();
    toast(to === "family"
      ? t("photos.family.moved_in", "{count, plural, one {# photo moved to the family library} other {# photos moved to the family library}}", { count: r.moved })
      : t("photos.family.moved_out", "{count, plural, one {# photo moved to your library} other {# photos moved to your library}}", { count: r.moved }));
    return true;
  } catch (e) {
    toast.error((e as Error).message);
    return false;
  }
}

// ---------- shared albums ----------

const hex = (c: number | null | undefined) => (c == null ? undefined : `rgb(${(c >> 16) & 255} ${(c >> 8) & 255} ${c & 255})`);

export const roleLabel = (r: SharedRole | Grant["role"]) =>
  r === "owner" ? t("photos.shared.owner", "Owner") : r === "editor" ? t("photos.shared.contributor", "Contributor") : t("photos.shared.viewer", "Viewer");

/** Albums › Shared albums: the ones you own and the ones shared with you. */
export function SharedAlbums() {
  const { sharing } = useTogether();
  const [albums] = useCached<{ albums: SharedAlbum[] }>(sharing ? "/api/shared-albums" : null);
  if (!sharing) return null;
  const create = async () => {
    const name = prompt(t("photos.shared.new_prompt", "Name of the new shared album"));
    if (!name?.trim()) return;
    try {
      const r = await api.post<{ id: number }>("/api/shared-albums", { name: name.trim() });
      navigate(`/shared/${r.id}`);
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  return (
    <section className="shared-albums">
      <div className="section-head">
        <h2>{t("photos.shared.title", "Shared albums")}</h2>
        <button className="btn" onClick={create}><Plus size={17} weight="bold" /> {t("photos.shared.new", "New shared album")}</button>
      </div>
      {!albums && <CardsSkeleton count={2} className="albums" />}
      {albums && albums.albums.length === 0 && <p className="muted">{t("photos.shared.empty", "No shared albums yet. Make one and invite people from your home, or the whole family.")}</p>}
      <div className="cards albums">
        {albums?.albums.map((a) => (
          <a key={a.id} className="card" href={`/shared/${a.id}`} onClick={(e) => link(e, `/shared/${a.id}`)}>
            <span className="card-photo" style={{ backgroundImage: a.cover ? `url(/api/shared-albums/${a.id}/t/${a.cover}/l)` : undefined, backgroundColor: hex(a.color) }} />
            <span className="card-text">
              <span className="card-title" dir="auto">{a.name}</span>
              <span className="card-meta figures">
                {t("photos.albums.photos", "{count, plural, one {# photo} other {# photos}}", { count: a.count })}
                {" · "}
                {a.role === "owner" ? roleLabel("owner") : t("photos.shared.from", "From {name}", { name: a.owner.name ?? "" })}
                {a.from ? ` · ${shortDate(a.from)}` : ""}
              </span>
            </span>
          </a>
        ))}
      </div>
    </section>
  );
}

/** One shared album: its photos, who's in it, who added what. */
export function SharedAlbumPage({ id }: { id: number }) {
  const [album, reload] = useCached<SharedAlbumDetail>(`/api/shared-albums/${id}`);
  const [people] = useCached<{ people: SharingPerson[] }>(album?.role === "owner" ? "/api/sharing/people" : null);
  const [who, setWho] = useState("family");
  const [role, setRole] = useState<Grant["role"]>("viewer");
  if (!album) return <PhotoList query={`shared:${id}`} emptyBird="no-albums" readonly head={<PageHead title={t("photos.shared.album", "Shared album")} />} />;
  const owner = album.role === "owner";
  const name = (sub: string) => (sub === "_family" ? t("photos.shared.the_family", "The family") : album.names[sub] ?? t("photos.shared.someone", "Someone"));
  const counts = new Map<string, number>();
  for (const i of album.items) counts.set(i.added_by, (counts.get(i.added_by) ?? 0) + 1);
  // you remove what you added; its owner anything
  const mine = (ids: number[]) => ids.filter((i) => album.items.some((x) => x.id === i && x.added_by === me));
  const run = async (p: Promise<unknown>, done?: string) => {
    try {
      await p;
      reload();
      changed();
      if (done) toast(done);
      return true;
    } catch (e) {
      toast.error((e as Error).message);
      return false;
    }
  };
  const invite = (e: FormEvent) => {
    e.preventDefault();
    const grantee: Grant["grantee"] = who === "family" ? { kind: "family", sub: "_family" } : { kind: "person", sub: who };
    void run(api.post(`/api/shared-albums/${id}/grants`, { grantee, role }));
  };
  const rename = async () => {
    const n = prompt(t("photos.albums.name_prompt", "Album name"), album.name);
    if (n?.trim()) void run(api.patch(`/api/shared-albums/${id}`, { name: n.trim() }));
  };
  const remove = async () => {
    const ok = await ask({
      title: t("photos.shared.delete_title", "Delete the shared album “{name}”?", { name: album.name }),
      body: <p>{t("photos.shared.delete_body", "It goes away for everyone in it. The photos people added stay in their own libraries.")}</p>,
      action: t("photos.albums.delete", "Delete album"),
      danger: true,
      icon: <Trash size={22} />,
    });
    if (ok && (await run(api.del(`/api/shared-albums/${id}`)))) navigate("/albums");
  };
  const leave = async () => {
    const ok = await ask({
      title: t("photos.shared.leave_title", "Leave “{name}”?", { name: album.name }),
      body: <p>{t("photos.shared.leave_body", "It leaves your albums. What you added stays in it; its owner can invite you again.")}</p>,
      action: t("photos.shared.leave", "Leave"),
      danger: true,
      icon: <SignOut size={22} />,
    });
    if (ok && (await run(api.post(`/api/shared-albums/${id}/leave`)))) navigate("/albums");
  };
  return (
    <PhotoList
      query={`shared:${id}`}
      emptyBird="no-albums"
      shareDownload
      selectionActions={album.role === "viewer" ? undefined : (ids, clear) => {
        const removable = owner ? ids : mine(ids);
        return (
          <button className="sel-btn danger" disabled={removable.length === 0} onClick={() => run(api.del(`/api/shared-albums/${id}/items`, { ids: removable }), t("photos.shared.removed", "{count, plural, one {# photo removed from the album} other {# photos removed from the album}}", { count: removable.length })).then((ok) => ok && clear())}>
            <Trash size={18} /> {t("photos.shared.remove", "Remove from the album")}
          </button>
        );
      }}
      emptyText={album.role === "viewer" ? t("photos.shared.empty_one_viewer", "Nothing in this album yet.") : t("photos.shared.empty_one", "Nothing in this album yet. Select photos in your library and choose Add to an album.")}
      head={
        <>
          <PageHead title={album.name} note={t("photos.shared.note", "Shared by {owner} · you are {role}", { owner: name(album.owner), role: roleLabel(album.role).toLowerCase() })}>
            {owner && <button className="btn" onClick={rename}>{t("photos.common.rename", "Rename")}</button>}
            {owner ? <button className="btn danger" onClick={remove}>{t("photos.albums.delete", "Delete album")}</button> : <button className="btn danger" onClick={leave}>{t("photos.shared.leave", "Leave")}</button>}
          </PageHead>
          <div className="shared-people">
            <h2>{t("photos.shared.people", "People")}</h2>
            <ul>
              <li><UsersThree size={18} /> <span dir="auto">{name(album.owner)}</span> <small>{roleLabel("owner")}{counts.get(album.owner) ? ` · ${t("photos.shared.added", "{count, plural, one {added #} other {added #}}", { count: counts.get(album.owner) ?? 0 })}` : ""}</small></li>
              {album.grants.map((g) => (
                <li key={`${g.grantee.kind}:${g.grantee.sub}`}>
                  <UsersThree size={18} /> <span dir="auto">{name(g.grantee.sub)}</span>
                  <small>{roleLabel(g.role)}{counts.get(g.grantee.sub) ? ` · ${t("photos.shared.added", "{count, plural, one {added #} other {added #}}", { count: counts.get(g.grantee.sub) ?? 0 })}` : ""}</small>
                  {owner && (
                    <button className="icon-btn" title={t("photos.shared.remove_person", "Remove {name}", { name: name(g.grantee.sub) })}
                      onClick={() => run(api.del(`/api/shared-albums/${id}/grants`, { grantee: g.grantee }))}><X size={16} /></button>
                  )}
                </li>
              ))}
              {[...counts.keys()].filter((s) => s !== album.owner && !album.grants.some((g) => g.grantee.sub === s)).map((s) => (
                <li key={s}><UsersThree size={18} /> <span dir="auto">{name(s)}</span> <small>{t("photos.shared.added", "{count, plural, one {added #} other {added #}}", { count: counts.get(s) ?? 0 })}</small></li>
              ))}
            </ul>
            {owner && (
              <form className="shared-invite" onSubmit={invite}>
                <select className="field" value={who} onChange={(e) => setWho(e.target.value)} aria-label={t("photos.shared.invite_who", "Who")}>
                  <option value="family">{t("photos.shared.the_family", "The family")}</option>
                  {people?.people.map((p) => <option key={p.sub} value={p.sub}>{p.name ?? p.username}</option>)}
                </select>
                <select className="field" value={role} onChange={(e) => setRole(e.target.value as Grant["role"])} aria-label={t("photos.shared.invite_role", "As")}>
                  <option value="viewer">{roleLabel("viewer")}</option>
                  <option value="editor">{roleLabel("editor")}</option>
                </select>
                <button className="btn primary">{t("photos.shared.invite", "Invite")}</button>
              </form>
            )}
          </div>
        </>
      }
    />
  );
}

/** Who is signed in (`/api/session` `user.sub`), to tell what you added. */
let me = "";
export const setMe = (sub: string | null | undefined) => (me = sub ?? "");

/** The shared albums you can add to (owner or contributor), for the Add to an album sheet. */
export function useWritableShared(): SharedAlbum[] {
  const { sharing } = useTogether();
  const [albums] = useCached<{ albums: SharedAlbum[] }>(sharing ? "/api/shared-albums" : null);
  return albums?.albums.filter((a) => a.role !== "viewer") ?? [];
}

export async function addToShared(a: SharedAlbum, ids: number[]): Promise<boolean> {
  try {
    const r = await api.post<{ added: number }>(`/api/shared-albums/${a.id}/items`, { ids });
    changed();
    toast(t("photos.shared.added_to", "{count, plural, one {# photo added to {name}} other {# photos added to {name}}}", { count: r.added, name: a.name }));
    return true;
  } catch (e) {
    toast.error((e as Error).message);
    return false;
  }
}
