# The paint

Every app is a room of the house, painted in its own colour. The paint is one flat colour with straight edges, and it never moves.

## Where it goes

| Screen | The paint is |
|---|---|
| Inside an app | The whole frame: top row, title, and the sidebar on the web. The content lies on a plain sheet on top |
| Home | The top of the page: the greeting, the search, Owen. The apps and the day lie on the sheet |
| Sign-in, first run | The floor the house stands on |
| Empty, locked, finished, offline | The floor the bird stands on, with the words on it |
| A timer | The whole screen |

## How it is built

- `ow-paint` fills the screen behind everything, in `app-<name>-paint`. OwnWing's own pages use `paint`.
- The large title sits on it in `on-app-<name>-paint`.
- The content sheet has `radius-sheet` corners at the top and runs to the bottom.
- An app's logo keeps its own tile on it. The ink line sets it apart.
- No waves, outline, gradient, shadow or pattern. One paint per screen.
- When you scroll, the title shrinks into the top row and the paint stays behind both.

## Amounts

The paint never shows an amount. An amount you can count is a row of puzzle pieces (`Steps`): reminders done today, rounds of a timer, tenths of a backup. Anything else is a `Meter`. The numbers are always written next to it.

## Motion

| Token | Value | Use |
|---|---|---|
| `spring` | 0.5 s, bounce 0.42 | Anything that lands: a piece, a sheet, the drop in the bar |
| `spring-firm` | 0.35 s, bounce 0.15 | Everyday work: a switch, a row, a menu |
| `press` | 120 ms, scale 0.97 | A finger on a control |
| `fade` | 160 ms | Text and colour that change in place |
| `ripple` | 16 ms between letters | A title that arrives |

- **Things land. They don't fade in.** A piece clicks, a sheet settles, a bird touches down.
- **Pieces, sheets and birds move. The paint doesn't.** When the room changes, its colour changes in place with `fade`.
- **Things you do a hundred times a day don't perform.** Opening a file, ticking a box and typing get `spring-firm` or nothing.
- **One big moment** per film or page. In an app only for finishing: the last piece of the day clicks in and Owen cheers.
- Motion can be interrupted at any point and never blocks a tap.
- On a phone a landing comes with a light tap of haptics at the same instant.
- With reduced motion everything is in place, and only opacity changes.
