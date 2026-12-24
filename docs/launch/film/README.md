# The introduction film

"A house of your own": the film for ownwing.app and Product Hunt, 1920×1080 at 60 fps with a 720p preview, made with
HyperFrames (never Remotion). The idea, the story part by part and the rules are in `DIRECTION.md`; read it before
changing a picture.

## How it is built
- `index.html` mounts six parts, one file each in `compositions/`. What they share is `assets/js/kit.js`: the second a
  word is said (`at("c2", "files")`), the brand's spring, titles, laptops and phones.
- `vo/script.json` is the narration (16 lines, one voice). `vo/words.json` has when each word is said, and
  `assets/js/plan.js` where each line and part sits in the film. Nothing the voice says is timed by hand.
- `node tools/assets.mjs` brings in the drawings (`docs/brand/flock/flock.js`), the logo, the fonts, the launch gallery's
  screens and Pomodoro's listing pictures. They are git-ignored copies: change them where they are made.
- All data on the screens is made up.

## Sound
- **Voice**: `narrator-m`, an artificial voice made on this machine (Qwen3-TTS's stock speaker "aiden", no real person's
  voice), five takes a line. The take is picked by measurement (`vo/choose.py`: said
  right, clear, steady pace) and played as it was recorded.
- **Music**: "Inspired" by Kevin MacLeod (incompetech.com), licensed under CC BY 4.0
  (https://creativecommons.org/licenses/by/4.0/). Put that line in the video's description. Cut on bar lines, never
  stretched, ducked under the voice.
- **Effects**: HyperFrames' media-use library (its `CREDITS.md`), each on something that moves (`audio/mix.json`).
- The mix is mastered to −14 LUFS.

## Render it again
From this folder, with `PM=~/.claude/skills/product-motion` and `PY="$HOME/projects/forage/.venv/bin/python -I"`:

```sh
node tools/assets.mjs
curl --create-dirs -o audio/music/sources/Inspired.mp3 https://incompetech.com/music/royalty-free/mp3-royaltyfree/Inspired.mp3
VO_LANG=en vo/voices.sh 1,2,3,4,5                # the voice; a changed line: delete its takes, then pass its id too
python3 audio/beat_anchor.py                     # the key, « OwnWing » and the last « OwnWing » land on the beat
python3 audio/make_bed.py && $PY $PM/scripts/audio/music_bed.py audio/bed.json
$PY $PM/scripts/audio/mix_master.py audio/mix.json && node tools/time.mjs      # the sound, then the parts laid on it
$PM/scripts/hf-gpu-any.sh check
$PM/scripts/hf-gpu-any.sh render --browser-gpu --gpu --fps 60 --quality high --workers 10 --output renders/ownwing-film.mp4
ffmpeg -i renders/ownwing-film.mp4 -c:v copy -af volume=-3dB -c:a aac -b:a 256k -movflags +faststart renders/ownwing-film-1080p60.mp4   # mono played in stereo is 3 dB louder
```

Then listen by measurement: `vo/mix_wer.py` reads the finished film back with Whisper, line by line. The film of
2026-12-24 (1:30) reads back without a wrong word. Only a person can say whether the voice is pleasant.
