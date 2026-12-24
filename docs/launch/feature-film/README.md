# The feature film

"One thing, always in the middle": 55 seconds, no voice, 1920×1080 at 60 fps, made with HyperFrames (never Remotion).
The idea, bar by bar, and the rules are in `DIRECTION.md`; read it before changing a picture. The narrated introduction
film is `../film/`.

## How it is built
- One stage (`compositions/stage.html`), drawn whole for any second by `assets/js/film.js`: `pose` is where the one shape
  goes and when, `inHero` what is inside it, `said` the sentences it sits in. Times are bars of the music (`B(4)` is the drop).
- `node tools/assets.mjs` brings in the drawings (`docs/brand/flock/flock.js`), the logo, the fonts, the launch gallery's
  screens and two listings' screens, and measures the words. The copies are git-ignored: change them where they are made.
- A screen builds itself from its own picture: its parts are rectangles in `film.js` (`PHOTOS`, `FILES`, `WEEK`, `HOME`).
  A new screenshot needs them measured again.
- All data on the screens is made up.

## Sound
- **Music**: "Werq" by Kevin MacLeod (incompetech.com), licensed under CC BY 4.0
  (https://creativecommons.org/licenses/by/4.0/). Put that line in the video's description. Cut on bar lines, never
  stretched: its bars 45 to 64, then 73 to the end.
- **Effects**: HyperFrames' media-use library (its `CREDITS.md`), each on something that moves (`CUES` in `audio/mix.py`).
- Mastered to −14 LUFS (`audio/mix-report.json`).

## Render it again
From this folder, with `PM=~/.claude/skills/product-motion` and `SFX` the folder of HyperFrames' effects
(`skills/media-use/audio/assets/sfx` in the plugin):

```sh
node tools/assets.mjs
curl --create-dirs -o audio/music/Werq.mp3 https://incompetech.com/music/royalty-free/mp3-royaltyfree/Werq.mp3
python3 audio/mix.py "$SFX"
$PM/scripts/hf-gpu-any.sh check --browser-gpu
$PM/scripts/hf-gpu-any.sh render --browser-gpu --gpu --fps 60 --quality high --workers 10 --output renders/feature.mp4
```
