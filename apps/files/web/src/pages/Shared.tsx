// Shared with me (and its shortcuts), a shared folder or the family space opened (every access is
// the owner's space rooted at the shared item, server side), and the links manager.
import { useEffect, useRef, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { toast } from "sonner";
import { download, type Node } from "../api";
import { ActivityList } from "../Activity";
import { FileIcon } from "../filelook";
import { bytes, when } from "../format";
import { CaretRight, DotsThree, Download, FolderAdd, History, HomeSmile, Inbox, Link as LinkIcon, Pencil, Share, Star, Trash, Upload, Users, X } from "../icons";
import { link, navigate } from "../router";
import { PageHead } from "../shell";
import { changeLink, links as fetchLinks, loadSharedFolder, removeLink, sharedBase, sharedFileUrl, sharedThumbUrl, sharedZipUrl, shortcut, uploadVia, useShared, useSharedFolder, type Link, type SharedItem } from "../sharing";
import { linkSummary, roleName, shareSheet } from "../ShareSheet";
import { api } from "../api";
import { ListSkeleton } from "./FolderPage";
import { Empty } from "./Lists";
import { dir, t } from "../i18n";

const title = (page: string) => (document.title = t("files.title.page", "{page} · Files", { page }));

/** Where a shared folder is on screen: `/family[/id]` or `/shared/<key>[/id]`. */
export const sharedPath = (key: string, id?: number) => (key === "family" ? `/family${id ? `/${id}` : ""}` : `/shared/${key}${id ? `/${id}` : ""}`);

function Thumb({ k, node, size = 36 }: { k: string; node: Node; size?: number }) {
  const [failed, setFailed] = useState(false);
  return (
    <span className={`glyph k-${node.kind} plain`} style={{ width: size, height: size }}>
      {node.thumb && !failed ? <img src={sharedThumbUrl(k, node)} alt="" loading="lazy" onError={() => setFailed(true)} /> : <FileIcon node={node} size={Math.round(size * 0.55)} />}
    </span>
  );
}

export function SharedWithMe() {
  const s = useShared();
  useEffect(() => void title(t("files.place.shared", "Shared with me")), []);
  return (
    <div className="page">
      <PageHead
        title={t("files.place.shared", "Shared with me")}
        sub={t("files.shared.sub", "Files and folders people in your home shared with you.")}
        tools={
          <a className="tool-pill pill panel" href="/links" onClick={(e) => link(e, "/links")}>
            <LinkIcon size={17} /> <span className="tool-label">{t("files.place.links", "Links")}</span>
          </a>
        }
      />
      {s.family && (
        <a className="shared-family panel" href="/family" onClick={(e) => link(e, "/family")}>
          <span className="shared-family-icon" aria-hidden>
            <HomeSmile size={26} weight="fill" />
          </span>
          <span className="shared-text">
            <strong>{t("files.family.name", "Family")}</strong>
            <span className="muted">{t("files.family.sub", "A space everyone in the family sees and adds to.")}</span>
          </span>
          <CaretRight size={18} className="chev" />
        </a>
      )}
      {!s.items ? (
        s.error ? <p className="muted">{s.error}</p> : <ListSkeleton />
      ) : s.items.length === 0 ? (
        <Empty icon={<Users size={30} />} title={t("files.shared.empty.title", "Nothing shared with you yet")} text={t("files.shared.empty.text", "When someone shares a file or a folder with you, it shows up here.")} />
      ) : (
        <ul className="shared-list panel">
          {s.items.map((it) => (
            <SharedRow key={it.id} it={it} />
          ))}
        </ul>
      )}
    </div>
  );
}

function openShared(it: SharedItem) {
  if (it.node.folder) navigate(sharedPath(it.id));
  else window.open(sharedFileUrl(it.id, it.node), "_blank", "noopener");
}

function SharedRow({ it }: { it: SharedItem }) {
  return (
    <li className="shared-row">
      <button className="shared-open" onClick={() => openShared(it)}>
        <Thumb k={it.id} node={it.node} />
        <span className="shared-text">
          <strong>
            <bdi>{it.node.name}</bdi>
          </strong>
          <span className="muted">
            {t("files.shared.by", "{owner} · {role} · {date}", { owner: it.owner.name, role: roleName(it.role), date: when(it.sharedAt) })}
            {it.viaFamily ? ` · ${t("files.shared.via_family", "with the family")}` : ""}
          </span>
        </span>
      </button>
      <button
        className="icon-btn"
        aria-pressed={it.shortcut}
        aria-label={it.shortcut ? t("files.shortcut.remove", "Remove the shortcut") : t("files.shortcut.add", "Add a shortcut in the sidebar")}
        title={it.shortcut ? t("files.shortcut.remove", "Remove the shortcut") : t("files.shortcut.add", "Add a shortcut in the sidebar")}
        onClick={() => void shortcut(it.id, !it.shortcut).catch((e) => toast.error((e as Error).message))}
      >
        <Star size={18} weight={it.shortcut ? "fill" : "regular"} className={it.shortcut ? "star-on" : undefined} />
      </button>
    </li>
  );
}

/** A name to give: a new folder or a rename, in a sheet. */
function NamePrompt({ open, initial, title: head, action, onClose, submit }: { open: boolean; initial: string; title: string; action: string; onClose: () => void; submit: (name: string) => Promise<void> }) {
  const [name, setName] = useState(initial);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  return (
    <Dialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content className="sheet panel" data-overlay-open aria-describedby={undefined} onOpenAutoFocus={(e) => (e.preventDefault(), input.current?.select())}>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!name.trim()) return;
              setBusy(true);
              try {
                await submit(name.trim());
                onClose();
              } catch (err) {
                toast.error((err as Error).message);
              } finally {
                setBusy(false);
              }
            }}
          >
            <Dialog.Title className="sheet-title">{head}</Dialog.Title>
            <input ref={input} className="field" value={name} onChange={(e) => setName(e.target.value)} maxLength={255} spellCheck={false} aria-label={t("files.name", "Name")} dir="auto" />
            <div className="sheet-actions">
              <button type="button" className="btn pill" onClick={onClose}>
                {t("files.cancel", "Cancel")}
              </button>
              <button className="btn pill primary" disabled={busy || !name.trim()}>
                {action}
              </button>
            </div>
          </form>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export function SharedFolder({ k, id }: { k: string; id?: number }) {
  const f = useSharedFolder(k, id ?? "root");
  const d = f.data;
  const editor = d?.role === "editor";
  const base = sharedBase(k);
  const [activity, setActivity] = useState(false);
  const [naming, setNaming] = useState<{ node?: Node } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const picker = useRef<HTMLInputElement>(null);
  const reload = () => loadSharedFolder(k, id ?? "root");
  useEffect(() => {
    if (d) title(d.folder.name);
  }, [d]);
  if (f.error && !d)
    return (
      <div className="page">
        <PageHead title={t("files.shared.gone", "This isn't shared with you any more")} sub={f.error} />
        <a className="btn pill primary" href="/shared" onClick={(e) => link(e, "/shared")}>
          {t("files.shared.back", "Back to Shared with me")}
        </a>
      </div>
    );
  const run = async (what: Promise<unknown>) => {
    try {
      await what;
      reload();
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  const upload = async (files: FileList | null) => {
    if (!files || !d) return;
    for (const file of Array.from(files)) {
      setBusy(file.name);
      try {
        await uploadVia(base, file, { parent: String(d.folder.id) });
      } catch (e) {
        toast.error((e as Error).message);
      }
    }
    setBusy(null);
    reload();
  };
  const open = (n: Node) => (n.folder ? navigate(sharedPath(k, n.id)) : window.open(sharedFileUrl(k, n), "_blank", "noopener"));
  return (
    <div className="page shared-page">
      <PageHead
        kicker={
          d && (
            <nav className="crumbs" aria-label={t("files.folder_path", "Folder path")}>
              <span className="crumb-wrap">
                <a className="crumb" href="/shared" onClick={(e) => link(e, "/shared")}>
                  {t("files.place.shared", "Shared with me")}
                </a>
              </span>
              {d.path.slice(0, -1).map((c, i) => (
                <span key={c.id} className="crumb-wrap">
                  <CaretRight size={13} className="crumb-sep" aria-hidden />
                  <a className="crumb" href={sharedPath(k, i ? c.id : undefined)} onClick={(e) => link(e, sharedPath(k, i ? c.id : undefined))}>
                    {c.name}
                  </a>
                </span>
              ))}
            </nav>
          )
        }
        title={d?.folder.name ?? " "}
        sub={d ? (k === "family" ? t("files.family.sub", "A space everyone in the family sees and adds to.") : roleName(d.role)) : " "}
        tools={
          d && (
            <>
              {editor && (
                <>
                  <button className="tool-pill pill panel" onClick={() => picker.current?.click()} disabled={!!busy}>
                    <Upload size={17} /> <span className="tool-label">{busy ? t("files.shared.uploading", "Uploading {name}…", { name: busy }) : t("files.action.upload_files", "Upload files")}</span>
                  </button>
                  <button className="tool-btn round panel" onClick={() => setNaming({})} aria-label={t("files.new_folder", "New folder")} title={t("files.new_folder", "New folder")}>
                    <FolderAdd size={18} />
                  </button>
                </>
              )}
              {k === "family" && (
                <button className="tool-btn round panel" onClick={() => shareSheet.set({ node: d.folder, family: true })} aria-label={t("files.share.title", "Share")} title={t("files.share.links", "Links")}>
                  <Share size={18} />
                </button>
              )}
              <button className="tool-btn round panel" onClick={() => setActivity((a) => !a)} aria-pressed={activity} aria-label={t("files.activity", "Activity")} title={t("files.activity", "Activity")}>
                <History size={18} />
              </button>
            </>
          )
        }
      />
      <input ref={picker} type="file" multiple hidden onChange={(e) => void upload(e.target.files).then(() => (e.target.value = ""))} />
      {!d ? (
        <ListSkeleton />
      ) : d.items.length === 0 ? (
        <Empty icon={<Users size={30} />} title={t("files.empty.folder", "This folder is empty")} text={editor ? t("files.shared.empty_editor", "Upload files or make a folder: everyone it is shared with sees them.") : t("files.shared.empty_viewer", "Nothing here yet.")} />
      ) : (
        <ul className="shared-list panel">
          {d.items.map((n) => (
            <li key={n.id} className="shared-row">
              <button className="shared-open" onClick={() => open(n)}>
                <Thumb k={k} node={n} />
                <span className="shared-text">
                  <strong>
                    <bdi>{n.name}</bdi>
                  </strong>
                  <span className="muted">{n.folder ? when(n.mtime) : `${bytes(n.size)} · ${when(n.mtime)}`}</span>
                </span>
              </button>
              <Dropdown.Root dir={dir()} modal={false}>
                <Dropdown.Trigger asChild>
                  <button className="icon-btn" aria-label={t("files.more", "More")}>
                    <DotsThree size={20} weight="bold" />
                  </button>
                </Dropdown.Trigger>
                <Dropdown.Portal>
                  <Dropdown.Content className="menu" align="end" sideOffset={6} collisionPadding={12}>
                    <Dropdown.Item className="menu-item" onSelect={() => download(n.folder ? sharedZipUrl(k, [n.id]) : sharedFileUrl(k, n, true))}>
                      <Download size={17} /> {n.folder ? t("files.download_folder_zip", "Download folder (ZIP)") : t("files.download", "Download")}
                    </Dropdown.Item>
                    {k === "family" && (
                      <Dropdown.Item className="menu-item" onSelect={() => shareSheet.set({ node: n, family: true })}>
                        <LinkIcon size={17} /> {t("files.share.links", "Links")}
                      </Dropdown.Item>
                    )}
                    {editor && (
                      <>
                        <Dropdown.Separator className="menu-sep" />
                        <Dropdown.Item className="menu-item" onSelect={() => setNaming({ node: n })}>
                          <Pencil size={17} /> {t("files.rename", "Rename")}
                        </Dropdown.Item>
                        <Dropdown.Item className="menu-item danger" onSelect={() => void run(api.post(`${base}/nodes/trash`, { ids: [String(n.id)] }))}>
                          <Trash size={17} /> {t("files.place.trash", "Trash")}
                        </Dropdown.Item>
                      </>
                    )}
                  </Dropdown.Content>
                </Dropdown.Portal>
              </Dropdown.Root>
            </li>
          ))}
        </ul>
      )}
      {d && activity && (
        <aside className="details panel" aria-label={t("files.activity", "Activity")}>
          <header className="details-head">
            <strong>{t("files.activity", "Activity")}</strong>
            <button className="round icon-btn" onClick={() => setActivity(false)} aria-label={t("files.close", "Close")}>
              <X size={18} weight="bold" />
            </button>
          </header>
          <div className="details-body">
            <ActivityList id={d.folder.id} sharedKey={k} />
          </div>
        </aside>
      )}
      <NamePrompt
        key={naming ? (naming.node?.id ?? "new") : "closed"}
        open={!!naming}
        initial={naming?.node?.name ?? ""}
        title={naming?.node ? t("files.rename", "Rename") : t("files.new_folder", "New folder")}
        action={naming?.node ? t("files.rename", "Rename") : t("files.create", "Create")}
        onClose={() => setNaming(null)}
        submit={async (name) => {
          if (naming?.node) await api.patch(`${base}/nodes/${naming.node.id}`, { name });
          else await api.post(`${base}/nodes`, { parent: String(d?.folder.id ?? "root"), name });
          reload();
        }}
      />
    </div>
  );
}

export function LinksPage() {
  const [items, setItems] = useState<Link[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  useEffect(() => void title(t("files.place.links", "Links")), []);
  useEffect(() => {
    fetchLinks().then(
      (r) => (setItems(r.links), setErr(null)),
      (e) => setErr((e as Error).message),
    );
  }, [tick]);
  const run = async (p: Promise<unknown>) => {
    try {
      await p;
      setTick((n) => n + 1);
    } catch (e) {
      toast.error((e as Error).message);
    }
  };
  return (
    <div className="page">
      <PageHead title={t("files.place.links", "Links")} sub={t("files.links.sub", "Every link to your files and the family's. They open only at home and on your tailnet.")} />
      {err && <p className="muted">{err}</p>}
      {!items ? (
        !err && <ListSkeleton />
      ) : items.length === 0 ? (
        <Empty icon={<LinkIcon size={30} />} title={t("files.links.empty.title", "No links")} text={t("files.links.empty.text", "Share a file or a folder and make a link, or a file request for others to send you files.")} />
      ) : (
        <ul className="shared-list panel">
          {items.map((l) => (
            <li key={l.id} className="shared-row">
              <span className="shared-open static">
                <span className="glyph plain" style={{ width: 36, height: 36 }}>
                  {l.kind === "request" ? <Inbox size={20} /> : <LinkIcon size={20} />}
                </span>
                <span className="shared-text">
                  <strong>
                    <bdi>{l.node?.name ?? t("files.links.gone", "An item no longer there")}</bdi>
                    {l.space === "family" ? ` · ${t("files.family.name", "Family")}` : ""}
                  </strong>
                  <span className="muted">
                    {l.kind === "request" ? t("files.link.kind.request", "File request") : t("files.link.kind.view", "Link to view")} · {linkSummary(l)} ·{" "}
                    {l.kind === "request" ? t("files.links.uploads", "{count, plural, one {# file received} other {# files received}}", { count: l.uploads }) : t("files.links.opened", "{count, plural, one {Opened once} other {Opened # times}}", { count: l.opened })}
                  </span>
                </span>
              </span>
              <Dropdown.Root dir={dir()} modal={false}>
                <Dropdown.Trigger asChild>
                  <button className="icon-btn" aria-label={t("files.more", "More")}>
                    <DotsThree size={20} weight="bold" />
                  </button>
                </Dropdown.Trigger>
                <Dropdown.Portal>
                  <Dropdown.Content className="menu" align="end" sideOffset={6} collisionPadding={12}>
                    {l.kind === "view" && (
                      <Dropdown.Item className="menu-item" onSelect={() => void run(changeLink(l.id, { downloads: !l.downloads }))}>
                        <Download size={17} /> {l.downloads ? t("files.link.turn_downloads_off", "Turn downloads off") : t("files.link.turn_downloads_on", "Turn downloads on")}
                      </Dropdown.Item>
                    )}
                    {l.password && (
                      <Dropdown.Item className="menu-item" onSelect={() => void run(changeLink(l.id, { password: null }))}>
                        <X size={17} /> {t("files.link.remove_password", "Remove the password")}
                      </Dropdown.Item>
                    )}
                    {l.expiresAt && (
                      <Dropdown.Item className="menu-item" onSelect={() => void run(changeLink(l.id, { expiresAt: null }))}>
                        <X size={17} /> {t("files.link.remove_expiry", "Never expire")}
                      </Dropdown.Item>
                    )}
                    <Dropdown.Separator className="menu-sep" />
                    <Dropdown.Item className="menu-item danger" onSelect={() => void run(removeLink(l.id))}>
                      <Trash size={17} /> {t("files.link.remove", "Remove the link")}
                    </Dropdown.Item>
                  </Dropdown.Content>
                </Dropdown.Portal>
              </Dropdown.Root>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
