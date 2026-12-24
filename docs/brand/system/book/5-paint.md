# The room

Every app is a room of the house. Its **wall** is the app's pale tone, calm enough for the logo and the words to stand out. Its **paint** is the app's full colour, for the few things that must be seen first. Both are flat, with straight edges, and they never move.

## Where it goes

| Screen | The colour is |
|---|---|
| Inside an app | The wall is the whole frame: top row, title, and the sidebar on the web. The content lies on a plain sheet on top |
| Home | The wall is the top of the page: the greeting, the search, Owen. The apps and the day lie on the sheet |
| Sign-in, first run | The paint is the floor the house stands on |
| Empty, locked, finished, offline | The paint is the floor the bird stands on, with the words on it |
| A timer | The wall is the whole screen |
| Anywhere | The paint is the main button, the open tab, today, a tick, the round button |

## How it is built

- The wall fills the screen behind everything, in `app-<name>-soft`. OwnWing's own pages use `blue-soft`.
- The large title, the top row and the sidebar sit on it in `ink`.
- The content sheet has `radius-sheet` corners at the top and runs to the bottom.
- An app's logo keeps its own tile, in full colour. Never put it on its own paint.
- No waves, outline, gradient, shadow or pattern. One wall per screen.
- When you scroll, the title shrinks into the top row and the wall stays behind both.

## Amounts

The colour never shows an amount. An amount you can count is a row of plain bars (`Steps`): reminders done today, rounds of a timer, tenths of a backup. Anything else is a `Meter`. The numbers are always written next to it.

## Motion

| Token | Value | Use |
|---|---|---|
| `spring` | 0.5 s, bounce 0.42 | Anything that lands: a window, a sheet, the drop in the bar |
| `spring-firm` | 0.35 s, bounce 0.15 | Everyday work: a switch, a row, a menu |
| `press` | 120 ms, scale 0.97 | A finger on a control |
| `fade` | 160 ms | Text and colour that change in place |
| `ripple` | 16 ms between letters | A title that arrives |

- **Things land. They don't fade in.** A window lights, a sheet settles, a bird touches down.
- **Windows, sheets and birds move. The wall doesn't.** When the room changes, its colour changes in place with `fade`.
- **Things you do a hundred times a day don't perform.** Opening a file, ticking a box and typing get `spring-firm` or nothing.
- **A logo stays put.** When a film goes through the apps, the logo keeps its place and its size, and what is around it changes.
- **One big moment** per film or page. In an app only for finishing: the last bar of the day fills and Owen cheers.
- Motion can be interrupted at any point and never blocks a tap.
- On a phone a landing comes with a light tap of haptics at the same instant.
- With reduced motion everything is in place, and only opacity changes.
