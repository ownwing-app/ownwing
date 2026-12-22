# 0023 · Health: the app reads it, an extension declares it

Date: 2026-12-21 · Status: accepted

A food tracker needs what a person burned, which their phone and watch already know (Apple Health, Health Connect).
An extension has no code on the phone: its screens are data (0017), and the adaptive UI keeps device APIs out of
documents on purpose (`tools/agent/design/adaptive-ui-next.md` § 4.1). The way left was a compiled module, which would
have replaced all of the extension's adaptive screens on the iPhone for one background read.

## Decision

- **A manifest block, `health: {path, read}`**, from a closed list of six kinds. Like `notifications`, it is
  something OwnWing's own app does for an extension: no screen document can read health data or ask for it, so the
  rule of § 4.1 stands.
- **Totals by day, not samples.** The phone sends each day's sums, workouts and last weigh-in. It is what these
  apps use, it is small, and the system has already merged the watch's and the phone's counts.
- **Straight to the extension**, on the person's own session. OwnWing's server never sees it, and keeps no copy.
- **Two yeses:** ours says which extension reads what and where it goes, then the system's. Off until then.
- **Read only.** Writing back (a meal's calories into Apple Health) is a separate decision.
- **Polling, as notifications (0019):** in front, and in background app refresh. No background delivery: it needs one more
  entitlement, and a day's total an hour late changes nothing.
- **The iPhone first**; Android through Health Connect with the same body (`source: "health-connect"`) later
  (`tools/agent/parity.md`). The web has no health data to read, and shows what the phone sent.

The contract is `packages/contracts/health/README.md`.
