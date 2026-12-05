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

export function Modal({ open, onClose, className, labelledBy, style, children }: { open: boolean; onClose: () => void; className?: string; labelledBy?: string; style?: React.CSSProperties; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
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
      onPointerDown={(e) => e.stopPropagation()}
      onPointerUp={(e) => e.stopPropagation()}
      onContextMenu={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        if (e.target === e.currentTarget) onClose();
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
