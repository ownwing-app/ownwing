import type { Translator } from "@ownwing/sdk/i18n";
import type { Notification } from "@ownwing/sdk/notify";
import type { Ended } from "./pomodoro.js";

/**
 * What Pomodoro tells OwnWing's notifications (packages/contracts/notifications/README.md; the manifest's
 * `notifications.kinds`): `round.done` when a focus round or a break runs to its end, in the person's language,
 * with the same words as the live activity's alerts (src/live.ts). One row that comes back unread (`key`), not one
 * per round; tapping it opens Pomodoro's home.
 */
export const ROUND_DONE = "round.done";

export function roundDone(t: Translator, e: Pick<Ended, "ended" | "next">): Notification {
  return {
    kind: ROUND_DONE,
    title: e.ended.phase === "focus" ? t.t("pomodoro.alert.focus_done", "Focus done") : t.t("pomodoro.alert.break_over", "Break's over"),
    body:
      e.next === "short"
        ? t.t("pomodoro.alert.short", "Time for a short break.")
        : e.next === "long"
          ? t.t("pomodoro.alert.long", "Time for a long break.")
          : t.t("pomodoro.alert.focus", "Ready to focus?"),
    url: "/",
    key: "round",
  };
}
