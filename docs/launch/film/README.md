# OwnWing's launch film

The gallery video for Product Hunt and ownwing.app (`docs/launch/product-hunt.md`): 155.1 s, 1920×1080 at 60 fps, plus a
1080×1080 cut and a 720p preview under 25 MB. Made with HyperFrames (never Remotion) in the product-motion house style:
one stage drawn by a pure `E.render(t)`, white canvas, OwnWing's interfaces built as HTML components, one narrating
voice word-synced to the picture, and open-licence music. The shot list and every keyed word: `DIRECTION.md`.

## What it says
The narrator says what people complain about (`research.md`: storage full and the price up, an account disabled with
the photos in it, an AI reading private documents; hard to leave, half the family on another phone) and then what
happens when you host it yourself: a home server, but every app means redoing the plumbing (ten apps, ten logins)
→ "Meet OwnWing", the mark assembling and
its wing beating on the word ("Your agentic private cloud") → six apps as a start, and your coding agent builds the custom apps your family needs → Photos (phone backup in full quality, faces and pets, places, memories,
shared albums, the family library, all on your own disk) → Files (sharing and links, every version, the Vault, search
inside documents, AI search on your own hardware, Finder, File Explorer, the phones' pickers, under a name of your own, "Rivera Cloud") → Calendar,
Reminders and Contacts synced with the phones' own apps, and your Google or Outlook calendar (`docs/calendar.md`: `.ics`
import and subscriptions) →  Notes written together, live, and offline, imported from Notion, Evernote or Google Keep (`docs/notes.md`) → one sign-in with
Face ID, Touch ID, Windows Hello, a fingerprint or whatever quick sign-in the device has (passkeys), an account each →
native apps on the web, iPhone, Android, Mac and Windows, 53 languages, free and open source → `npx ownwing install`
and the coding agent's `/ownwing init`, on a laptop, a server or a NAS → **the headline**: "An app that plans my meals
and tracks my gym workouts", said and typed to a coding agent, becomes Fit, an OwnWing app (`./ownwing ext new`, the
extension SDK) on the web, iPhone and Android: today's meals with calories and macros, the day's workout with sets and
reps, a progress chart → a Rust engine underneath → Claude Code working in the apps over OwnWing's MCP gateway → the
logo, its wing beating once more, and the line "Your agentic private cloud."

The narration lines are `vo/script.json` (26 lines, one voice). The on-screen words are key words and chips, not a
transcript.

