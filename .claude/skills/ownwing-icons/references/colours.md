# Each app's colours, and the other grounds

Read when drawing a mark, picking a new app's hue, or making the dark, tinted or bare variant.

| App | Top → bottom | Pale accent | Glyph |
|---|---|---|---|
| OwnWing (the sign-in, the iPhone app) | `#4A94FF` → `#1060F0` | `#CFE2FF` (the wing) | the owner's drawing |
| Photos | `#FFD54A` → `#FF9F0A` | `#FFF1C4` (the sun) | a rounded frame, two hills |
| Files | `#8A93FF` → `#4B57F0` | `#DADDFF` (the sheet) | OwnWing's folder, a slot cut out |
| Notes | `#FFA05C` → `#F2711C` | `#FFE2CC` (the binding) | a page, three lines cut out |
| Calendar | `#FF7A6B` → `#E5383B` | `#FFDAD5` (the header) | a page on two rings, the days and today cut out |
| Reminders | `#4FD8C4` → `#0FA394` | `#CDF5EF` (the ticked circle) | a checklist, the tick cut out |
| Contacts | `#A6B4CA` → `#5A6A84` | `#E2E8F1` (the index tabs) | a card, a person cut out |
| Pomodoro (the example extension; launcher `#EE5596`) | `#FF7AB4` → `#E23A7E` | `#FFD6E8` (the time left) | a round timer with its crown |

Other extensions keep their colours in their own manifest (`launcher.color`) and folder; the
marks in `docs/brand/` and their `docs/brand/README.md` include them, so check both before picking.
A new app picks a hue no one uses (purple, green, brown are free; Contacts' slate is bluer than the graphite of `app` and `plain`), a top colour
about 15 % lighter than the bottom, and a pale accent near white in the same hue. Write it into
this table and `docs/brand/README.md`.

## Other grounds

- **Dark app icon** (`ownwing-icon-dark.svg`): the ink ground `#26272C` → `#121316`, the glyph
  off-white `#F4F2EE`, the accent in the app's full colour.
- **Tinted icon** (iOS 18+): black ground, white glyph, the accent `#BDBDBD`.
- **The full logo** (`ownwing-logo*.svg`): the symbol above the lowercase wordmark; `#1D1D1F` on
  light grounds, white on dark, the wing in the blue gradient. Only OwnWing itself has a wordmark.
- **Bare marks** (a header next to the name): the glyph alone in `currentColor`, no tile; the
  accent in `currentColor` at half strength (opacity 0.5), so it still reads as the second part.
