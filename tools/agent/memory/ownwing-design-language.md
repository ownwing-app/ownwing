---
name: ownwing-design-language
description: OwnWing iOS app look: the calm console (grey shell, white 24pt cards, black structure, one accent per module) for every module, extensions' too
metadata:
  type: project
---

Chosen when Home was built (2026-11-29), from the apps' own DESIGN.md records the owner already approved: grey canvas and shell, white cards with 24 pt continuous corners, black (near-white in dark mode) for the main action and "where you are", a sliding black pill nav, one accent gradient card per screen, green/red only for money and state. Accents: Photos yellow `#F4CE23`→`#F9AD00` (dark ink `#211909`), Files iris (its one fixed accent); each extension brings its own accent and uses the same console on the iPhone, in light or dark, even when its web look is different. Light or dark is the suite's setting, kept in OwnWing ID. On the web every app shares one frame (2026-12-02, owner's request): the brand pill with a sidebar toggle, search last at the top right, every place in a sidebar that opens and closes (248 px / 56 px rail, the black indicator sliding between items), the user pill at its foot, one avatar and account menu, and settings in the Apple Settings structure with the same rows as the iPhone (`.claude/skills/ownwing-design/references/app-shell.md`).

**Why:** the owner pinned the calm console for the first app and asked for Photos, then every other iPhone module, to match it.
**How to apply:** use `OwnWingUI` (`Palette`, `Card`, `AccentCard`, `StatTile`, `Chip`, `PrimaryButtonStyle`) rather than ad-hoc styles; GSAP-style motion on the web maps to SwiftUI springs (`.spring(duration: 0.3)`); the owner dislikes glassmorphism (tried and removed), so keep materials to the photo viewer's chrome. The app icon is OwnWing's mark (a house with an orange padlock inside, W1, 2026-12-01; `docs/brand/README.md`), one icon family with the web apps. Related: [[ios-native-only]].
