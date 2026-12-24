# The introduction film: direction

## The idea
Your photos, files and plans live in somebody else's house, and you pay rent. A small bird with a big key helps you
move into a house of your own. Every app is a room in it, there is always space for one more, and at the end the
door is open: come on in.

It is told with the flock and the house (`docs/brand/flock/personas.md`) and the product's real screens.
Owen is in every part; the others come in when their job is the subject. Magnus the magpie is the landlord: he is
charming, he is never a named company, and he never has blue or gold.

## The story, part by part

| Part | Lines | What happens |
|---|---|---|
| 1 Rent (`compositions/rent.html`) | a1 a2 a3 | Owen's photo, file and calendar hop into Magnus's locked boxes. The rent bill unrolls to the floor. Night falls: one box as big as a wall, and Owen on the wrong side of it |
| 2 The key (`key.html`) | b1 b2 | The gold key falls and lights the page. The house rises, Owen takes the key in his beak and holds it up to the door, six windows light on « OwnWing », the door opens, Luna takes the roof |
| 3 Rooms (`rooms.html`) | c1 to c4 | Photos' window grows until it is the whole screen. Files, Calendar and Notes slide in over the one before, each plain with a floor in its own colour, so a logo and its screens never stand on their own colour |
| 4 Home (`home.html`) | d1 d2 | Home on a laptop, a gold line round your apps, today and the search as they are named. Mabel and the chicks come with their keys, and the iPhone and Android stand beside the web |
| 5 One more window (`build.html`) | e1 e2 e3 | The open window. A sentence is typed; Tap the woodpecker strikes three times with his hammer; the new window lights and becomes Pomodoro's real screens on every device |
| 6 Come on in (`end.html`) | f1 f2 | One command; Bill carries everything over, hop by hop. The whole flock lands under the logo |

## Rules
- **The voice leads.** Every hit is keyed to a spoken word: `at("c2", "files")` in `assets/js/kit.js`, from the placed
  narration in `assets/js/plan.js`. No number is typed by hand for something the voice says.
- **Flat paint, no outlines, straight edges.** The brand's colours only. No glow, blur, glass, gradient or water.
- **Things spring** (0.5 s, bounce 0.42). Words tip up from under a line, then stand still. A bird may sway.
- **Joins have a cause:** a window grows into the page, a page pushes the last one, the key brings the light.
- **Words on screen are titles, not subtitles**: at most six words, Gabarito, 100 px or more.
- **The product is real:** every screen is a picture of the app with made-up data (`alice`, `example.com`), never a mock-up.
- The logo stands free. App logos are tiles; in the house an app is a lit window.
