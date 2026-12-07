import type { Translator } from "@ownwing/sdk/i18n";
import { live, type LiveAction, type LiveDocument } from "@ownwing/sdk/ui";
import type { State } from "./pomodoro.js";
import { upcoming, type Phase } from "./timer.js";

/**
 * The live document (manifest `ui.live`; packages/contracts/ui/README.md § 2.2): what the iPhone's Live
 * Activity and Dynamic Island, Android's ongoing notification and the web's tab title show while a
 * round runs or waits paused, with up to three controls that call the API without opening the app,
 * and the alerts each device schedules for the ends to come. Plain data in the person's language
 * (no expressions: it is drawn where no screen is); instants in epoch milliseconds.
 */

/** A phase's name, as the screens say it too. */
export const phaseName = (t: Translator, p: Phase) =>
  p === "focus" ? t.t("pomodoro.phase.focus", "Focus") : p === "short" ? t.t("pomodoro.phase.short", "Short break") : t.t("pomodoro.phase.long", "Long break");

const cut = (s: string, n: number) => (Array.from(s).length > n ? Array.from(s).slice(0, n - 1).join("") + "…" : s);

export function liveDocument(t: Translator, s: State): LiveDocument {
  const timer = s.timer;
  if (timer.status === "idle" || timer.startedAt === null) return live({ activity: null, alerts: [] });
  const running = timer.status === "running";
  const round = Math.min(timer.phase === "focus" ? timer.round + 1 : Math.max(timer.round, 1), s.settings.longEvery);
  const actions: LiveAction[] = running
    ? [
        { id: "pause", label: t.t("pomodoro.pause", "Pause"), icon: "pause", path: "/api/timer/pause" },
        { id: "skip", label: t.t("pomodoro.skip", "Skip"), icon: "skip", path: "/api/timer/skip" },
        { id: "extend", label: t.t("pomodoro.extend", "+5 min"), icon: "add", path: "/api/timer/extend", body: { minutes: 5 } },
      ]
    : [
        { id: "resume", label: t.t("pomodoro.resume", "Resume"), icon: "play", path: "/api/timer/resume" },
        { id: "skip", label: t.t("pomodoro.skip", "Skip"), icon: "skip", path: "/api/timer/skip" },
        { id: "reset", label: t.t("pomodoro.reset", "Reset"), icon: "replay", path: "/api/timer/reset" },
      ];
  const ends = running ? upcoming(timer, s.settings, 8) : [];
  return live({
    activity: {
      id: `r${timer.startedAt.toString(36)}`,
      title: phaseName(t, timer.phase),
      subtitle: cut(s.currentTask?.title ?? t.t("pomodoro.round_of", "Round {round} of {rounds}", { round, rounds: s.settings.longEvery }), 120),
      icon: timer.phase === "focus" ? "timer" : "cup",
      timer: { until: timer.endsAt ?? s.now + timer.remaining, running, base: timer.remaining, total: timer.total },
      actions,
      open: "/api/ui/home",
      sound: timer.phase === "focus" ? s.settings.focusSound : null,
      volume: s.settings.soundVolume,
    },
    alerts: ends.map((e) => ({
      id: `end-${e.at.toString(36)}`,
      at: e.at,
      title: e.ended === "focus" ? t.t("pomodoro.alert.focus_done", "Focus done") : t.t("pomodoro.alert.break_over", "Break's over"),
      body:
        e.next === "short"
          ? t.t("pomodoro.alert.short", "Time for a short break.")
          : e.next === "long"
            ? t.t("pomodoro.alert.long", "Time for a long break.")
            : t.t("pomodoro.alert.focus", "Ready to focus?"),
      sound: s.settings.endSound,
      actions: true,
    })),
    ...(running && timer.endsAt !== null ? { refreshAt: timer.endsAt } : {}),
  });
}
