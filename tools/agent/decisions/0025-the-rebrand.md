# 0025 · The rebrand: a house of your own

Date: 2026-12-23 · Status: accepted (owner's decision, 2026-12-23) · Replaces: the calm console of 2026-11-29 and the gradient tiles
of 2026-12-01 (`git log -- docs/brand`)

The owner asked for a full rebrand: "a full brand identity", "it should tell a story, not just putting elements", "always design first and then
build", and, once the design was approved, "let's rebrand the full OwnWing".

Until now OwnWing looked like a careful copy of a phone's settings: grey canvas, white cards, black pills, one gradient per app. Nothing on a
screen said OwnWing, and the web, the iPhone and Android each held their own copy of the colours.

## Decision

- **One story.** Your things live in somebody else's house and you pay rent; OwnWing gives you the key to your own. The house has a lit
  window for every app and one always still being fitted; six birds, seen from the side, help around it.
- **One look.** Every app is a room painted in its own flat colour, with its content on a plain sheet; things are flat shapes with no outline; Gabarito for
  what is said, each system's own face for what is read. The paint never moves; windows, sheets and birds land with a spring.
- **The logo is a bird that is a house** (its back is the roof, its door is open), flat blue with a gold beak, chosen by the owner from ten on 2026-12-24. It stands free and is never in a box; only a home-screen icon has the blue
  ground. An app's logo is a tile of its colour with one symbol, never a puzzle piece.
- **One source.** `docs/brand/system` holds every value, drawing, shared stylesheet and the book; one command writes them to every system. A
  look is changed there, never in an app.
- **Each system stays itself**: SwiftUI's and Material 3 Expressive's own controls, tinted; the same rooms, words and order everywhere.
- **An extension gets a room too**, from its one colour (`launcher.color`) and its symbol.

## Left out

- **Water, waves and liquid edges** on the paint: tried in the design and refused by the owner.
- **Puzzle pieces as app icons**: tried and refused; an app needs a real logo.
- **The puzzle house as Home's launcher**: built, then replaced on 2026-12-24 at the owner's word by a real app library (logos, names, unread counts).
  The house stays a picture: the website and films.
- **Puzzle pieces, anywhere** (Pomodoro's rounds, Reminders' day, a backup, then the house itself): built, then refused by the owner on
  2026-12-24 ("they look ugly"). A count is a row of plain bars; the house is a real house with a window for each app.
- **The ink outline** (2026-12-24): every drawing, app logo, main button and window had a dark line around it. Beside the
  new flat logo it looked heavy; the owner saw the landing page without it and had it removed everywhere. What followed: a
  white shape needs a coloured ground, so the birds' daytime wall went from near white to `blue-soft`.
- **One bird for every empty page** (Owen standing, thinking or asleep): replaced on 2026-12-24 at the owner's word by a scene
  for each message (`docs/brand/flock/scenes.js`), so the picture says what the words say.
- **The first logo** (a cloud that is a padlock, a folder with a keyhole, a wing; 2026-12-01): redrawn, then outlined and coloured, then
  replaced on 2026-12-24 by the bird. Four ideas in one mark didn't read small.
- **Birds in lists, forms, settings and menus**: they are for quiet pages, films and the website.
- **Keeping the old look as a theme**: one look, and what it replaced is gone in the same change.
