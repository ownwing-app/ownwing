# 0018 · The Mac app: the iPhone's packages in a native macOS app

Date: 2026-12-06 · Status: accepted (owner's request, 2026-12-06: "the full features as the other iOS,
web and Android"); superseded by 0021 (2026-12-08: the Mac app goes) · Amends: 0004 (the Apple app has two targets), 0011 (the Mac's sync app folds
into it), `tools/agent/trees/ios.md`, tools/agent/trees/desktop.md

Until now the Mac had only a sync app (a menu-bar app in clients/desktop/ on the Rust engine,
with a Finder File Provider). Every other system has the whole of OwnWing: Home and its search, Photos,
Files, Notes, Calendar, Reminders, Contacts, the extensions, Settings, step-up. The Mac gets the same.

## Decision

- **One Apple codebase, two native app targets.** `clients/ios/project.yml` builds `OwnWing` (iOS)
  and `OwnWingMac` (macOS 26) from the same `OwnWingCore` package: every `<M>Core` and `<M>Feature`,
  `UICore`/`UIFeature` (extensions drawn from screen data), `OwnWingUI`, and the app shell's shared
  files in `clients/ios/OwnWing/App` (`AppModel`, sign-in, lock, Home, Settings, people, storage).
  Only the frame is the Mac's own, in clients/ios/Mac/: one window per scene with a sidebar
  (Home, the apps, the extensions), the toolbar and its search, menus with keyboard shortcuts (⌘1…
  for the apps, ⌘F search, ⌘N a new window), Settings in the app menu (⌘,), and a menu-bar item for
  an extension's live document (Pomodoro's timer) where the iPhone has a Live Activity.
- **Platform differences live in one place.** `OwnWingUI/Platform.swift` names what UIKit and AppKit
  name differently (`PlatformImage`, `Pasteboard`, `Platform.open`) and maps the iPhone-only
  modifiers to what a Mac window does (an inline title is the window's, a full-screen cover a large
  sheet, the top bar's trailing button the toolbar's primary action). Shared screens stay free of
  `#if`; a UIKit-only piece (the photo pager, the document camera) has a Mac twin of the same name
  or is compiled out with its entry points hidden, and gets a dated row in `tools/agent/parity.md`.
- **Same sign-in, same contracts.** The Mac signs in the iPhone's native way (client
  `ownwing-ios`, device kind `mac`, a Secure Enclave step-up key behind Touch ID), trades tokens per
  module and talks to the servers the web uses. No new endpoint, no new client.
- **Finder through the same File Provider.** The iPhone's replicated File Provider
  (`clients/ios/FileProvider`, rules in `FilesCore/Provider.swift`) is built for macOS too and
  embedded in the Mac app, on the session the app holds. The Rust-engine Mac sync app
  (its SwiftUI shell, its File Provider and the engine's C ABI) is removed in
  the same change (no legacy). The Rust engine stays for Windows.
- **Words.** The Mac reads the Apple app's catalog (`ios.*` keys, `clients/ios/OwnWing/Resources/Locales`);
  a sentence that names the device has a Mac twin (`…_mac`: "this Mac", Touch ID), chosen by
  `Platform.isMac`.
- **Signing.** Development builds sign with the person's Apple Development team (a free team works
  on their own Mac); a release build is signed with a Developer ID and notarized when the account
  has one (`docs/releasing.md`).

## Why not Mac Catalyst

Catalyst would have compiled the iPhone app as it is, but it has no `MenuBarExtra` (the live
timer), no SwiftUI `Settings` scene, iPad-shaped controls and windows, and its File Provider and
menus are second-class. A native target costs a thin platform layer and a few twins, and every
screen is still the shared one.

## Why not a separate Mac app

A third Apple codebase would drift from the iPhone's the day it shipped; the owner's rule is one
product on every system, and the shared packages already hold every feature.

## Follow-ups

- The folder keeps its name `clients/ios/` for now: renaming it to an `apple` folder touches every
  script, doc and in-flight branch, and is its own change.
- A full Windows app: not started. It can't share the Swift code, so it would be a third native client
  like Android: WinUI 3 (C# or C++/WinRT) or Rust with `windows-rs`, on the same contracts
  (`packages/contracts/`), OwnWing's native sign-in (Windows Hello for the step-up key), the adaptive-UI
  renderer ported again (its expression vectors keep it honest), each core app's screens, Fluent's
  look, and the Rust engine kept for Explorer. Roughly the Android app's size; a parity column of its own.
- An extension's compiled iPhone module joins the Mac when it is ported in the extension's own
  repository and says `"mac": true`; until then the Mac draws its screens from data, or opens it in the
  browser.
- Live Text, the document scanner (Continuity Camera) and a Mac share extension: dated rows in
  `tools/agent/parity.md`.
