// Small shared states and the one dialog host: any screen opens a sheet with openDialog(render), or
// asks a question with ask() and awaits the answer (a confirmation, "This event / All events").
import { useSyncExternalStore, type ReactNode } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { t } from "./i18n";

export function store<T>(initial: T) {
  let value = initial;
  const ls = new Set<() => void>();
  return {
    get: () => value,
    set: (v: T) => {
      value = v;
      ls.forEach((l) => l());
    },
    use: () =>
      useSyncExternalStore(
        (l) => {
          ls.add(l);
          return () => ls.delete(l);
        },
        () => value,
      ),
  };
}

/** Nothing here: a bird on the sheet, a line. */
export function Empty({ bird = "owen", title, text, children }: { bird?: "owen" | "owen-think" | "owen-cheer"; title: string; text?: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <div className="empty-art" aria-hidden>
        <img src={`/flock/${bird}.svg`} alt="" />
      </div>
      <strong>{title}</strong>
      {text && <p>{text}</p>}
      {children && <div className="empty-actions">{children}</div>}
    </div>
  );
}

type Render = (close: () => void) => ReactNode;
const open = store<{ render: Render; title: string; wide?: boolean; onClose?: () => void } | null>(null);

export const closeDialog = () => {
  const cur = open.get();
  open.set(null);
  cur?.onClose?.();
};

/** A sheet in the middle of the page (a bottom sheet on phones). `title` names it for screen readers and shows on top. */
export function openDialog(title: string, render: Render, opts: { wide?: boolean; onClose?: () => void } = {}) {
  open.set({ render, title, ...opts });
}

export const dialogOpen = () => open.get() !== null;

export function DialogHost() {
  const d = open.use();
  return (
    <Dialog.Root open={!!d} onOpenChange={(o) => !o && closeDialog()}>
      <Dialog.Portal>
        <Dialog.Overlay className="scrim" />
        <Dialog.Content className={d?.wide ? "sheet panel wide" : "sheet panel"} aria-describedby={undefined} data-overlay-open onOpenAutoFocus={(e) => {
            const box = e.target as HTMLElement;
            if (!box.contains(document.activeElement)) {
              e.preventDefault();
              box.focus();
            }
          }}>
          <Dialog.Title className="sheet-title">{d?.title}</Dialog.Title>
          {d?.render(closeDialog)}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export interface Choice<T extends string> {
  value: T;
  label: string;
  danger?: boolean;
  primary?: boolean;
}

/** A question with buttons; resolves to the chosen value, or null when dismissed. */
export function ask<T extends string>(title: string, body: string, choices: Choice<T>[]): Promise<T | null> {
  return new Promise((resolve) => {
    let answered = false;
    openDialog(
      title,
      (close) => (
        <>
          {body && <p className="sheet-body">{body}</p>}
          <div className="sheet-actions">
            <button className="btn pill" onClick={close}>
              {t("calendar.shell.cancel", "Cancel")}
            </button>
            {choices.map((c) => (
              <button
                key={c.value}
                className={`btn pill${c.danger ? " danger" : c.primary ? " primary" : ""}`}
                onClick={() => {
                  answered = true;
                  resolve(c.value);
                  close();
                }}
              >
                {c.label}
              </button>
            ))}
          </div>
        </>
      ),
      { onClose: () => answered || resolve(null) },
    );
  });
}

/** For a repeating event or reminder: change this one, or every one? */
export const askScope = (title: string) =>
  ask<"this" | "all">(title, t("calendar.scope.body", "This is a repeating event."), [
    { value: "this", label: t("calendar.scope.this", "This event only") },
    { value: "all", label: t("calendar.scope.all", "All events"), primary: true },
  ]);

/** The browser tab's title. */
export const setTitle = (s: string) => {
  document.title = s;
};
