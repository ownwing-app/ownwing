# 0012 · Android looks like Android: Material 3 Expressive

Date: 2026-12-04 · Status: accepted (owner's decision, 2026-12-04) · Amends: `tools/agent/trees/android.md`
(the app's look), `ownwing-android`

The Android app started as the iPhone app's twin drawn in Compose: Apple's grouped grey pages,
white inset cards, chevrons and label greys (`Palette`, copied from the iPhone's). On a Pixel it
looked like a port. The owner wants a premium Google design on Android.

## Decision

- **Material 3 Expressive** (Google's 2025 design language: `MaterialExpressiveTheme`, expressive
  motion, shape morphing, flexible top app bars, segmented lists, floating toolbars, button groups,
  FAB menus, loading indicators, carousels), the way Google's own apps use it.
- **OwnWing's colours, Material's roles**: a tonal scheme generated from each app's brand colour
  (Fidelity style), light and dark; the person may switch to their wallpaper's colours (Android 12+).
- **Google Sans Flex** (OFL) as the typeface, bundled; M3's type scale with the emphasized styles.
- **Same screens, same words, same features** as the iPhone (`tools/agent/parity.md` unchanged): only the
  idiom differs. Tablets and foldables get a navigation rail and list-detail panes.
- The adaptive renderer draws extensions' screens with the same components.

The rules and components: `.claude/skills/ownwing-android/references/material.md`.

## Why not the iPhone's look

It reads as an iOS app on Android (people notice chevrons, grey groups, iOS controls), it
fights Material's components (every control re-skinned), and it can't use dynamic colour,
predictive back or Material's motion. Google's apps are the reference Android users judge by.
