// Every dialog: new folder, rename, move or copy (a folder picker), confirm, colour and emoji, and
// the keyboard shortcuts. One at a time, from the `dialog` store.
import { useEffect, useRef, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import type { Crumb, Node } from "./api";
import * as act from "./actions";
import { FOLDER_COLORS } from "./filelook";
import { toast } from "sonner";
import { CaretRight, Check, Folder, FolderAdd, Lock, X } from "./icons";
import { navigate } from "./router";
import { subfolders } from "./store";
import { dialog, here, type Dialog as D } from "./ui";
import { t } from "./i18n";
import { SLOT, slot } from "./i18n/slot";
import { itemCount } from "./format";

export function Dialogs() {
  const d = dialog.use();
  const close = () => dialog.set(null);
  return (
    <Dialog.Root open={!!d} onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content
          className={`sheet panel${d?.kind === "move" || d?.kind === "new-folder" ? " wide" : ""}${d?.kind === "shortcuts" ? " wide" : ""}`}
          data-overlay-open
          aria-describedby={undefined}
        >
          {d && <Body d={d} close={close} />}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function Body({ d, close }: { d: D; close: () => void }) {
  switch (d.kind) {
    case "new-folder":
      return <NewFolder start={d.parent} close={close} />;
    case "rename":
      return (
        <NameForm
          title={t("files.rename.title", "{kind, select, folder {Rename folder} other {Rename file}}", { kind: d.node.folder ? "folder" : "file" })}
          initial={d.node.name}
          stem={!d.node.folder}
          action={t("files.rename", "Rename")}
          close={close}
          submit={(name) => act.rename(d.node, name)}
        />
      );
    case "confirm":
      return (
        <>
          <Dialog.Title className="sheet-title">{d.title}</Dialog.Title>
          <p className="sheet-body">{d.body}</p>
          <div className="sheet-actions">
            <button className="btn pill" onClick={close}>
              {t("files.cancel", "Cancel")}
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
      return <MovePicker nodes={d.nodes} copy={d.copy} close={close} />;
    case "decorate":
      return <Decorate node={d.node} close={close} />;
    case "shortcuts":
      return <Shortcuts close={close} />;
  }
}

function NameForm({
  title,
  initial,
  action,
  stem,
  close,
  submit,
}: {
  title: string;
  initial: string;
  action: string;
  stem?: boolean;
  close: () => void;
  submit: (name: string) => Promise<boolean>;
}) {
  const [name, setName] = useState(initial);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const el = input.current;
    if (!el) return;
    el.focus();
    // the name without its extension is selected, as in Finder
    const dot = stem ? initial.lastIndexOf(".") : -1;
    el.setSelectionRange(0, dot > 0 ? dot : initial.length);
  }, [initial, stem]);
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        const v = name.trim();
        if (!v) return;
        setBusy(true);
        const ok = await submit(v);
        setBusy(false);
        if (ok) close();
      }}
    >
      <Dialog.Title className="sheet-title">{title}</Dialog.Title>
      <input ref={input} className="field" value={name} onChange={(e) => setName(e.target.value)} maxLength={255} spellCheck={false} aria-label={t("files.name", "Name")} dir="auto" />
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("files.cancel", "Cancel")}
        </button>
        <button className="btn pill primary" disabled={busy || !name.trim()}>
          {action}
        </button>
      </div>
    </form>
  );
}

