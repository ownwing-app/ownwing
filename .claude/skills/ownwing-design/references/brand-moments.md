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
- **Which bird**: Owen with the key, on the way in · Owen asleep, the server isn't answering · Owen thinking, a link
  or an address that doesn't work · Owen cheering, done · Luna, something locked or not yours · Bill, moving things in ·
  Tap, an app being built · Mabel, inviting people. Magnus never appears in an app.
- **An empty state** (`.empty`) is a small one on the sheet: the bird, what goes here, one sentence, one button.
- It says what happened and what to do, in OwnWing's voice (the book's *Voice*): "Your server isn't answering.
  Check that it's on."
