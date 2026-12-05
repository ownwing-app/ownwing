// The rich-text editor: TipTap on the note's Yjs document (fragment `default`), so typing, other
// people's changes, an offline browser's edits and restored versions all merge the same way. Node
// and mark names are TipTap's own: the server reads them from the document (blocks, search,
// exports). Pictures and files go up to the note's attachments and come back as nodes.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { EditorContent, useEditor, useEditorState, type Editor as TipTap } from "@tiptap/react";
import { Node as TNode, mergeAttributes } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import Collaboration from "@tiptap/extension-collaboration";
import CollaborationCaret from "@tiptap/extension-collaboration-caret";
import Image from "@tiptap/extension-image";
import Placeholder from "@tiptap/extension-placeholder";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { TableKit } from "@tiptap/extension-table";
import { Color, TextStyle } from "@tiptap/extension-text-style";
import * as Popover from "@radix-ui/react-popover";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import type * as Y from "yjs";
import { toast } from "sonner";
import { attachmentUrl, upload } from "./api";
import { bytes } from "./format";
import { Bold, CaretDown, Check, Checklist, Code, Divider, Italic, Link, ListBullets, ListNumbers, Paperclip, Palette, Quote, Redo, Strike, Table, Underline, Undo } from "./icons";
import type { LiveNote } from "./live";
import { dir, t } from "./i18n";

/** A file that isn't a picture, kept beside the note: a chip that downloads it. */
const FileAttachment = TNode.create({
  name: "fileAttachment",
  group: "block",
  atom: true,
  draggable: true,
  addAttributes() {
    return { id: { default: null }, name: { default: "" }, size: { default: 0 }, mime: { default: "" } };
  },
  parseHTML() {
    return [
      {
        tag: "a[data-file]",
        getAttrs: (el) => ({ id: el.getAttribute("data-file"), name: el.getAttribute("data-name") ?? "", size: Number(el.getAttribute("data-size") ?? 0), mime: el.getAttribute("data-mime") ?? "" }),
      },
    ];
  },
  renderHTML({ node, HTMLAttributes }) {
    const { id, name, size, mime } = node.attrs as { id: string; name: string; size: number; mime: string };
    return [
      "a",
      mergeAttributes(HTMLAttributes, { href: attachmentUrl(id), "data-file": id, "data-name": name, "data-size": String(size), "data-mime": mime, class: "file-chip", download: name, contenteditable: "false" }),
      ["span", { class: "file-chip-name" }, name || "file"],
      ["span", { class: "file-chip-size" }, size ? bytes(Number(size)) : ""],
    ];
  },
});

/** The text colours a note offers (the same on the phone). */
export const COLORS = [
  { id: "red", hex: "#E5484D" },
  { id: "orange", hex: "#F2711C" },
  { id: "yellow", hex: "#D69E00" },
  { id: "green", hex: "#30A46C" },
  { id: "blue", hex: "#0B7BEA" },
  { id: "purple", hex: "#8E4EC6" },
  { id: "grey", hex: "#8B8D98" },
] as const;

const colorName = (id: string) =>
  ({
    red: t("notes.color.red", "Red"),
    orange: t("notes.color.orange", "Orange"),
    yellow: t("notes.color.yellow", "Yellow"),
    green: t("notes.color.green", "Green"),
    blue: t("notes.color.blue", "Blue"),
    purple: t("notes.color.purple", "Purple"),
    grey: t("notes.color.grey", "Grey"),
  })[id] ?? id;

/** Uploads files into the note and puts them in at `pos` (pictures as pictures). */
async function insertFiles(editor: TipTap, noteId: string, files: File[], pos?: number) {
  for (const file of files) {
    try {
      const { attachment: a } = await upload(noteId, file);
      const node = a.mime.startsWith("image/") ? { type: "image", attrs: { src: attachmentUrl(a.id), alt: a.name, title: a.name } } : { type: "fileAttachment", attrs: { id: a.id, name: a.name, size: a.size, mime: a.mime } };
      const chain = editor.chain().focus();
      if (pos !== undefined) chain.insertContentAt(pos, node);
      else chain.insertContent(node);
      chain.run();
    } catch (e) {
      toast(t("notes.editor.upload_failed", "{name} couldn't be added: {error}", { name: file.name, error: (e as Error).message }));
    }
  }
}