/** Browsing folders to choose one, as Move to… and New folder do: My Drive and down. */
function usePicker(start: number) {
  const [at, setAt] = useState(start);
  const [path, setPath] = useState<Crumb[]>([]);
  const [list, setList] = useState<{ at: number; tick: number; folder: Node; items: Node[] } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  // what is shown belongs to the folder asked for, or it is still loading
  const ready = list && list.at === at && list.tick === tick ? list : null;
  useEffect(() => {
    let live = true;
    subfolders(at).then(
      (l) => {
        if (!live) return;
        setList({ at, tick, folder: l.folder, items: l.items });
        setPath(l.path);
        setErr(null);
      },
      (e) => live && setErr((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [at, tick]);
  return {
    at,
    setAt,
    path,
    err,
    items: ready?.items ?? null,
    /** Files only reads this folder (a read-only app folder): nothing can go in */
    readonly: !!ready?.folder.readonly,
    name: path[path.length - 1]?.name ?? t("files.my_drive", "My Drive"),
    reload: () => setTick((t) => t + 1),
  };
}
type Picker = ReturnType<typeof usePicker>;

/** The picker's path and the folders in the one chosen; a click goes into a folder. */
function PickerView({ p, skip }: { p: Picker; skip?: Set<number> }) {
  return (
    <>
      <nav className="picker-crumbs" aria-label={t("files.folder", "Folder")}>
        {p.path.map((c, i) => (
          <span key={c.id}>
            {i > 0 && <CaretRight size={13} className="muted" />}
            <button type="button" className={i === p.path.length - 1 ? "on" : ""} onClick={() => p.setAt(c.id)}>
              {c.name}
            </button>
          </span>
        ))}
      </nav>
      <div className="picker-list" role="listbox" aria-label={t("files.folders", "Folders")}>
        {p.err && <p className="muted pad">{p.err}</p>}
        {!p.items && !p.err && <div className="picker-skel" />}
        {p.items?.length === 0 && <p className="muted pad">{t("files.picker.empty", "No folders in here.")}</p>}
        {p.items?.map((f) => (
          <button
            type="button"
            key={f.id}
            className="picker-row"
            disabled={skip?.has(f.id) || f.readonly}
            title={f.readonly ? t("files.picker.managed", "Managed by its app: nothing can go in here from Files") : undefined}
            onClick={() => p.setAt(f.id)}
            role="option"
            aria-selected={false}
          >
            <Folder size={19} weight="fill" className="picker-folder" />
            <bdi>{f.name}</bdi>
            {f.readonly ? <Lock size={15} className="muted" /> : <CaretRight size={15} className="muted" />}
          </button>
        ))}
      </div>
    </>
  );
}

/** Choose a folder: My Drive and down, a new folder on the way if needed. */
function MovePicker({ nodes, copy, close }: { nodes: Node[]; copy: boolean; close: () => void }) {
  const p = usePicker(nodes.length === 1 && nodes[0].parent ? nodes[0].parent : 1);
  const moving = new Set(nodes.map((n) => n.id));
  const inside = p.path.some((c) => moving.has(c.id));
  const already = !copy && nodes.every((n) => n.parent === p.at);
  return (
    <>
      <Dialog.Title className="sheet-title">
        {copy ? t("files.copy_in", "Make a copy in…") : t("files.move_to", "Move to…")} <span className="muted">{nodes.length === 1 ? nodes[0].name : itemCount(nodes.length)}</span>
      </Dialog.Title>
      <PickerView p={p} skip={moving} />
      <div className="sheet-actions spread">
        <button
          className="btn pill"
          disabled={p.readonly}
          onClick={async () => {
            const n = await act.createFolder(p.at, t("files.folder.new_name", "New folder"));
            if (n) {
              p.reload();
              p.setAt(n.id);
            }
          }}
        >
          <FolderAdd size={17} /> {t("files.action.new_folder", "New folder")}
        </button>
        <span className="grow" />
        <button className="btn pill" onClick={close}>
          {t("files.cancel", "Cancel")}
        </button>
        <button
          className="btn pill primary"
          disabled={inside || already || !p.items || p.readonly}
          title={
            inside
              ? t("files.move.inside", "A folder can't go inside itself")
              : already
                ? t("files.move.already", "Already here")
                : p.readonly
                  ? t("files.managed_by_its_app", "Managed by its app")
                  : undefined
          }
          onClick={() => {
            close();
            void (copy ? act.copyTo(nodes, p.at) : act.moveTo(nodes, p.at));
          }}
        >
          {t("files.move.confirm", "{copy, select, yes {Copy to {name}} other {Move to {name}}}", { copy: copy ? "yes" : "no", name: p.name })}
        </button>
      </div>
    </>
  );
}

/** A new folder: its name, and where it goes, chosen like Move to… (starting from the folder on
 *  screen, or My Drive from Home, Recent, Starred and search). */
function NewFolder({ start, close }: { start?: number; close: () => void }) {
  const h = here.get();
  const from = start ?? h?.id ?? 1;
  const p = usePicker(h?.id === from && h.readonly ? 1 : from);
  const [name, setName] = useState(t("files.folder.untitled", "Untitled folder"));
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  const blocked = p.readonly || !p.items;
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        const v = name.trim();
        if (!v || blocked) return;
        setBusy(true);
        const to = p.at;
        const where = p.name;
        const n = await act.createFolder(to, v);
        setBusy(false);
        if (!n) return;
        close();
        // made somewhere other than the folder on screen: say where, with a way there
        if (here.get()?.id !== to) toast.success(t("files.toast.made_in", 'Made "{name}" in {where}', { name: n.name, where }), { action: { label: t("files.open", "Open" /* verb */), onClick: () => navigate(`/drive/${n.id}`) } });
      }}
    >
      <Dialog.Title className="sheet-title">{t("files.action.new_folder", "New folder")}</Dialog.Title>
      <input ref={input} className="field" value={name} onChange={(e) => setName(e.target.value)} maxLength={255} spellCheck={false} aria-label={t("files.name", "Name")} dir="auto" />
      <p className="picker-label">{t("files.picker.where", "Where")}</p>
      <PickerView p={p} />
      <div className="sheet-actions">
        <button type="button" className="btn pill" onClick={close}>
          {t("files.cancel", "Cancel")}
        </button>
        <button className="btn pill primary" disabled={busy || !name.trim() || blocked} title={p.readonly ? t("files.managed_by_its_app", "Managed by its app") : undefined}>
          {t("files.new_folder.create", "Create in {name}", { name: p.name })}
        </button>
      </div>
    </form>
  );
}

const EMOJI = ["📁", "📄", "📷", "🎬", "🎵", "💼", "🏠", "🧾", "💶", "🏦", "✈️", "🎓", "🩺", "🚗", "👶", "❤️", "⭐", "🔒", "🗂️", "📦", "🛠️", "🎨", "📚", "🌍"];

function Decorate({ node: start, close }: { node: Node; close: () => void }) {
  const [look, setLook] = useState({ color: start.color, emoji: start.emoji });
  const node = { ...start, ...look };
  const set = (change: { color?: string | null; emoji?: string | null }) => {
    setLook((l) => ({ ...l, ...("color" in change ? { color: change.color ?? undefined } : {}), ...("emoji" in change ? { emoji: change.emoji ?? undefined } : {}) }));
    void act.decorate(start, change);
  };
  return (
    <>
      <Dialog.Title className="sheet-title">{t("files.decorate.title", "Colour and emoji")}</Dialog.Title>
      <p className="sheet-body">
        {slot(t("files.decorate.note", "For {name}: shown in Files only, the folder on your server keeps its name.", { name: SLOT }), <strong>
            <bdi>{node.name}</bdi>
          </strong>)}
      </p>
      <div className="swatches" role="radiogroup" aria-label={t("files.decorate.colour", "Colour")}>
        <button className={`swatch none${!node.color ? " on" : ""}`} onClick={() => set({ color: null })} aria-label={t("files.decorate.no_colour", "No colour")} role="radio" aria-checked={!node.color}>
          {!node.color && <Check size={14} weight="bold" />}
        </button>
        {Object.entries(FOLDER_COLORS).map(([c, h]) => (
          <button
            key={c}
            className={`swatch${node.color === c ? " on" : ""}`}
            style={{ background: h < 0 ? "oklch(0.6 0.01 285)" : `oklch(0.66 0.15 ${h})` }}
            onClick={() => set({ color: c })}
            aria-label={colourName(c)}
            role="radio"
            aria-checked={node.color === c}
          >
            {node.color === c && <Check size={14} weight="bold" />}
          </button>
        ))}
      </div>
      <div className="emoji-grid" role="radiogroup" aria-label={t("files.decorate.emoji", "Emoji")}>
        <button className={`emoji${!node.emoji ? " on" : ""}`} onClick={() => set({ emoji: null })} aria-label={t("files.decorate.no_emoji", "No emoji")}>
          <X size={16} />
        </button>
        {EMOJI.map((e) => (
          <button key={e} className={`emoji${node.emoji === e ? " on" : ""}`} onClick={() => set({ emoji: e })} aria-label={e}>
            {e}
          </button>
        ))}
      </div>
      <div className="sheet-actions">
        <button className="btn pill primary" onClick={close}>
          {t("files.done", "Done")}
        </button>
      </div>
    </>
  );
}

/** A colour's name, for assistive technology. */
function colourName(c: string): string {
  const names: Record<string, string> = {
    red: t("files.colour.red", "Red"),
    orange: t("files.colour.orange", "Orange"),
    yellow: t("files.colour.yellow", "Yellow"),
    green: t("files.colour.green", "Green"),
    teal: t("files.colour.teal", "Teal"),
    blue: t("files.colour.blue", "Blue"),
    iris: t("files.colour.iris", "Iris"),
    pink: t("files.colour.pink", "Pink"),
    grey: t("files.colour.grey", "Grey"),
  };
  return names[c] ?? c;
}

/** The shortcuts, keys first. The words "then" and "or" between keys are written in the page's language. */
export const shortcuts = (): [string, string][] => [
  ["/", t("files.keys.search", "Search")],
  ["N", t("files.action.new_folder", "New folder")],
  ["U", t("files.action.upload_files", "Upload files")],
  ["Space", t("files.keys.quick_look", "Quick look")],
  ["Enter", t("files.open", "Open" /* verb */)],
  ["↑ ↓ ← →", t("files.keys.move", "Move through the items (Shift extends)")],
  ["⌘A", t("files.keys.select_all", "Select everything")],
  ["F2 or R", t("files.rename", "Rename")],
  ["S", t("files.keys.star", "Star or unstar")],
  ["I", t("files.details", "Details")],
  ["⌘C ⌘X ⌘V", t("files.keys.clipboard", "Copy, cut and paste into another folder")],
  ["⌫", t("files.keys.trash", "Move to the trash")],
  ["G then H · D · R · S · T", t("files.keys.go", "Go to Home, My Drive, Recent, Starred, Trash")],
  ["G then A · U", t("files.keys.go_ai", "Go to Ask, Tidy up")],
  ["V", t("files.keys.view", "Grid or list")],
  ["⌘\\", t("files.keys.sidebar", "Show or hide the sidebar")],
  ["Esc", t("files.keys.escape", "Clear the selection, close")],
  ["?", t("files.keys.help", "These shortcuts")],
];

const keyWord = (x: string) => (x === "then" ? t("files.keys.then", "then") : x === "or" ? t("files.keys.or", "or") : x);

function Shortcuts({ close }: { close: () => void }) {
  return (
    <>
      <Dialog.Title className="sheet-title">{t("files.menu.shortcuts", "Keyboard shortcuts")}</Dialog.Title>
      <dl className="keys">
        {shortcuts().map(([k, what]) => (
          <div key={k}>
            <dt>
              {k.split(" ").map((x, i) =>
                x === "then" || x === "or" || x === "·" ? (
                  <span key={i} className="muted">
                    {" "}
                    {keyWord(x)}{" "}
                  </span>
                ) : (
                  <kbd key={i}>{x}</kbd>
                ),
              )}
            </dt>
            <dd>{what}</dd>
          </div>
        ))}
      </dl>
      <div className="sheet-actions">
        <button className="btn pill primary" onClick={close}>
          {t("files.done", "Done")}
        </button>
      </div>
    </>
  );
}

export function CloseX() {
  return (
    <Dialog.Close className="round icon-btn sheet-x" aria-label={t("files.close", "Close")}>
      <X size={18} weight="bold" />
    </Dialog.Close>
  );
}
