# 0020 · The adaptive UI's next generation is NativeServe, a separate framework

Date: 2026-12-06 · Status: accepted (owner's decision, 2026-12-06) · Amends: 0017

## Context

Decision 0017 accepted a plan for compiled-code fidelity on SwiftUI, Compose, WinUI 3 and the web
(`tools/agent/design/adaptive-ui-next.md`). The plan is about 120 engineer-weeks. Nothing like it is published: the
open server-driven UI frameworks that came close have stopped.

## Decision

- **A separate framework.** The work becomes **NativeServe**, an open-source framework for server-driven native
  rendering (SDNR), in its own repository under the OwnWing organisation. It is private while it is in research.
- **Built from scratch.** No OwnWing code, schema, vector or example is copied. OwnWing's specification and design are
  its reading material.
- **Host-neutral.** Sign-in, theme, navigation and storage are the host's, and OwnWing will be its first host.
- **Research first.** The plan is OpenSpec changes, and no code is written until a change is applied.
- **Linux joins** as a research track (GTK 4 with libadwaita).
- **What 0017 still governs.** Decision 0017's technical choices carry over: evolve one format version, one Rust
  runtime core, WinUI 3 in C#, motion as data, dotLottie, closed logic, native islands. Its phased plan now lives in
  NativeServe.

## Consequences

- **No OwnWing work from 0017's plan.** Revisions 4–9 of OwnWing's own spec won't be written: OwnWing keeps revision
  3 until it adopts NativeServe.
- **How OwnWing adopts it.** It imports NativeServe's packages and removes its in-house renderers, evaluators and its
  `X-OwnWing-UI` names in one change (no legacy). That change will be proposed when NativeServe's baseline renderers
  are conformant.