export function NoteEditor({ noteId, doc, live, editable, user }: { noteId: string; doc: Y.Doc; live: LiveNote; editable: boolean; user: { name: string; color: string } }) {
  const editorRef = useRef<TipTap | null>(null);
  const editor = useEditor(
    {
      editable,
      extensions: [
        StarterKit.configure({ undoRedo: false, heading: { levels: [1, 2, 3] }, link: { openOnClick: false, autolink: true, HTMLAttributes: { rel: "noopener noreferrer", target: "_blank" } } }),
        TextStyle,
        Color,
        TaskList,
        TaskItem.configure({ nested: true }),
        TableKit.configure({ table: { resizable: false } }),
        Image.configure({ inline: false }),
        FileAttachment,
        Placeholder.configure({
          placeholder: ({ pos }) => (pos === 0 ? t("notes.editor.title_placeholder", "Title") : t("notes.editor.placeholder", "Write something, or drop a picture…")),
        }),
        Collaboration.configure({ document: doc, field: "default" }),
        CollaborationCaret.configure({ provider: live, user }),
      ],
      editorProps: {
        attributes: { class: "note-body", spellcheck: "true", "aria-label": t("notes.editor.label", "Note") },
        handleDrop: (_view, event, _slice, moved) => {
          const files = [...(event.dataTransfer?.files ?? [])];
          if (moved || !files.length || !editorRef.current) return false;
          event.preventDefault();
          const at = editorRef.current.view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
          void insertFiles(editorRef.current, noteId, files, at);
          return true;
        },
        handlePaste: (_view, event) => {
          const files = [...(event.clipboardData?.files ?? [])];
          if (!files.length || !editorRef.current) return false;
          event.preventDefault();
          void insertFiles(editorRef.current, noteId, files);
          return true;
        },
      },
    },
    [doc, live],
  );
  useEffect(() => {
    editorRef.current = editor;
  }, [editor]);
  useEffect(() => {
    editor?.setEditable(editable);
  }, [editor, editable]);
  useEffect(() => {
    if (editor && !editor.isDestroyed) editor.commands.updateUser(user);
  }, [editor, user]);
  if (!editor) return null;
  return (
    <div className="editor">
      {editable && <Toolbar editor={editor} noteId={noteId} />}
      <EditorContent editor={editor} className="note-content" />
    </div>
  );
}

