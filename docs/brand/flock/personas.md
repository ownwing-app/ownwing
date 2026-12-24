# The flock: OwnWing's characters

Proposed 2026-12-23; the look chosen the same day: **the little round one** (look 2 of three, in
`../owen/`). A round body seen from the side, one bright eye, a real beak that sticks out of
the head, one thin dark line, a few solid dark
shapes and one strong colour, OwnWing's blue. All our own drawings (`flock.js`).

## The story in three sentences

Your photos, files and plans live in somebody else's house, and you pay rent. Owen, a small bird with
a big key, helps you move them into a house of your own, up on your own cloud. His flock carries,
builds, guards and shares; the key stays with you.

## Who's who

| Name | Bird | Their job in the story | What it stands for in OwnWing | Always carries |
|---|---|---|---|---|
| **Owen** | small songbird, blue hood | the hero: opens the door, shows you round | OwnWing itself, one sign-in | the gold key with a house for a handle |
| **Bill** | pelican | the mover: brings everything over in his beak | imports from Google, iCloud, Notion | photos, folders, calendars |
| **Tap** | woodpecker | the builder: adds an app when you ask | your coding agent, new apps | a hammer on a blue tool belt |
| **Luna** | owl | the night guard: awake while you sleep | privacy, backups | a lantern and a blue scarf |
| **Mabel and the chicks** | hen, two chicks | the family: everyone gets a key | inviting people, choosing their apps | a small key each (Mabel's in her apron) |
| **Magnus** | magpie | the landlord: collects other birds' things and charges rent | renting your digital life; never a named company | a top hat, a bill, a locked box |

## Drawn once, the same everywhere

`flock.js` holds one master drawing of each thing. Pictures and videos call it; they never redraw it.

| Thing | In `flock.js` | How it stays the same |
|---|---|---|
| The key | `key()`, `held()` in a beak | a round head with a little house cut out, a collar, two teeth. Held by the head, the teeth ahead, at the lock; the little house stands upright, so the key lies flat or is carried crosswise, never on end |
| The hammer | `hammer()`, in Tap's wing: `arm()` | he strikes with it, his beak never does; turn `.arm` by about 52° and the hammer lands 300 ahead of his feet, 105 up |
| Apps | `room(app)` a window of the house, `card(app)` a small tile | the app's colour with the symbol of its logo; what Bill carries is what lights the windows |
| Wings, tail | `side()`, `up()`, `tail()` | feathers, never hands; only the colour changes |
| Beak | `beak()` for songbirds; Bill, Tap, Luna and Magnus have their own | ink on a pale face, grey on a dark one |
| Eye | `eye()` open, up, happy, shut | one eye; Luna's (blue ring) and Magnus's (half shut, monocle) are the exceptions |
| The house | `house({lit, app})` | white walls, a blue roof with a dormer, a gold door, a keyhole for a round window, a lit window for each of the six apps, and one dotted window at the right, for the app a home adds (`app` fits it); `lit: false` leaves them dark |
| Cloud | `cloud()` | one cloud shape |
| Line weight | `size(scale, draw)` | resize with it: the outline stays even when a bird is small |

Colours: OwnWing blue `#3B6CFF`, ink `#14183D`, key gold `#FFC83D`, sky `#F5F7FF`, wing blue `#2347D9`, pale blue
`#A9C4FF`, mist `#DCE6FF`, night `#323B78`, grey `#C8CDDC`, white, and the app colours on an app's own things.

## How they behave

- **Owen** is curious, calm and brief. He never shows off and never scares anyone.
- **Bill** is cheerful and a bit clumsy, but nothing ever falls out.
- **Tap** asks two good questions, then gets to work. Fast, precise, proud of a straight wall.
- **Luna** says little and notices everything.
- **Mabel** runs the house. The chicks press every button.
- **Magnus** is charming and funny, not evil. He loses because people move out, not because he is beaten.

## Rules

- Wings are feathers, never hands: a bird carries things in its beak, on a belt, or sits on them.
- A bird has a beak, not a mouth: no smile, no cheeks, no front-facing face. Only Luna, an owl, looks straight at you. Feelings come from the eye, the wings and the open beak.
- One blue family. Gold only for keys, light, the door they open and the one thing that matters in a logo. App colours only on an app's own things (its logo, its room, a photo, a folder).
- Magnus never has blue or gold: he is dark and grey.
- Every character keeps one object that says their job without words, so a video works with no sound.
- Owen is in every story. The others come in when their job is the subject.
- We never promise what OwnWing doesn't do, and never name or draw a real company as Magnus.

## Short videos they can carry

1. **The rent is due.** Magnus raises the rent again. Owen slides a key across the table.
2. **Moving day.** Bill empties his beak: photos, files, calendar. Each one clicks into the house.
3. **One more window.** Mabel wants a recipes app. Tap asks two questions and builds it.
4. **A key for everyone.** The chicks get their own keys, and only their own apps.
5. **Night shift.** Everyone sleeps. Luna makes a copy of everything and turns the lantern down.

## The paint
**What lives is drawn in line; what it stands on is one flat colour** with a straight edge (`../site/paint.js`).
- One colour per scene or screen, and it means something: blue is OwnWing, grey is somebody else's house,
  gold is Luna's light, an app's own colour is that app.
- It never moves. No outline, gradient, glow or shadow on it.
- The flock, the windows, the keys and the words do the moving, and land on a spring (0.5 s, bounce 0.42).
