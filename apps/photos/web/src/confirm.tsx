// Confirmation before anything that is hard to take back: what will happen, in plain words, with
// Cancel and the action side by side. `ask()` resolves true when the action is confirmed.
import { useEffect, useState, type ReactNode } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { Warning } from "./icons";
import { t } from "./i18n";

export interface Ask {
  title: string;
  body: ReactNode;
  action: string;
  /** red for deletions and anything that cannot be undone */
  danger?: boolean;
  icon?: ReactNode;
}

type Pending = Ask & { resolve(ok: boolean): void };
let show: ((p: Pending) => void) | null = null;

export function ask(a: Ask): Promise<boolean> {
  return new Promise((resolve) => {
    if (!show) return resolve(window.confirm(`${a.title}`));
    show({ ...a, resolve });
  });
}

/** Mounted once (inside the app's providers); draws whatever `ask()` is waiting on. */
export function ConfirmHost() {
  const [p, setP] = useState<Pending | null>(null);
  useEffect(() => {
    show = (next) => setP((cur) => {
      cur?.resolve(false);
      return next;
    });
    return () => {
      show = null;
    };
  }, []);
  const done = (ok: boolean) => {
    p?.resolve(ok);
    setP(null);
  };
  return (
    <Dialog.Root open={!!p} onOpenChange={(o) => !o && done(false)}>
      <Dialog.Portal>
        <Dialog.Overlay className="sheet-scrim confirm-scrim" />
        <Dialog.Content className="sheet confirm" aria-describedby="confirm-body"
          onOpenAutoFocus={(e) => {
            // focus lands on the action for quick keyboard use (Enter performs it, Esc cancels)
            e.preventDefault();
            (document.querySelector(".confirm .confirm-go") as HTMLElement | null)?.focus();
          }}>
          {p && (
            <>
              <span className={`confirm-icon${p.danger ? " danger" : ""}`} aria-hidden>{p.icon ?? <Warning size={22} weight="regular" />}</span>
              <Dialog.Title className="confirm-title">{p.title}</Dialog.Title>
              <div id="confirm-body" className="confirm-body">{p.body}</div>
              <div className="confirm-actions">
                <button type="button" className="btn ghost" onClick={() => done(false)}>{t("photos.common.cancel", "Cancel")}</button>
                <button type="button" className={`btn confirm-go${p.danger ? " danger-fill" : " primary"}`} onClick={() => done(true)}>{p.action}</button>
              </div>
              <p className="confirm-keys" aria-hidden>{t("photos.confirm.keys", "{enter} {action} · {esc} cancel", { enter: "\uE000", action: p.action.toLowerCase(), esc: "\uE001" }).split(/([\uE000\uE001])/).map((x, i) => (x === "\uE000" ? <kbd key={i}>Enter</kbd> : x === "\uE001" ? <kbd key={i}>Esc</kbd> : x))}</p>
            </>
          )}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