function Tool({ on, label, onClick, children, disabled }: { on?: boolean; label: string; onClick: () => void; children: ReactNode; disabled?: boolean }) {
  return (
    <button
      type="button"
      className="tb-btn"
      aria-pressed={on}
      aria-label={label}
      title={label}
      disabled={disabled}
      onMouseDown={(e) => e.preventDefault()}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function Toolbar({ editor, noteId }: { editor: TipTap; noteId: string }) {
  const s = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      h: [1, 2, 3].find((level) => e.isActive("heading", { level })) ?? 0,
      bold: e.isActive("bold"),
      italic: e.isActive("italic"),
      underline: e.isActive("underline"),
      strike: e.isActive("strike"),
      code: e.isActive("code"),
      bullet: e.isActive("bulletList"),
      ordered: e.isActive("orderedList"),
      task: e.isActive("taskList"),
      quote: e.isActive("blockquote"),
      codeBlock: e.isActive("codeBlock"),
      link: e.isActive("link"),
      table: e.isActive("table"),
      color: (e.getAttributes("textStyle").color as string | undefined) ?? null,
      undo: e.can().undo(),
      redo: e.can().redo(),
    }),
  });
  const file = useRef<HTMLInputElement>(null);
  const styleNames = [t("notes.editor.body", "Body"), t("notes.editor.title_style", "Title"), t("notes.editor.heading", "Heading"), t("notes.editor.subheading", "Subheading")];
  const styleName = styleNames[s.h];
  const c = () => editor.chain().focus();
  return (
    <div className="toolbar panel" role="toolbar" aria-label={t("notes.editor.toolbar", "Formatting")}>
      <Tool label={t("notes.editor.undo", "Undo")} onClick={() => c().undo().run()} disabled={!s.undo}>
        <Undo size={18} />
      </Tool>
      <Tool label={t("notes.editor.redo", "Redo")} onClick={() => c().redo().run()} disabled={!s.redo}>
        <Redo size={18} />
      </Tool>
      <span className="tb-sep" />
      <Dropdown.Root dir={dir()} modal={false}>
        <Dropdown.Trigger asChild>
          <button type="button" className="tb-style" aria-label={t("notes.editor.style", "Text style: {style}", { style: styleName })} onMouseDown={(e) => e.preventDefault()}>
            {styleName} <CaretDown size={13} />
          </button>
        </Dropdown.Trigger>
        <Dropdown.Portal>
          <Dropdown.Content className="menu" align="start" sideOffset={6} collisionPadding={12} onCloseAutoFocus={(e) => e.preventDefault()}>
            {([0, 1, 2, 3] as const).map((level) => (
              <Dropdown.Item key={level} className={`menu-item${level ? ` tb-h${level}` : ""}`} onSelect={() => (level ? c().toggleHeading({ level }).run() : c().setParagraph().run())}>
                <span className="menu-grow">{styleNames[level]}</span>
                <span className="menu-check">{s.h === level && <Check size={15} weight="bold" />}</span>
              </Dropdown.Item>
            ))}
          </Dropdown.Content>
        </Dropdown.Portal>
      </Dropdown.Root>
      <span className="tb-sep" />
      <Tool on={s.bold} label={t("notes.editor.bold", "Bold")} onClick={() => c().toggleBold().run()}>
        <Bold size={18} />
      </Tool>
      <Tool on={s.italic} label={t("notes.editor.italic", "Italic")} onClick={() => c().toggleItalic().run()}>
        <Italic size={18} />
      </Tool>
      <Tool on={s.underline} label={t("notes.editor.underline", "Underline")} onClick={() => c().toggleUnderline().run()}>
        <Underline size={18} />
      </Tool>
      <Tool on={s.strike} label={t("notes.editor.strike", "Strikethrough")} onClick={() => c().toggleStrike().run()}>
        <Strike size={18} />
      </Tool>
      <ColorPicker editor={editor} current={s.color} />
      <LinkPicker editor={editor} on={s.link} />
      <span className="tb-sep" />
      <Tool on={s.bullet} label={t("notes.editor.bullets", "Bulleted list")} onClick={() => c().toggleBulletList().run()}>
        <ListBullets size={18} />
      </Tool>
      <Tool on={s.ordered} label={t("notes.editor.numbers", "Numbered list")} onClick={() => c().toggleOrderedList().run()}>
        <ListNumbers size={18} />
      </Tool>
      <Tool on={s.task} label={t("notes.editor.checklist", "Checklist")} onClick={() => c().toggleTaskList().run()}>
        <Checklist size={18} />
      </Tool>
      <span className="tb-sep" />
      <Tool on={s.quote} label={t("notes.editor.quote", "Quote")} onClick={() => c().toggleBlockquote().run()}>
        <Quote size={18} />
      </Tool>
      <Tool on={s.codeBlock} label={t("notes.editor.code", "Code")} onClick={() => c().toggleCodeBlock().run()}>
        <Code size={18} />
      </Tool>
      <Tool on={s.table} label={s.table ? t("notes.editor.table_delete", "Delete the table") : t("notes.editor.table", "Table")} onClick={() => (s.table ? c().deleteTable().run() : c().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run())}>
        <Table size={18} />
      </Tool>
      <Tool label={t("notes.editor.divider", "Divider")} onClick={() => c().setHorizontalRule().run()}>
        <Divider size={18} />
      </Tool>
      <Tool label={t("notes.editor.attach", "Add a picture or a file")} onClick={() => file.current?.click()}>
        <Paperclip size={18} />
      </Tool>
      <input
        ref={file}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          const files = [...(e.target.files ?? [])];
          e.target.value = "";
          if (files.length) void insertFiles(editor, noteId, files);
        }}
      />
      {s.table && (
        <>
          <span className="tb-sep" />
          <button type="button" className="tb-text" onMouseDown={(e) => e.preventDefault()} onClick={() => c().addRowAfter().run()}>
            {t("notes.editor.row_add", "+ Row")}
          </button>
          <button type="button" className="tb-text" onMouseDown={(e) => e.preventDefault()} onClick={() => c().addColumnAfter().run()}>
            {t("notes.editor.col_add", "+ Column")}
          </button>
          <button type="button" className="tb-text" onMouseDown={(e) => e.preventDefault()} onClick={() => c().deleteRow().run()}>
            {t("notes.editor.row_delete", "− Row")}
          </button>
          <button type="button" className="tb-text" onMouseDown={(e) => e.preventDefault()} onClick={() => c().deleteColumn().run()}>
            {t("notes.editor.col_delete", "− Column")}
          </button>
        </>
      )}
    </div>
  );
}

