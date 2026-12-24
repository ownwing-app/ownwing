# The door, and the quiet pages

Read when building or restyling sign-in, consent, setup or step-up, a waiting or redirect page, an error page, or an
empty state.

- **The door** (`/signin`, an invite, setup, a consent; `BrandPage` in `apps/auth/web/src/ui.tsx`): the words and the form
  at the start on `ground`; at the end the house on the blue floor, Owen in front with the key. On a phone the
  house is above and the form on a sheet. A large title ("Come on in"; "Confirm it's you" for a re-check), one
  sentence saying where ("Sign in to Photos with OwnWing"), fields with their label above, one `.btn.primary`, the
  other ways as text or soft buttons, one line for who is new.
- **A quiet page** (`.ow-moment`, `docs/brand/system/moment.css`): one bird standing on the floor, the words on the
  floor under it. The logo free at the top start, a title, one sentence, one ink button. Used for waiting ("Signing you in…" with
  a ring; Cancel after 3 s), for what failed and for what isn't allowed. The same markup in every app, in each
  server's `page.rs`, in Pomodoro's `pages.ts` and in OwnWing Drive's page. Never a blank page or raw JSON.
- **Which bird**: the scene that says this message, never a bird that just stands there. The scenes are in
  `docs/brand/flock/scenes.js` (listed in the book's *Flock*): `offline`, `gone`, `not-yours`, `not-ready`, `broken`, `locked`, `trash-empty`,
  `nothing-found`, … The door and signing in keep Owen with the key. Magnus never appears in an app.
- **A new message gets its own scene**: write what it says and what the bird does, add it to `scenes.js`, run
  `node docs/brand/system/assets.mjs` (and `… <id>` for an extension that draws its own pages), then name it: on the web `bird="trash-empty"` (the generator
  copies in only the scenes an app's code names, so run it after naming one too), on the iPhone `.trashEmpty`, on Android `Bird.TrashEmpty`. An
  extension's `empty` block takes its scene from its icon (`packages/contracts/ui/scenes.json`). Look at all of them on the phones: the route `marks`,
  the Paparazzi picture `birds`.
- **An empty state** (`.empty`) is a small one on the sheet: the bird, what goes here, one sentence, one button.
- It says what happened and what to do, in OwnWing's voice (the book's *Voice*): "Your server isn't answering.
  Check that it's on."
