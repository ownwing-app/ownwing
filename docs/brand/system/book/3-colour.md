# Colour

Ink, white and sky do most of the work. One strong colour says where you are.

## The family

- **OwnWing blue** `blue` is for the logo, the roof and drawings. For a floor or a button with white text use `paint`, a hair darker, so the words pass 4.5:1.
- **Ink** `ink` sets the text and fills a dark capsule. It never draws a line around something. It is a blue-black, never pure black.
- **Gold** `gold` means a key, light, or a door that opens. It is also the text selection. In a logo it is the one thing that matters: the beak, the folder, the marked day, the tick. Nothing else is gold.
- **Grey** `rent-grey` belongs to somebody else's house. A grey room means "not yours", so never use it for a normal state in an app.

## App colours

One colour per app, the same on every system, in the house, on the logo and, pale, on the room's walls.

- On an app's paint the text is **ink** in the light theme and **white** in the dark one. Only blue carries white text in both.
- The **wall** of a room is the pale tone, `app-<name>-soft`: a light tint by day, a deep one at night. Text on it is always `ink`. The full colour is for what you press or have chosen, and for the logo.
- **A colour never sits on itself.** The logo is always the app's full colour, so the ground under it never is:

| What you make | The ground | The app's screen | The logo |
|---|---|---|---|
| The app itself | Its pale tone, `app-<name>-soft`, with `ink` words | | In its full colour |
| A picture of it: a poster, a listing, a post, a slide | `ground`, or `blue` and `dusk` for OwnWing's own | Pale, in the ink frame of its device | In its full colour |
| A list, Home, a page of many apps | `ground` or `surface` | | In its full colour |

- As text or a thin icon, use `app-<name>-text`. As a soft fill on the sheet (a chip, a selected row), use `app-<name>-soft`.
- Never put two apps' walls on one screen. Two apps meet only as logos or in the house.

## States

- `danger` is for deleting and for what failed, always with a word or an icon.
- `success` is quiet: a check and a sentence. Never a green screen.
- `warning` uses the ink icon on a gold-soft ground.
- Colour never carries a meaning alone. A flagged row has a flag, a late reminder says "Overdue".

## Proportion

On a phone screen aim for about 65 % surface and ground, 20 % wall, 10 % ink and full colour, 5 % everything else. If a screen looks loud, make the sheet larger before you change the colour.
