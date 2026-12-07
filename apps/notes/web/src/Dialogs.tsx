// Every dialog: a new folder, rename, move (a folder picker), confirm, the share sheet and import.
// One at a time, from the `dialog` store.
import { useEffect, useRef, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { toast } from "sonner";
import { api, type Folder, type Grant, type Person } from "./api";
import * as act from "./actions";
import { Check, Folder as FolderIcon, Import, Notes, Users, X } from "./icons";
import { navigate } from "./router";
import { changed, dialog, me, useFolders, type Dialog as D } from "./store";
import { collate, noteCount } from "./format";
import { t } from "./i18n";
import { initials } from "./shell";
import { Choose } from "./Choose";

const close = () => dialog.set(null);

export function Dialogs() {
  const d = dialog.use();
  const wide = d?.kind === "move" || d?.kind === "move-folder" || d?.kind === "share" || d?.kind === "import";
  return (
    <Dialog.Root open={!!d} onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content className={`sheet panel${wide ? " wide" : ""}${d?.kind === "share" ? " share-sheet" : ""}`} data-overlay-open aria-describedby={undefined}>
          {d && <Body d={d} close={close} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function Body({ d, close }: { d: D; close: () => void }) {
  switch (d.kind) {
    case "new-folder":
      return (
        <NameForm
          title={t("notes.folder.new.title", "New folder")}
          initial=""
          action={t("notes.folder.new.action", "Create")}
          close={close}
          submit={async (name) => {
            const { folder } = await api.post<{ folder: Folder }>("/api/folders", { name, parent: d.parent ?? null });
            changed();
            navigate(`/folder/${folder.id}`);
          }}
        />
      );
    case "rename-folder":
      return (
        <NameForm
          title={t("notes.folder.rename.title", "Rename folder")}
          initial={d.folder.name}
          action={t("notes.folder.rename.action", "Rename")}
          close={close}
          submit={async (name) => {
            await api.patch(`/api/folders/${d.folder.id}`, { name });
            changed();
          }}
        />
      );
    case "confirm":
      return (
        <>
          <Dialog.Title className="sheet-title">{d.title}</Dialog.Title>
          <p className="sheet-body">{d.body}</p>
          <div className="sheet-actions">
            <button className="btn pill" onClick={close}>
              {t("notes.cancel", "Cancel")}
            </button>
            <button
              className={`btn pill ${d.danger ? "danger" : "primary"}`}
              autoFocus
              onClick={() => {
                close();
                d.run();
              }}
            >
              {d.action}
            </button>
          </div>
        </>
      );
    case "move":
      return (
        <FolderPicker
          title={t("notes.move.title", "Move to a folder")}
          current={d.folder}
          close={close}
          pick={(folder) => act.moveNote(d.noteId, folder)}
        />
      );
    case "move-folder":
      return (
        <FolderPicker
          title={t("notes.move_folder.title", "Move “{name}”", { name: d.folder.name })}
          current={d.folder.parent}
          exclude={d.folder.id}
          close={close}
          pick={async (parent) => {
            try {
              await api.patch(`/api/folders/${d.folder.id}`, { parent });
              changed();
            } catch (e) {
              toast((e as Error).message);
            }
          }}
        />
      );
    case "share":
      return <ShareSheet target={d.target} id={d.id} name={d.name} close={close} />;
    case "import":
      return <ImportSheet folder={d.folder ?? null} close={close} />;
  }
}

function NameForm({ title, initial, action, submit, close }: { title: string; initial: string; action: string; submit: (name: string) => Promise<void>; close: () => void }) {
  const [name, setName] = useState(initial);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        if (!name.trim() || busy) return;
        setBusy(true);
        try {
          await submit(name.trim());
          close();
        } catch (err) {
          toast((err as Error).message);
          setBusy(false);
        }
      }}
    >
      <Dialog.Title className="sheet-title">{title}</Dialog.Title>
      <input ref={input} className="field" value={name} onChange={(e) => setName(e.target.value)} aria-label={t("notes.folder.name", "Name")} placeholder={t("notes.folder.name", "Name")} maxLength={200} autoFocus />
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("notes.cancel", "Cancel")}
        </button>
        <button type="submit" className="btn pill primary" disabled={!name.trim() || busy}>
          {action}
        </button>
      </div>
    </form>
  );
}

