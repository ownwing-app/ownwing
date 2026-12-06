// Every change people make, done at once on screen (optimistic) and confirmed by the server, with an
// Undo in the toast, like Files'. A refusal puts the screen back (the cache asks again) and says why.
import { toast } from "sonner";
import { invalidate } from "./data";
import { t } from "./i18n";

export const fail = (e: unknown) => toast.error((e as Error).message);

interface Change {
  /** the change on screen, before the server answers */
  local?: () => void;
  /** the change on the server */
  run: () => Promise<unknown>;
  /** what the toast says once it's done (no toast when left out) */
  message?: string;
  /** the server call that puts it back (no Undo button when left out) */
  undo?: () => Promise<unknown>;
  /** the cache keys to ask again afterwards */
  keys: string[];
}

export async function change({ local, run, message, undo, keys }: Change): Promise<boolean> {
  local?.();
  try {
    await run();
  } catch (e) {
    fail(e);
    invalidate(...keys);
    return false;
  }
  invalidate(...keys);
  if (message)
    toast(message, {
      action: undo
        ? {
            label: t("calendar.shell.undo", "Undo"),
            onClick: () => {
              undo().then(
                () => {
                  invalidate(...keys);
                  toast(t("calendar.shell.undone", "Undone"));
                },
                (e) => {
                  fail(e);
                  invalidate(...keys);
                },
              );
            },
          }
        : undefined,
    });
  return true;
}