function ColorPicker({ editor, current }: { editor: TipTap; current: string | null }) {
  const [open, setOpen] = useState(false);
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button type="button" className="tb-btn" aria-label={t("notes.editor.color", "Text colour")} title={t("notes.editor.color", "Text colour")} onMouseDown={(e) => e.preventDefault()}>
          <Palette size={18} style={current ? { color: current } : undefined} />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="menu swatch-pop" sideOffset={6} collisionPadding={12} onOpenAutoFocus={(e) => e.preventDefault()} onCloseAutoFocus={(e) => e.preventDefault()}>
          <div className="swatches">
            <button
              className={`swatch none${current ? "" : " on"}`}
              aria-label={t("notes.color.default", "Default colour")}
              title={t("notes.color.default", "Default colour")}
              onClick={() => {
                editor.chain().focus().unsetColor().run();
                setOpen(false);
              }}
            >
              A
            </button>
            {COLORS.map((col) => (
              <button
                key={col.id}
                className={`swatch${current?.toLowerCase() === col.hex.toLowerCase() ? " on" : ""}`}
                style={{ background: col.hex }}
                aria-label={colorName(col.id)}
                title={colorName(col.id)}
                onClick={() => {
                  editor.chain().focus().setColor(col.hex).run();
                  setOpen(false);
                }}
              />
            ))}
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

function LinkPicker({ editor, on }: { editor: TipTap; on: boolean }) {
  const [open, setOpen] = useState(false);
  const [href, setHref] = useState("");
  return (
    <Popover.Root
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) setHref((editor.getAttributes("link").href as string | undefined) ?? "");
      }}
    >
      <Popover.Trigger asChild>
        <button type="button" className="tb-btn" aria-pressed={on} aria-label={t("notes.editor.link", "Link")} title={t("notes.editor.link", "Link")} onMouseDown={(e) => e.preventDefault()}>
          <Link size={18} />
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="menu link-pop" sideOffset={6} collisionPadding={12} onCloseAutoFocus={(e) => e.preventDefault()}>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const v = href.trim();
              const url = v && !/^[a-z][a-z0-9+.-]*:/i.test(v) ? `https://${v}` : v;
              if (url && !/^(https?|mailto|tel):/i.test(url)) return;
              const chain = editor.chain().focus().extendMarkRange("link");
              (url ? chain.setLink({ href: url }) : chain.unsetLink()).run();
              setOpen(false);
            }}
          >
            <input className="field" value={href} onChange={(e) => setHref(e.target.value)} placeholder="https://" aria-label={t("notes.editor.link_address", "Address")} autoFocus inputMode="url" />
            <div className="sheet-actions">
              {on && (
                <button
                  type="button"
                  className="btn pill"
                  onClick={() => {
                    editor.chain().focus().extendMarkRange("link").unsetLink().run();
                    setOpen(false);
                  }}
                >
                  {t("notes.editor.link_remove", "Remove")}
                </button>
              )}
              <button type="submit" className="btn pill primary">
                {t("notes.editor.link_apply", "Apply")}
              </button>
            </div>
          </form>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