/** Your folders as a flat list with their depth: the top ("No folder") first. */
function FolderPicker({ title, current, exclude, pick, close }: { title: string; current: string | null; exclude?: string; pick: (folder: string | null) => Promise<void> | void; close: () => void }) {
  const folders = (useFolders() ?? []).filter((f) => f.role === "owner");
  const [chosen, setChosen] = useState<string | null>(current);
  // the folder itself and everything inside it can't be where it goes
  const banned = new Set<string>();
  if (exclude) {
    banned.add(exclude);
    let grew = true;
    while (grew) {
      grew = false;
      for (const f of folders)
        if (f.parent && banned.has(f.parent) && !banned.has(f.id)) {
          banned.add(f.id);
          grew = true;
        }
    }
  }
  const rows: { f: Folder; depth: number }[] = [];
  const walk = (parent: string | null, depth: number) => {
    for (const f of folders.filter((x) => x.parent === parent).sort((a, b) => collate(a.name, b.name))) {
      rows.push({ f, depth });
      walk(f.id, depth + 1);
    }
  };
  walk(null, 0);
  return (
    <>
      <Dialog.Title className="sheet-title">{title}</Dialog.Title>
      <div className="picker-list">
        <button className="picker-row" data-on={chosen === null || undefined} onClick={() => setChosen(null)}>
          <Notes size={20} className="picker-folder" />
          <span>{t("notes.folder.top", "No folder (All notes)")}</span>
          {chosen === null && <Check size={16} />}
        </button>
        {rows.map(({ f, depth }) => (
          <button key={f.id} className="picker-row" style={{ paddingInlineStart: 12 + depth * 20 }} disabled={banned.has(f.id)} data-on={chosen === f.id || undefined} onClick={() => setChosen(f.id)}>
            <FolderIcon size={20} className="picker-folder" />
            <span>{f.name}</span>
            {chosen === f.id && <Check size={16} />}
          </button>
        ))}
      </div>
      <div className="sheet-actions">
        <button className="btn pill" onClick={close}>
          {t("notes.cancel", "Cancel")}
        </button>
        <button
          className="btn pill primary"
          disabled={chosen === current}
          onClick={() => {
            close();
            void pick(chosen);
          }}
        >
          {t("notes.move.action", "Move here")}
        </button>
      </div>
    </>
  );
}

/** The share sheet (the suite's grants: a person or the family, viewer or editor). */
function ShareSheet({ target, id, name, close }: { target: "note" | "folder"; id: string; name: string; close: () => void }) {
  const [grants, setGrants] = useState<Grant[] | null>(null);
  const [people, setPeople] = useState<Person[]>([]);
  const [busy, setBusy] = useState(false);
  const mine = me.get()?.person.sub;
  useEffect(() => {
    api.get<{ grants: Grant[]; people: Person[] }>(`/api/shares/${target}/${id}`).then(
      (r) => {
        setGrants(r.grants);
        setPeople(r.people.filter((p) => p.sub !== mine));
      },
      (e: Error) => {
        toast(e.message);
        dialog.set(null);
      },
    );
  }, [target, id, mine]);
  const nameOf = (g: Grant) => (g.grantee.kind === "family" ? t("notes.share.family", "Everyone in the family") : (people.find((p) => p.sub === g.grantee.sub)?.name ?? g.grantee.sub));
  const has = (kind: string, sub: string) => grants?.some((g) => g.grantee.kind === kind && g.grantee.sub === sub);
  const add = (v: string) => {
    if (!grants || !v) return;
    const grantee = v === "family" ? { kind: "family" as const, sub: "family" } : { kind: "person" as const, sub: v };
    if (!has(grantee.kind, grantee.sub)) setGrants([...grants, { grantee, role: "viewer" }]);
  };
  const save = async () => {
    if (!grants) return;
    setBusy(true);
    try {
      await api.put(`/api/shares/${target}/${id}`, { grants });
      changed();
      toast(grants.length ? t("notes.share.saved", "Sharing saved") : t("notes.share.stopped", "Not shared any more"));
      close();
    } catch (e) {
      toast((e as Error).message);
      setBusy(false);
    }
  };
  const roles = [
    { value: "viewer", label: t("notes.share.viewer", "Can view") },
    { value: "editor", label: t("notes.share.editor", "Can edit") },
  ];
  const choices = [
    ...(has("family", "family") ? [] : [{ value: "family", label: t("notes.share.family", "Everyone in the family"), icon: <Users size={17} /> }]),
    ...people.filter((p) => !has("person", p.sub)).map((p) => ({ value: p.sub, label: `${p.name} (@${p.username})` })),
  ];
  return (
    <>
      <Dialog.Title className="sheet-title">
        {target === "note" ? t("notes.share.title_note", "Share this note") : t("notes.share.title_folder", "Share this folder")} <span className="muted">{name}</span>
      </Dialog.Title>
      <div className="share-body">
        <section className="share-section">
          <h3 className="share-head">
            <Users size={18} /> {t("notes.share.people", "People")}
          </h3>
          <p className="share-note">
            {target === "folder"
              ? t("notes.share.folder_hint", "Everyone you add sees every note and folder inside it. Editors can change them with you, live.")
              : t("notes.share.note_hint", "Editors change the note with you, live; viewers only read it.")}
          </p>
          {!grants ? (
            <div className="activity-skel" />
          ) : (
            <ul className="share-list">
              {grants.map((g, i) => (
                <li key={`${g.grantee.kind}:${g.grantee.sub}`}>
                  <span className="share-avatar" aria-hidden>
                    {g.grantee.kind === "family" ? <Users size={18} /> : initials({ name: nameOf(g) })}
                  </span>
                  <span className="share-who">
                    <strong>
                      <bdi>{nameOf(g)}</bdi>
                    </strong>
                  </span>
                  <Choose
                    look="pill"
                    value={g.role}
                    label={t("notes.share.role", "What they can do")}
                    options={roles}
                    onChange={(role) => setGrants(grants.map((x, j) => (j === i ? { ...x, role: role as Grant["role"] } : x)))}
                  />
                  <button className="icon-btn small" aria-label={t("notes.share.remove", "Stop sharing with {name}", { name: nameOf(g) })} onClick={() => setGrants(grants.filter((_, j) => j !== i))}>
                    <X size={14} />
                  </button>
                </li>
              ))}
              {grants.length === 0 && <li className="share-none">{t("notes.share.none", "Only you can see it.")}</li>}
            </ul>
          )}
          {choices.length > 0 && <Choose look="field" value="" label={t("notes.share.add", "Add")} placeholder={t("notes.share.pick", "Choose someone…")} options={choices} onChange={add} disabled={!grants} />}
        </section>
      </div>
      <div className="sheet-actions">
        <button className="btn pill" onClick={close}>
          {t("notes.cancel", "Cancel")}
        </button>
        <button className="btn pill primary" disabled={!grants || busy} onClick={() => void save()}>
          {t("notes.share.save", "Save")}
        </button>
      </div>
    </>
  );
}

