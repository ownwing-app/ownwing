// Text, Markdown and code edited in place (P3), with CodeMirror 6 (bundled, loaded only when
// someone edits). Saving writes the file over itself on the server, which keeps what it had as an
// earlier version; if the file changed since it was opened, the server says so (409) and nothing is
// lost: the text stays here to copy.
import { useEffect, useRef, useState } from "react";
import { basicSetup, EditorView } from "codemirror";
import { keymap } from "@codemirror/view";
import { markdown } from "@codemirror/lang-markdown";
import { toast } from "sonner";
import { ApiError, saveText, type Node } from "./api";
import { patchNode } from "./store";
import { t } from "./i18n";

const look = EditorView.theme(
  {
    "&": { height: "100%", color: "var(--dark-ink)", backgroundColor: "transparent", fontSize: "13.5px" },
    ".cm-content": { fontFamily: 'ui-monospace, "SF Mono", Menlo, monospace', padding: "16px 0", caretColor: "var(--dark-ink)" },
    ".cm-gutters": { backgroundColor: "transparent", color: "var(--dark-ink-2)", border: "none" },
    ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "oklch(1 0 0 / .05)" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { backgroundColor: "oklch(0.6 0.12 275 / .45) !important" },
    "&.cm-focused": { outline: "none" },
    ".cm-cursor": { borderLeftColor: "var(--dark-ink)" },
  },
  { dark: true },
);

export default function TextEditor({ node, text, onDone }: { node: Node; text: string; onDone: (saved: Node | null) => void }) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const save = useRef<() => void>(() => {});
  const doSave = () => {
    const v = view.current;
    if (!v || saving) return;
    setSaving(true);
    saveText(node, v.state.doc.toString()).then(
      (r) => {
        setSaving(false);
        setDirty(false);
        toast(t("files.edit.saved", "Saved. The earlier text is kept in Versions."));
        patchNode(r.node.id, r.node);
        onDone(r.node);
      },
      (e) => {
        setSaving(false);
        toast.error(e instanceof ApiError ? e.message : t("files.edit.failed", "Couldn't save. Your text is still here."));
      },
    );
  };
  useEffect(() => {
    save.current = doSave;
  });
  useEffect(() => {
    if (!host.current) return;
    const md = /\.(md|markdown)$/i.test(node.name);
    const v = new EditorView({
      parent: host.current,
      doc: text,
      extensions: [
        basicSetup,
        EditorView.lineWrapping,
        look,
        ...(md ? [markdown()] : []),
        keymap.of([{ key: "Mod-s", preventDefault: true, run: () => (save.current(), true) }]),
        EditorView.updateListener.of((u) => u.docChanged && setDirty(true)),
      ],
    });
    view.current = v;
    v.focus();
    return () => {
      v.destroy();
      view.current = null;
    };
  }, [node.name, text]);
  // leaving with unsaved text asks first
  useEffect(() => {
    if (!dirty) return;
    const on = (e: BeforeUnloadEvent) => e.preventDefault();
    addEventListener("beforeunload", on);
    return () => removeEventListener("beforeunload", on);
  }, [dirty]);
  const cancel = () => {
    if (dirty && !confirm(t("files.edit.discard", "Leave without saving your changes?"))) return;
    onDone(null);
  };
  return (
    <div className="v-edit">
      <div className="v-edit-bar">
        <span className="v-edit-state" aria-live="polite">
          {saving ? t("files.edit.saving", "Saving…") : dirty ? t("files.edit.unsaved", "Not saved yet") : t("files.edit.editing", "Editing")}
        </span>
        <button className="v-pill ghost" onClick={cancel}>
          {t("files.edit.done", "Done")}
        </button>
        <button className="v-pill" onClick={() => save.current()} disabled={!dirty || saving} title={t("files.edit.save_key", "Save (⌘S)")}>
          {t("files.edit.save", "Save")}
        </button>
      </div>
      <div className="v-edit-host" ref={host} />
    </div>
  );
}
