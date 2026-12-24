# The flock

Six birds tell OwnWing's story in pictures, films and quiet moments of the apps. They are drawn once in `Flock` (`components/bundle.js`) and exported to `assets/Flock`.

| Bird | Job | Stands for | Carries |
|---|---|---|---|
| **Owen**, songbird | Opens the door | OwnWing, one sign-in | The gold key |
| **Bill**, pelican | Moves your things in | Imports, uploads | Photos and folders in his beak |
| **Tap**, woodpecker | Builds a new app | Your coding agent, new apps | A hammer |
| **Luna**, owl | Guards the night | Privacy, backups, locks | A lantern |
| **Mabel and the chicks** | Run the family | Inviting people | Small keys |
| **Magnus**, magpie | Collects the rent | Renting your digital life | A top hat and a bill |

## Where they appear

- **Website, films, store pages:** freely, one idea per bird.
- **Sign-in and first run:** Owen, and the bird whose job it is.
- **Empty, locked, uploading, offline:** the scene that says that message (below), with one sentence and one button.
- **Lists, forms, settings, menus:** never.
- **Magnus** never appears inside an app.

## The scenes

A quiet page never shows a bird that just stands there. Each message has its own scene in `../flock/scenes.js`, where the bird does what the
words say, so the picture alone tells it: the trash is empty, and Owen comes up from the bottom of it with the lid on his head.

- One bird, one thing. The thing is what the page is about, and it is empty.
- A dotted shape is where something will be, like the house's open window.
- No words in a picture, and nothing that needs a language.
- A new message gets a new scene. Write the message and what happens first, then draw; never reuse a near one.

| Scene | It says | What happens |
|---|---|---|
| `nothing-found` | No match for a search | Owen looks at the ground through a magnifier: under it there is only a dotted slot |
| `gone` | A person, a device, a passkey or a role that isn’t there any more | An empty perch, still swinging, and one feather on the ground |
| `offline` | The server can’t be reached | The plug is out of the wall; Owen has it and is about to put it back |
| `quiet` | No notifications | Owen has fallen asleep on the bell |
| `free-day` | Nothing on the calendar | Sunglasses on, under a parasol |
| `today-done` | Everything planned for today is done | Every line is ticked and Owen throws his wings up |
| `nothing-ticked` | Nothing completed yet | The list is waiting; Owen has the pencil ready |
| `first-note` | No notes yet, or none in this folder | A blank page, and a feather to write the first line |
| `nothing-pinned` | Nothing pinned | A page slid off the wall: Owen brings the pin |
| `nothing-recent` | Nothing recent | A cuckoo clock: Owen looks out to see if anything happened |
| `nothing-shared` | Nothing shared with you yet | The mailbox is open and empty; Owen looks in |
| `locked` | Locked, or kept behind a check that it’s you | Luna sits on the padlock and keeps an eye on it |
| `trash-empty` | The trash is empty | Owen has looked right to the bottom, and comes up with the lid on his head |
| `folder-empty` | This folder is empty | There is so much room that Owen sits in it |
| `no-tag` | Nothing with this tag | Owen has the label, and nothing to tie it to |
| `no-star` | Nothing starred yet | Owen on tiptoe with the first star; two dotted ones wait beside it |
| `no-heart` | No favourites yet | Owen holds the first heart on a string |
| `all-tidy` | Nothing to clean up | Swept, and it shines |
| `no-duplicates` | No duplicates | Three birds, and each is its own |
| `no-links` | No links yet | Two links of a chain, not joined yet |
| `no-faces` | No people found yet | The camera has found Owen’s face: yours is next |
| `no-contacts` | No one here yet | A blank card, ready for a name |
| `pick-one` | Choose something from the list | Owen stands on the address book and looks over at the list |
| `no-albums` | No albums yet, or this one is empty | An open album with room for the picture Owen brings |
| `no-memories` | No memories yet | The first picture goes on the line, two pegs are waiting |
| `no-photos` | No photos yet | Owen with a camera round his neck: say cheese |
| `no-phone` | No phone backs up here yet | Bill has room for a phone in his pouch |
| `all-sorted` | Nothing waits for you | The tray is empty, with a tick over it |
| `ask` | Ask a question | Owen asks: the bubble is yours to fill |
| `switched-off` | A feature that is off | The lamp is out; the cord to turn it on is in Owen’s beak |
| `not-yours` | You can’t open this | Luna is at the gate, and it is down |
| `not-ready` | Not ready yet, or it ran out of time | Owen waits for the sand to run through |
| `broken` | Something couldn’t open | Tap is mending the page |
| `lost` | A page that doesn’t exist | A signpost that points both ways and says nothing |
| `welcome` | The first time in | Flags up for a new house |
| `will-grow` | Numbers that come with time | A sprout and a watering can: come back in a few days |
| `no-money` | No money in or out yet | An empty jar, and the first coin on its way |
| `no-papers` | No invoices, receipts or bills yet | A long blank receipt |
| `no-meal` | Nothing eaten or cooked yet | A napkin, a clean plate and an empty spot in the middle |
| `no-shopping` | Nothing to buy yet | A basket with nothing in it yet |
| `no-pets` | No pets found yet | Paw prints that lead away, and Owen on the trail |
| `no-videos` | No videos yet | A clapperboard, open for the first take |
| `no-timer` | Nothing timed yet | Owen on the stopwatch, ready to press it |

## Rules

- A beak, not a mouth. A feather, not a hand. Birds hold things in the beak or on a belt; Tap's wing closes round his hammer.
- Owen holds the key by its head, teeth ahead, at the lock. Tap works with the hammer, never with his beak: `arm` swings from the shoulder and the head of the hammer lands on the thing he builds.
- Birds are seen from the side. Only Luna looks straight at you.
- No line around anything. A shape is told from the next by its colour, so a white front needs a colour behind it: birds and the house stand on a pale wall (`blue-soft`, an app’s `soft`), on the paint, or on `dusk` at night. Never on white, and never straight on the night ground.
- A bird is at least 96 px tall. Smaller than that, use an icon.
- Resize with `size()`, so the small lines (feathers, a smile) keep their weight.
