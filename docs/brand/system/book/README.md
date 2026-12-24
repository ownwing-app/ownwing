OwnWing is your agentic private cloud: your photos, files, notes and plans live in a house of your own, and the key stays with you. This book says who OwnWing is, how it speaks, looks and moves, and how to add to it. Follow it for every app, page, picture and film.

## The idea

**Your things live in somebody else's house, and you pay rent. OwnWing gives you the key to your own.**

Everything we draw comes from that one sentence:

- **The house** is your cloud. White walls, a blue roof, a gold door with a keyhole window above it. Every app is a lit window, and one is always still being fitted, for the app you add.
- **The key** is your sign-in. One key opens every room, and nobody else holds a copy.
- **The flock** are the helpers. They carry, build, guard and share. They never own your things.
- **The wall** is the colour of a room. Every app's walls are a pale tone of its own colour, so you always know whose room you are in, and its logo stands out on them.

## Who we are

| | |
|---|---|
| Purpose | Give people back the place where their digital life is kept |
| Promise | Everything in one house, on your own machine, with one key |
| For | People and families who want to own their things, and the coding agents that build for them |
| Personality | Warm, handy, calm, a little funny. A good neighbour with a toolbox |
| Never | Scary, smug, corporate, or clever at someone's expense |

## Seven principles

1. **One house.** Every app looks like a room of the same house. Same frame, same words, same places for things.
2. **One colour at a time.** A screen has ink, white, sky and one app colour. OwnWing itself is blue. Gold is only for keys, light, doors and the one thing that matters in a logo.
3. **Everything is flat colour. Nothing has an outline.** Birds, houses, keys, logos, buttons, cards and windows are shapes, told apart by their colours, never by a dark line around them. A wall’s edges are straight.
4. **Progress is plain.** Things you can count fill a row of bars: reminders done, rounds of a timer, a backup.
5. **Content is calm.** Lists, forms and reading sit on a plain sheet. The colour stays around the content, never behind long text.
6. **Drawn once.** A key, a cloud, a wing or an app's symbol has one master drawing. Place it, turn it, resize it. Never redraw it.
7. **At home on every system.** The same structure, words and logic on the web, iPhone and Android, with each system's own controls.

## Quick rules for building

- Page ground `ground`, content on `surface`, text in `ink`, secondary text in `ink-2`, captions in `ink-3`.
- The wall is `app-<name>-soft` with `ink` on it (`blue-soft` for OwnWing's own pages). The main button and what is chosen are `app-<name>-paint` with `on-app-<name>-paint` on it (`paint` with `on-paint`).
- An app's colour as text or a small icon is `app-<name>-text`, never the bright colour itself.
- Titles, buttons, big numbers and app names are set in Gabarito (`display`). Reading text uses the system's own face: `text` on the web, SF on iPhone, Google Sans Flex on Android.
- The place you are in is a drop of the app's colour in the pale bar (phones) or an ink capsule (the web's sidebar).
- Corners: `radius-sheet` for the content sheet, `radius-card` inside it, `radius-control` for anything you press.
- Nothing you can press is smaller than 44 px on the web and iPhone, or 48 dp on Android. No text under 13 px.
- No glass, no gradients, no glow, no drop shadow on colour. `shadow-float` only under things that really float.
- Focus is a solid 3 px ring in `focus`, 3 px away from the control.

## What is in the files

- `tokens.json` holds every value, for day and night. `tokens.css` is the same as CSS variables, with a class for each type style. Set `data-theme="dark"` on the page for night.
- `components/bundle.css` styles the parts. They are plain HTML with `ow-` classes. Put them inside an element with `class="ow"`, and set `data-app` (an app’s id, or `ownwing`) and `data-system` (`web`, `ios` or `android`) on it. The app’s colour follows.
- `components/bundle.js` sets `window.OwnWing`: `mark`, `lockup`, `icon`, `house`, `bird`, `paint`, `steps`, `addApp`, and the full `Flock`. It only draws pictures. No part needs it to work.
- Gabarito, Geist, Google Sans Flex and Inter load from Google Fonts. Inter only stands in for SF in previews; an iPhone uses its own SF.
- `assets` has the logo, the app logos, the flock and the web’s icons as SVG.

Read next: Voice, Logo, Colour, The flock, The room, Three systems, and Adding to the system.
