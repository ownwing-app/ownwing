// The share sheet: who an item is shared with (people or the family, viewer or editor), and its
// links (to view, or a file request; with an expiry, a password, downloads off). The same sheet,
// order and words as the iPhone's (FilesFeature/Screens/Sharing.swift).
import { useEffect, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { toast } from "sonner";
import type { Node } from "./api";
import { Copy, Globe, HomeSmile, Inbox, Link as LinkIcon, Lock, Trash, UserPlus, Users } from "./icons";
import { longDate } from "./format";
import { changeLink, grant, makeLink, people, removeLink, setRole, sharingOf, ungrant, type Link, type Role, type Sharing, type Someone } from "./sharing";
import { store } from "./ui";
import { t } from "./i18n";

/** The open share sheet: an item of one's own drive, or of the family space (links only). */
export const shareSheet = store<{ node: Node; family?: boolean } | null>(null);

export function ShareSheet() {
  const s = shareSheet.use();
  const close = () => shareSheet.set(null);
  return (
    <Dialog.Root open={!!s} onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content className="sheet panel wide share-sheet" data-overlay-open aria-describedby={undefined}>
          {s && <Body node={s.node} family={!!s.family} close={close} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export const roleName = (r: Role) => (r === "editor" ? t("files.share.role.editor", "Can edit") : t("files.share.role.viewer", "Can view"));

/** A link's settings in a few words: "Expires 3 Jan · Password · Downloads off". */
export function linkSummary(l: Link): string {
  const parts: string[] = [];
  if (l.expired) parts.push(t("files.link.expired", "Expired"));
  else if (l.expiresAt) parts.push(t("files.link.expires", "Expires {date}", { date: longDate(l.expiresAt) }));
  else parts.push(t("files.link.no_expiry", "No expiry"));
  if (l.password) parts.push(t("files.link.password", "Password"));
  if (l.kind === "view" && !l.downloads) parts.push(t("files.link.downloads_off", "Downloads off"));
  return parts.join(" · ");
}

export async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast(t("files.toast.link_copied", "Link copied"));
  } catch {
    toast.error(t("files.toast.copy_failed", "Couldn't copy"));
  }
}

function Body({ node, family, close }: { node: Node; family: boolean; close: () => void }) {
  const [s, setS] = useState<Sharing | null>(null);
  const [all, setAll] = useState<Someone[]>([]);
  const [inFamily, setInFamily] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  const reload = () => setTick((n) => n + 1);
  useEffect(() => {
    let live = true;
    sharingOf(node.id, family).then(
      (r) => live && (setS(r), setErr(null)),
      (e) => live && setErr((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [node.id, family, tick]);
  useEffect(() => {
    if (family) return;
    people().then((r) => (setAll(r.people), setInFamily(r.family)), () => {});
  }, [family]);
  const run = async (p: Promise<unknown>) => {
    try {
      await p;
      reload();
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  return (
    <>
      <Dialog.Title className="sheet-title">
        {t("files.share.title", "Share")} <span className="muted"><bdi>{node.name}</bdi></span>
      </Dialog.Title>
      {err && <p className="sheet-body">{err}</p>}
      {!s && !err && <div className="activity-skel" />}
      {s && (
        <div className="share-body">
          {family ? (
            <p className="share-note">
              <HomeSmile size={18} /> {t("files.share.family_space", "Everyone in the family already sees what is in Family.")}
            </p>
          ) : s.canShare ? (
            <People node={node} s={s} all={all} inFamily={inFamily} run={run} />
          ) : (
            <p className="share-note">{t("files.share.no_role", "Your OwnWing role doesn't include sharing.")}</p>
          )}
          {s.canLink && <Links node={node} family={family} links={s.links} run={run} />}
        </div>
      )}
      <div className="sheet-actions">
        <button className="btn pill primary" onClick={close}>
          {t("files.done", "Done")}
        </button>
      </div>
    </>
  );
}

function People({ node, s, all, inFamily, run }: { node: Node; s: Sharing; all: Someone[]; inFamily: boolean; run: (p: Promise<unknown>) => Promise<void> }) {
  const taken = new Set(s.grants.map((g) => `${g.grantee.kind}:${g.grantee.sub}`));
  const choices = all.filter((p) => !taken.has(`person:${p.sub}`));
  const familyFree = inFamily && !taken.has("family:_family");
  const [who, setWho] = useState("");
  const [role, setRoleNew] = useState<Role>("viewer");
  const pick = who || (familyFree ? "family" : (choices[0]?.sub ?? ""));
  return (
    <section className="share-section">
      <h3 className="share-head">
        <Users size={18} /> {t("files.share.people", "People")}
      </h3>
      {s.grants.length > 0 && (
        <ul className="share-list">
          {s.grants.map((g) => (
            <li key={g.id}>
              <span className="share-avatar" aria-hidden>
                {g.grantee.kind === "family" ? <HomeSmile size={18} /> : (g.grantee.name ?? "?").slice(0, 1).toUpperCase()}
              </span>
              <span className="share-who">
                <strong>
                  <bdi>{g.grantee.kind === "family" ? t("files.family.everyone", "Everyone in the family") : g.grantee.name}</bdi>
                </strong>
              </span>
              <select className="share-role" value={g.role} aria-label={t("files.share.role", "Role")} onChange={(e) => void run(setRole(g.id, e.target.value as Role))}>
                <option value="viewer">{roleName("viewer")}</option>
                <option value="editor">{roleName("editor")}</option>
              </select>
              <button className="icon-btn small" aria-label={t("files.share.remove", "Stop sharing")} onClick={() => void run(ungrant(g.id))}>
                <Trash size={16} />
              </button>
            </li>
          ))}
        </ul>
      )}
      {choices.length > 0 || familyFree ? (
        <form
          className="share-add"
          onSubmit={(e) => {
            e.preventDefault();
            if (!pick) return;
            void run(grant(node.id, pick === "family" ? { kind: "family", sub: "_family" } : { kind: "person", sub: pick }, role)).then(() => setWho(""));
          }}
        >
          <select className="field" value={pick} onChange={(e) => setWho(e.target.value)} aria-label={t("files.share.with", "Share with")}>
            {familyFree && <option value="family">{t("files.family.everyone", "Everyone in the family")}</option>}
            {choices.map((p) => (
              <option key={p.sub} value={p.sub}>
                {p.name}
              </option>
            ))}
          </select>
          <select className="field share-role-new" value={role} onChange={(e) => setRoleNew(e.target.value as Role)} aria-label={t("files.share.role", "Role")}>
            <option value="viewer">{roleName("viewer")}</option>
            <option value="editor">{roleName("editor")}</option>
          </select>
          <button className="btn pill primary">
            <UserPlus size={17} /> {t("files.share.add", "Share")}
          </button>
        </form>
      ) : (
        s.grants.length === 0 && <p className="share-note">{t("files.share.nobody", "No one else has opened Files yet. People appear here once they have signed in once.")}</p>
      )}
    </section>
  );
}

function Links({ node, family, links, run }: { node: Node; family: boolean; links: Link[]; run: (p: Promise<unknown>) => Promise<void> }) {
  const [kind, setKind] = useState<"view" | "request">("view");
  const [expires, setExpires] = useState("");
  const [password, setPassword] = useState("");
  const [downloads, setDownloads] = useState(true);
  const [made, setMade] = useState<Link | null>(null);
  const [minDay] = useState(() => new Date(Date.now() + 86_400_000).toISOString().slice(0, 10));
  return (
    <section className="share-section">
      <h3 className="share-head">
        <LinkIcon size={18} /> {t("files.share.links", "Links")}
      </h3>
      <p className="share-note">
        <Globe size={16} /> {t("files.link.home_only", "Links open only at home and on your tailnet, never from the internet.")}
      </p>
      {made?.url && (
        <div className="link-made">
          <code dir="ltr">{made.url}</code>
          <button className="btn pill primary" onClick={() => void copyText(made.url!)}>
            <Copy size={16} /> {t("files.link.copy", "Copy link")}
          </button>
          <p className="share-note">{t("files.link.copy_now", "Copy it now: Files keeps only a fingerprint of it and can't show it again.")}</p>
        </div>
      )}
      {links.length > 0 && (
        <ul className="share-list">
          {links.map((l) => (
            <li key={l.id}>
              <span className="share-avatar" aria-hidden>
                {l.kind === "request" ? <Inbox size={18} /> : <LinkIcon size={18} />}
              </span>
              <span className="share-who">
                <strong>{l.kind === "request" ? t("files.link.kind.request", "File request") : t("files.link.kind.view", "Link to view")}</strong>
                <span className="muted small">{linkSummary(l)}</span>
              </span>
              {l.kind === "view" && (
                <label className="share-toggle">
                  <input type="checkbox" checked={l.downloads} onChange={(e) => void run(changeLink(l.id, { downloads: e.target.checked }))} />
                  {t("files.link.downloads", "Downloads")}
                </label>
              )}
              <button className="icon-btn small" aria-label={t("files.link.remove", "Remove the link")} onClick={() => void run(removeLink(l.id))}>
                <Trash size={16} />
              </button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="link-new"
        onSubmit={(e) => {
          e.preventDefault();
          const at = expires ? new Date(`${expires}T23:59:59`).getTime() : null;
          void run(
            makeLink({ node: node.id, space: family ? "family" : undefined, kind, expiresAt: at, password: password || null, downloads }).then((r) => {
              setMade(r.link);
              setPassword("");
            }),
          );
        }}
      >
        <div className="seg panel" role="group" aria-label={t("files.link.kind", "Kind of link")}>
          <button type="button" className={`seg-btn${kind === "view" ? " on" : ""}`} aria-pressed={kind === "view"} onClick={() => setKind("view")}>
            {t("files.link.kind.view", "Link to view")}
          </button>
          {node.folder && (
            <button type="button" className={`seg-btn${kind === "request" ? " on" : ""}`} aria-pressed={kind === "request"} onClick={() => setKind("request")}>
              {t("files.link.kind.request", "File request")}
            </button>
          )}
        </div>
        <p className="share-note">
          {kind === "request" ? t("files.link.request_note", "People with the link can add files to this folder, but never see what is in it.") : t("files.link.view_note", "People with the link can see this item, without signing in.")}
        </p>
        <label className="link-field">
          <span>{t("files.link.expiry", "Expires")}</span>
          <input type="date" className="field" value={expires} min={minDay} onChange={(e) => setExpires(e.target.value)} />
        </label>
        <label className="link-field">
          <span>
            <Lock size={15} /> {t("files.link.password_label", "Password (optional)")}
          </span>
          <input type="password" className="field" value={password} minLength={4} autoComplete="new-password" onChange={(e) => setPassword(e.target.value)} />
        </label>
        {kind === "view" && (
          <label className="share-toggle">
            <input type="checkbox" checked={!downloads} onChange={(e) => setDownloads(!e.target.checked)} />
            {t("files.link.downloads_off_label", "Turn downloads off (previews only; it can't stop a screenshot)")}
          </label>
        )}
        <div className="sheet-actions">
          <button className="btn pill">
            <LinkIcon size={17} /> {kind === "request" ? t("files.link.make_request", "Make a file request") : t("files.link.make", "Make a link")}
          </button>
        </div>
      </form>
    </section>
  );
}
