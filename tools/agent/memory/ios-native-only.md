---
name: ios-native-only
description: OwnWing iOS app rules from the owner (2026-11-29): every screen native SwiftUI, no WKWebView/web pages, an extension's module too; web apps stay first-class; web and iOS stay in sync
metadata:
  type: feedback
---

The owner's brief for Home (2026-11-29): one fully native SwiftUI app holding the self-hosted apps as modules (Photos and the other apps, then more, extensions' modules included). No WKWebView, no embedded web pages: every screen is native. Later the same day the owner lifted the "no terminal / no remote desktop" part: such screens may be native in the app (an extension's own decision records which), still never a web view. The existing web apps stay and remain first-class. Web and iOS must stay in sync on features.

**Why:** the owner wants a real native app, not a wrapper, without losing the web apps they use on the laptop.
**How to apply:**
- New iOS screens are SwiftUI on the servers' JSON (`packages/contracts/`), never a web view. Opening an external service's own site in Safari (an extension without a module, or a link to another service) is allowed.
- Never trim a web feature to match iOS; track gaps in `tools/agent/parity.md` instead.
- Web-only by nature: a web client of another protocol (noVNC), an app's live HTML template or PDF editors (for now).
Related: [[ownwing-design-language]], [[ios-builds]].
