# Adding to the system

This system is a product with versions, so later changes stay cheap. `tokens.json` is the only place a value lives. Everything else names a token.

## A new app

1. Pick its colour from the reserved list below. If none fits, the new one must keep 4.5:1 with `ink`, and sit clearly apart from its neighbours.
2. Add its colour, paint, text and soft tokens for both themes. The build works them out from the one bright colour and refuses a pair that fails.
3. Draw its symbol in the flock's line, about 72 units wide on the 120 tile: a thing people know, white first, one part gold. It must read at 20 px.
4. Decide if its main page counts something. If it does, show it as a row of pieces.
5. Preview its main screen on the web, iPhone and Android, light and dark, before building.

**Reserved colours:** lime `#A3D43B`, clay `#D9A066`, orchid `#D986EA`, steel `#8FA9CC`.

## A new component

1. Try the ones we have. Two uses in two apps is the bar for a new one.
2. Build it from tokens, for both themes, with hover, focus, pressed and disabled states.
3. Write its guideline: when to use it, when not to, what it needs.
4. Say what it becomes on iPhone and Android: usually the system's own control, tinted.

## A new bird or object

Draw it once in `Flock`, seen from the side, with the shared parts (`legs`, `eye`, `side`, `tail`). Give it one job and one thing it always carries. If an existing bird can do the job, use that one.

## Versions

| Change | Version | Example |
|---|---|---|
| A word, a note, a fix nobody sees | patch | 1.0.1 |
| A new token, component, app or bird | minor | 1.1.0 |
| A renamed token, a changed colour, a removed part | major | 2.0.0 |

A replacement removes what it replaces in the same change. We don't keep an old button for later.

## Before it ships

- [ ] Every colour, size and corner is a token
- [ ] Text 4.5:1, large text and icons 3:1, in light and dark
- [ ] Works at 360 px wide, with 200 % text, in Arabic from right to left
- [ ] Every control has a name, a focus ring and 44 px of room
- [ ] Finished without motion when reduced motion is on
- [ ] The same words and order on the web, iPhone and Android
- [ ] The logo reads at 20 px, and its symbol stays clear of the tile's edge and the room's joints
