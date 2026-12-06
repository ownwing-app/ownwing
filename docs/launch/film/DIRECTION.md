# OwnWing launch film: direction

One stage (`compositions/stage.html`) drawn by `E.render(t)` (`assets/js/engine.js`, the product-motion engine); the
interfaces are HTML components built at boot (`assets/js/ui.js`); the shots are `assets/js/shots-a.js` (helpers, S1–S3),
`shots-b.js` (S4–S9) and `shots-c.js` (S10–S13). Narration drives the picture: every hit is keyed to a spoken word
(`E.W(line, word)`, absolute times in `assets/js/plan.js`), and every cut sits on the 120 BPM grid (frame 15k + 3 at
30 fps, beat 0 at 0.156 s) just before the line that opens the next shot (`E.CUT(line)`). Rendered at 60 fps.

## Look
White #FFFFFF from the first frame to the last, 2D, the hero centred and always moving, every boundary carried by an
outgoing element. OwnWing's colours only: ink #1D1D1F, the OwnWing blue (#4A94FF → #1060F0) for accent words, chips,
the wing and the sign-in methods, each app's own tile gradient where its mark appears, the app shell's greys
(`apps/files/web/src/styles/tokens.css`). Kinetic type in Geist 700 at −0.04 em; components enter on the `ui` spring,
their pieces on the `snappy` spring in DOM order (`E.rv`), exits accelerate with a blur ramp.

## Structure (line → shot → what builds on which word)

| Shot | Lines | Centre and signature move | Exit → next |
|---|---|---|---|
| S1 problems | q01 m01 q02 q03 m02 q04 (all read by the narrator, v4) | one kinetic line per complaint, each with a prop: « Storage full. Pay more. » and a bar filling to 15 of 15 GB on « full »; « Your photos. Your files. » / « Their rules. »; « One flag, and it's all gone. », five photo tiles falling on « gone » under « Account disabled »; « Their AI reads your files. » with a scan line; « Easy to get in. Hard to leave. » (the blue words tug on « hard »); « Half the family can't join. » (two avatars dash out on « different »); « Every app: the same plumbing. » (on « every ») with ten grey login tiles popping on « logins » | the ten tiles fly into one point → OwnWing's tile is born there |
| S2 turn | m03 | the mark assembles from docs/brand/'s paths: tile, the cloud traced then filled, three feathers unfolding one by one from the root; on « OwnWing » the wing beats (lift and settle) as light crosses it, with a riser, a whoosh and a bass impact; the wordmark and « Your agentic private cloud, at home. » rise | the tile shrinks to the centre |
| S3 apps | m04 | « Six apps to start. » (on « six »); six marks out of the tile, each on its name; on « builds » the chip « + Your own apps, built by your coding agent » rises under them | Photos' mark flies into the header slot (FLIP) |
| S4 Photos | m05 m06 | the Photos web app (grid filling row by row on « every »), the iPhone backing up (bar and count on « automatically »); then four cards on their words: People & pets, Places, a Memory, a Shared album with the Family library; « On your own disk » | header ticks to Files |
| S5 Files | m07–m10 | My Drive (rows fill on « drive »), the share sheet on « share » (people, then the link on « link »), Versions on « version », the Vault on « Vault » (unlock pulses on « prove »), search typing « simmer » with the highlighted result, the phone's search by meaning on « AI »; Finder, File Explorer, iPhone and Android pickers on their words (no WebDAV); on « under » the chip « Under a name of your own » rises and on « name » the OwnWing row in every picker becomes « Rivera Cloud » | header ticks |
| S6 sync | m11 | the week draws itself (hour lines sweep, columns drop, events land on « calendar »), Groceries on « reminders », Bob's card on « contacts », the phone's Today on « phone » (family calendar, grocery pick-up, the birthday pulsing on « birthday »); the chip « Synced with your phone's own apps » turns into « Bring your Google or Outlook calendar » on « bring » (docs/calendar.md: `.ics` import and subscriptions) | header ticks |
| S7 Notes | m12 | the note editor: Alice types the title, Bob types the list, both carets labelled; chips « Written together, live », « Works offline », and on « Notion » « Import from Notion, Evernote, Keep » (docs/notes.md) | header ticks to OwnWing ID |
| S8 sign-in | m13 | OwnWing ID's sign-in card (passkey button pulses on « once »); Face ID, Touch ID, Windows Hello, Fingerprint, « Your device's quick sign-in » each on its word; four accounts on « each » | everything leaves; the header goes |
| S9 devices | m14 | the launcher on the web, the iPhone and Android hubs, the Mac and Windows apps, each on its word with its chip; « 53 languages. » with greetings ticking; « Free and open source. » | type pushes through its masks |
| S10 install | m15 | `$ npx ownwing install` types on « command »; FLIP into Claude Code on « agent », `/ownwing init`, its questions; Laptop · Server · NAS | everything pushes up |
| S11 headline | m16 q05 m17 m18 | « Need an app / that doesn't exist? » → « Describe it. » FLIPs into the prompt; the narrator says « An app that plans my meals and tracks my gym workouts » while it types; the agent's rows (`./ownwing ext new fit --name Fit --ios`…) on « builds »; the terminal folds into Fit's tile on « web », the Fit web app grows out of it, iPhone and Android rise on their words; meals and calories, macro bars on « macros », sets ticking on « reps », the chart drawing on « charts »; « One sentence. / A new app, everywhere. » | pull-out, type pushes up |
| S12 Rust, MCP | m19 m20 | « Fast, because it's Rust. », the slab whips in on « Rust », seven marks rise onto it on « quick »; Claude Code (● ownwing MCP) types the dinner request as it is said; on « done » the tool call ticks and Saturday's calendar card receives « Dinner at Grandma's » | shrink to the centre point |
| S13 end | m21 | the logo assembles (cloud traced and filled, feathers unfold) and the wing beats on « OwnWing » with a whoosh and an impact; letters rise; « Your agentic private cloud. », `npx ownwing install`, ownwing.app, the licence; still for the last seconds, the music's own final hit | — |

## Banned
Black or grey backgrounds, colour planes, Google's four colours, glass, glows, 3D, elastic or bounce, crossfades
between UI states, frozen frames (except the end card), screenshots, Math.random, fake quotes attributed to anyone,
naming any open-source alternative. Real data never: made-up people only (`alice`, Bob, Carol, Dan, `example.com`).