type Format = "keep" | "enex" | "markdown";

/** Notes from elsewhere: a Google Keep Takeout, an Evernote export, Markdown files. */
function ImportSheet({ folder, close }: { folder: string | null; close: () => void }) {
  const [format, setFormat] = useState<Format>("keep");
  const [file, setFile] = useState<File | null>(null);
  const [busy, setBusy] = useState(false);
  const kinds: { id: Format; name: string; hint: string; accept: string }[] = [
    { id: "keep", name: t("notes.import.keep", "Google Keep"), hint: t("notes.import.keep_hint", "The Takeout ZIP (Keep only is enough), or one note's .json."), accept: ".zip,.json" },
    { id: "enex", name: t("notes.import.enex", "Evernote"), hint: t("notes.import.enex_hint", "A notebook exported as .enex."), accept: ".enex,.xml" },
    { id: "markdown", name: t("notes.import.markdown", "Markdown"), hint: t("notes.import.markdown_hint", "A .md file, or a ZIP of folders of them (folders become folders)."), accept: ".md,.markdown,.txt,.zip" },
  ];
  const k = kinds.find((x) => x.id === format)!;
  const go = async () => {
    if (!file) return;
    setBusy(true);
    try {
      const q = new URLSearchParams({ format });
      if (folder) q.set("folder", folder);
      const r = await api.post<{ imported: number; folders: number; notes: string[] }>(`/api/import?${q}`, file, { headers: { "Content-Type": file.type || "application/octet-stream" } });
      changed();
      toast(t("notes.import.done", "Imported {notes}", { notes: noteCount(r.imported) }));
      close();
    } catch (e) {
      toast((e as Error).message);
      setBusy(false);
    }
  };
  return (
    <>
      <Dialog.Title className="sheet-title">{t("notes.import.title", "Import notes")}</Dialog.Title>
      <div className="seg panel import-seg" role="radiogroup">
        {kinds.map((x) => (
          <button key={x.id} role="radio" aria-checked={format === x.id} className={format === x.id ? "on" : ""} onClick={() => (setFormat(x.id), setFile(null))}>
            {x.name}
          </button>
        ))}
      </div>
      <p className="sheet-body">{k.hint}</p>
      <label className="import-drop">
        <Import size={22} />
        <span>{file ? file.name : t("notes.import.choose", "Choose a file")}</span>
        <input type="file" accept={k.accept} hidden onChange={(e) => setFile(e.target.files?.[0] ?? null)} />
      </label>
      <div className="sheet-actions">
        <button className="btn pill" onClick={close}>
          {t("notes.cancel", "Cancel")}
        </button>
        <button className="btn pill primary" disabled={!file || busy} onClick={() => void go()}>
          {busy ? t("notes.import.busy", "Importing…") : t("notes.import.action", "Import")}
        </button>
      </div>
    </>
  );
}
