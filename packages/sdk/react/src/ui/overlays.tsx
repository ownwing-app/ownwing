// Sheets, alerts and the renderer's own dialogs (confirm), on the browser's <dialog>: focus stays
// inside, Escape closes, the page behind is inert (packages/contracts/ui/README.md § 4.3).
import { useEffect, useId, useRef, type ReactNode } from "react";
import type { Block, ToolbarItem } from "@ownwing/sdk/ui";
import { str } from "@ownwing/sdk/ui";
import { truthyJson } from "../runtime/values.ts";
import { Frame, useRun } from "./frame.tsx";
import { Slot, register, type BlockProps } from "./block.tsx";
import { useEval } from "./context.tsx";
import { Icon } from "./icons.tsx";
import { Toolbar } from "./toolbar.tsx";
import { t } from "../i18n/index.ts";

// The open modal dialogs, in the order they were shown (the browser's top layer): the last one is in front, and
// everything outside it is inert. The shell keeps its toasts inside it, so a toast shows, and its button works, over
// every presentation (a sheet, a full-screen or ambient screen, an alert).
const shown: HTMLDialogElement[] = [];
const watchers = new Set<() => void>();
function changed() {
  for (const f of watchers) f();
}
function forget(d: HTMLDialogElement) {
  const i = shown.indexOf(d);
  if (i < 0) return;
  shown.splice(i, 1);
  changed();
}
/** The modal dialog in front, or null. */
export function frontModal(): HTMLDialogElement | null {
  return shown[shown.length - 1] ?? null;
}
/** Called whenever the dialog in front changes. */
export function watchModals(f: () => void): () => void {
  watchers.add(f);
  return () => void watchers.delete(f);
}

export function Modal({ open, onClose, className, labelledBy, style, children }: { open: boolean; onClose: () => void; className?: string; labelledBy?: string; style?: React.CSSProperties; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  // where the press that ends in a click began: on the backdrop, inside, or before this dialog was here. A finger's tap
  // acts when it lifts, so the click the browser sends right after lands on whatever that tap has just opened.
  const press = useRef<"backdrop" | "inside" | null>(null);
  const shownAt = useRef(0);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) {
      press.current = null;
      shownAt.current = performance.now();
      d.showModal();
      forget(d);
      shown.push(d);
      changed();
    }
    if (!open && d.open) d.close();
    if (!open) forget(d);
  }, [open]);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    const closed = () => forget(d);
    d.addEventListener("close", closed);
    return () => {
      d.removeEventListener("close", closed);
      forget(d);
    };
  }, []);
  return (
    <dialog
      ref={ref}
      className={`ow-dialog ${className ?? ""}`}
      aria-labelledby={labelledBy}
      style={style}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onPointerDownCapture={(e) => void (press.current = e.target === e.currentTarget ? "backdrop" : "inside")}
      onPointerDown={(e) => e.stopPropagation()}
      onPointerUp={(e) => e.stopPropagation()}
      onContextMenu={(e) => e.stopPropagation()}
      onClickCapture={(e) => {
        // the opening tap's own click (a keyboard's has detail 0)
        if (press.current || !e.detail || performance.now() - shownAt.current > 500) return;
        e.preventDefault();
        e.stopPropagation();
      }}
      onClick={(e) => {
        e.stopPropagation();
        if (e.target === e.currentTarget && press.current === "backdrop") onClose();
      }}
    >
      {open ? children : null}
    </dialog>
  );
}

function Sheet({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const id = useId();
  const open = truthyJson(x.val(block.presented));
  const detents = (block.detents as string[] | undefined) ?? ["large"];
  const title = block.title === undefined ? "" : str(x.val(block.title));
  return (
    <Modal open={open} onClose={() => void run(block.onDismiss)} className={`ow-sheet${detents.length === 1 && detents[0] === "medium" ? " is-medium" : ""}`} labelledBy={title ? id : undefined}>
      <div className="ow-sheet-bar">
        <button type="button" className="ow-tool is-icon" aria-label={t("ui.close", "Close")} onClick={() => void run(block.onDismiss)}><Icon name="close" size={22} /></button>
        <h2 id={id} className="ow-sheet-title">{title}</h2>
        <Toolbar items={block.toolbar as ToolbarItem[] | undefined} />
      </div>
      <div className="ow-sheet-body">
        <Slot block={block.body as Block} />
      </div>
    </Modal>
  );
}

function Alert({ block }: BlockProps) {
  const x = useEval();
  const run = useRun();
  const id = useId();
  const open = truthyJson(x.val(block.presented));
  const buttons = (block.buttons as { label: string; role?: string; action?: unknown }[] | undefined) ?? [{ label: t("ui.ok", "OK") }];
  return (
    <Frame block={block} className="ow-alert-anchor">
      <Modal open={open} onClose={() => void run(block.onDismiss)} className="ow-alert" labelledBy={id}>
        <h2 id={id} className="ow-alert-title">{str(x.val(block.title))}</h2>
        {block.message !== undefined ? <p className="ow-alert-msg">{str(x.val(block.message))}</p> : null}
        <div className="ow-alert-buttons">
          {buttons.map((b, i) => (
            <button key={i} type="button" className={`ow-btn ${b.role === "destructive" ? "is-destructive" : b.role === "cancel" ? "is-secondary" : "is-primary"}`} onClick={async () => { if (b.action) await run(b.action); await run(block.onDismiss); }}>
              {str(x.val(b.label))}
            </button>
          ))}
        </div>
      </Modal>
    </Frame>
  );
}

register({ sheet: Sheet, alert: Alert });
