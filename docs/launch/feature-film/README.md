# The main film

A product reveal: 55 seconds, no voice, 1920×1080 at 60 fps, made with HyperFrames (never Remotion). What each bar shows, why,
and the rules are in `DIRECTION.md`; read it before changing a picture. The narrated introduction film is `../film/`.

## How it is built
- One stage (`compositions/stage.html`), drawn whole for any second by `assets/js/film.js`. Times are bars of the music (`B(4)` is
  the drop): `sentence` types and corrects the opening line, `dive` goes through the mark's door, `lay` and `inside` draw a page and its camera, `ASKS` is what is asked for, when it is sent and what comes back.
- `screens/` holds the product's real screens, 1440×900 at 2x, on made-up data (its photos are CC0:
  `docs/site/public/shots/credits.txt`). Parts that move are rectangles of a screen, listed in `film.js` (`APPS`, `GRID`, `CARDS`, `KITCHEN`, `THU`, `NEXT`…): a
  new screenshot needs them measured again. The running time is the one thing drawn over the screens, so that every device shows the same second.
- `node tools/assets.mjs` copies the screens, the logo and the fonts in (git-ignored copies: change them where they are made) and
  measures the sentences letter by letter into `assets/js/words.js`. Run it after changing a word.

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
$PM/scripts/hf-gpu-any.sh render --browser-gpu --gpu --fps 60 --quality high --workers 6 --output renders/picture.mp4
ffmpeg -i renders/picture.mp4 -i assets/audio/mix.wav -map 0:v -map 1:a -c:v copy -c:a aac -b:a 256k -movflags +faststart renders/feature.mp4   # the render plays the sound about 3 dB low
```
