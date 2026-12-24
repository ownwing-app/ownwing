# Colours of the logos

The values live in `docs/brand/system/tokens.mjs`; the paint, text and soft tones are worked out from the one
bright colour, and a pair that fails contrast stops the build.

| App | Colour | Symbol | Gold is |
|---|---|---|---|
| OwnWing | `#3B6CFF` (home-screen ground, the roof) | cloud, folder, wing | the folder |
| Photos | `#FF7FA8` | a picture of hills | the sun |
| Files | `#36A9FF` | an open folder with a page | the folder |
| Notes | `#9A7BFF` | a page and a feather | nothing: the feather is pale blue |
| Calendar | `#FF6152` | a page with two rings | the marked day |
| Reminders | `#2DBE8D` | a round tick | the tick |
| Contacts | `#17B8C4` | an address book | its first tab |
| Pomodoro | `#EE5596` | a stopwatch | the time that is left |

**Free for a new app or extension**: food `#FF9A3D`, lime `#A3D43B`, clay `#D9A066`, orchid `#D986EA`, steel
`#8FA9CC`. An extension's manifest names its colour in `launcher.color`; a colour too dark for ink is lightened
until ink reads on it. An app without a known logo gets four squares on steel; an extension without an icon, its
first letter in ink on its colour.

The line and the symbol: ink `#14183D`, white, gold `#FFC83D`, pale blue `#A9C4FF`; blue `#3B6CFF` and its deep
`#2347D9` sparingly inside a symbol.