## Where the pictures come from (no screenshots)
- Every interface is an HTML component in `assets/js/ui.js`, built once at boot into the stage's hosts and animated
  piece by piece (`.rv` items in order, ids for the rest): the app shell every OwnWing web app shares (grey canvas,
  side column with the app's mark, white main card; `apps/files/web/src/styles/tokens.css`), the iPhone and Android
  frames, and each screen named above. Made-up data only (alice, Bob, Carol, Dan, `example.com`). The Fit app is the
  film's example of what an extension can be; it is not in the repository.
- Photos in the grids: the CC0 demo library from ownwing.app (`docs/site/public/photos/`, StockSnap via Openverse, CC0
  1.0; `docs/site/public/shots/credits.txt`), copied to `assets/photos/`.
- Marks: `docs/brand/` (OwnWing, the six apps); Fit's tile (`assets/marks/fit.svg`) is drawn for the film in the family's
  style. The OwnWing mark and logo are inlined from `docs/brand/`'s own paths by `tools/marks_inline.py`, split into the tile,
  the cloud (traced, then filled) and the wing's three feathers, which unfold and beat (`E.wing` in `shots-a.js`).

## Sound
- **One voice** (v4): the narrator, `narrator-m`, a deep, energetic male voice, cloned line by line from one reference
  (`vo/voices.sh 1,2,3,4`; a changed line: delete its takes, `vo/voices.sh 1,2,3,4,5,6,7,8 <ids>`), picked by measurement
  (WER, Whisper confidence, language probability, pace: `vo/choice.json`, then the shortest take as accurate and nearly
  as confident, `vo/fast_pick.py`), sped up 1.05× with the pitch kept, word times `vo/words.json`. The reference is the 1.7B
  CustomVoice speaker "aiden" read with `vo/voices/narrator-m.instruct.txt` (`vo/custom.py`; pitch about 120 Hz).
  v3 had a second, designed young woman for the complaints; the owner found it annoying and too artificial, so
  the complaints are now the narrator's, in the second person. Auditions for a calmer, more natural second voice
  (`vo/audition.py`, candidates in `vo/auditions/candidates.json`: CustomVoice speakers with a calm instruction, VoiceDesign
  briefs), measured in `vo/auditions/scores.json`; the three best are `vo/auditions/finalist-*.wav` (git-ignored with the
  other media) and a second voice can return by giving lines `"voice": "<name>"` in `script.json`.
  Nobody here can listen: the voice and the picks still wait for the owner's ear.
- **Listen-check by Whisper** on the delivered mix (`vo/mix_wer.py` → `vo/mix-wer.json`): 1.0 % WER (v4), the misses only numbers written as digits ("10", "12"), "phone's" for "phones'" and "disc" for "disk"; the voices sit 8.1–10.7 dB over the ducked music.
- **Music**: "Inspired" by Kevin MacLeod (incompetech.com), licensed under CC BY 4.0,
  https://incompetech.com/music/royalty-free/mp3-royaltyfree/Inspired.mp3 (licence:
  https://creativecommons.org/licenses/by/4.0/), ISRC USUAN1600022; 120.001 BPM, unstretched, from its bar 0, its own
  ending joined on a bar line so its final hit lands on the end card. Put the attribution line in the video's
  description. Ducked under the voices by `mix_master.py` (`audio/mix.json`), mastered to −14 LUFS.
- **Sound effects** (HyperFrames' media-use library, `CREDITS.md` there): a riser into "Meet OwnWing", a cinematic
  whoosh and a bass impact on the word as the wing beats, a whoosh and a softer impact on the last "OwnWing".
- Fonts: Geist and Geist Mono (SIL Open Font License 1.1).

## Re-render
From this folder, with `PM=~/.claude/skills/product-motion`, `PY="$HOME/projects/forage/.venv/bin/python -I"` and the
HyperFrames plugin launcher as `L` (`node <plugin root>/skills/hyperframes/scripts/plugin-cli.mjs`, run with
`HYPERFRAMES_SKIP_SKILLS=1`):

```sh
curl -o audio/music/sources/Inspired.mp3 https://incompetech.com/music/royalty-free/mp3-royaltyfree/Inspired.mp3
VO_LANG=en vo/voices.sh 1,2,3,4                              # the narrator → vo/final/*.wav (1.05× pace), vo/words.json
python3 audio/beat_anchor.py                                 # « Meet OwnWing » and the last « OwnWing » on the beat; plan.js
python3 audio/make_bed.py && $PY $PM/scripts/audio/music_bed.py audio/bed.json
$PY $PM/scripts/audio/mix_master.py audio/mix.json          # the mastered stems in assets/audio/
$L check && $L render --fps 60 --quality high --output renders/ownwing-launch-60fps.mp4
ffmpeg -i renders/ownwing-launch-60fps.mp4 -ac 1 -ar 16000 vo/mix-check.wav && cp assets/js/plan.js vo/plan-check.js
VO_LANG=en vo/run-gpu.sh mix_wer.py vo/mix-check.wav vo/plan-check.js
```

The GPU wrapper `$PM/scripts/hf-gpu-any.sh render --browser-gpu --gpu --fps 60 --quality high --workers 10 …` renders
it in a couple of minutes. Bring the delivered file to −14 LUFS if the render measures louder (`ffmpeg -i in.mp4 -map 0
-c:v copy -af volume=<−x>dB -c:a aac -b:a 192k -movflags +faststart out.mp4`). The square cut is the centred
1080×1080 crop (`-vf "crop=1080:1080:420:0"`), a rough cut: wide moments are clipped at the sides. The preview:
`ffmpeg -i renders/ownwing-launch-60fps.mp4 -vf "scale=1280:720:flags=lanczos,fps=30" -c:v libx264 -preset slow
-b:v 1300k -maxrate 1800k -bufsize 3600k -c:a aac -b:a 128k -movflags +faststart renders/ownwing-launch-preview-720p.mp4`.

Renders, the stems, the downloaded music and the raw takes stay out of git (`.gitignore`).
