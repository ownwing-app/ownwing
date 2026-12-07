# Brand moments: sign-in, waiting, errors, the logo

Read when building or restyling a sign-in, consent, setup or step-up page, a waiting or redirect
page, an error page (OwnWing's or an app's own server-rendered one), or placing the logo.

- **Sign-in** (`/signin`, consent, setup, step-up): the page is `canvas` (`shell` on phones), with no
  app frame; one centred `surface` card at most 440 px wide (`.brand-col`: padding 36 32 30, 28 20 24 on
  phones; radius `r-sheet` 28, a hairline, `shadow-lg`), Geist, holding the OwnWing
  ID tile in colour (64 px) above a large title ("Sign in to OwnWing", or "Sign in to Photos" with
  the app's mark and a small "with OwnWing" line when an app sent you) and the form; the primary button filled `accent`, full width, 50 px tall, radius `r-control` 14; secondary actions as
  plain `accent` text buttons; a footnote line at the bottom (`label-2`: "OwnWing · <host> ·
  private to your server"). No black buttons, no orange.
- **Waiting / redirecting** ("Signing you in…", "Returning to Photos…", device codes, the phone
  approving): the same column; the mark of where you're going; a native-looking spinner (an
  activity indicator, 20 px, `label-2`) or a short progress line; one sentence; a "Cancel" text
  button after 3 s. Never a blank page or a raw JSON/plain-text body.
- **Errors** (denied, expired link, unknown app, 401/403/500 from a sign-in callback): the same
  column; an SF-style symbol in a soft circle (`danger` only for real failures, `label-2`
  otherwise); a title saying what happened; one sentence saying what to do; one primary button
  ("Try again", "Back to OwnWing"). The apps' own server-rendered sign-in errors use this too.
- **The logo**: the full logo (`docs/brand/ownwing-logo*.svg`) only on the setup welcome, the about page
  and docs; elsewhere the tile mark. Never recolour or redraw it (`ownwing-icons`).
- **Two implementations today**: OwnWing's pages (`apps/auth/web/src/styles.css` § brand moments:
  Geist on the oklch tokens) are the reference. The apps' own server-rendered and in-app moments (the
  `.ow-moment` block in each app's `app.css`, inlined by the servers) still draw Apple's palette in the
  system font with 12 px radii; bring them to OwnWing's (brand.md § Known debt).
