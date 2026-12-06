# Photos

OwnWing's photo library (called **Photos** in the code: this folder, the crate, the `PHOTOS_*`
variables, the images and the containers keep that name).

A fast, private photo library for your own server that works **directly on the plain files** in
each person's `Photos` folder. Every action changes the real files, so it also shows in Files, over
a network share and in the terminal; anything changed there shows here within seconds.

Served at the address you give it (`PHOTOS_PUBLIC_URL`, `https://photos.<domain>` in the OwnWing
stack) · installable as a PWA, and native in the OwnWing iPhone and Android apps.

## What it does

- **Library**: a timeline by date taken, laid out as day stories (dateline with the place, a lead
  photo, justified rows), small days packed side by side; three densities (pinch or ctrl + wheel), a
  year index you can drag or type into ("août 2023", "مارس 2024"). Photos with no date anywhere wait
  in a "No date" group; when the same picture exists elsewhere with a date, it borrows that date.
- **Viewer**: the photo lifts out of the grid; swipe, pinch and double-tap zoom (full resolution
  loads only when zoomed), swipe down to lay it back; videos (HEVC converted, on an Intel GPU when
  there is one, for browsers that need it), Live Photos (hold LIVE), keyboard shortcuts.
- **Changes that reach the files**: rename (Live Photo partner and sidecars follow), move between
  folders, date and time (set or shift), place, caption, rotation, and edits (crop, turn, straighten,
  light, colour, auto) with the original kept and Revert. Delete moves files to a trash outside the
  library for 30 days. Every change is logged and can be undone.
- **Search** in English, French or Arabic: the SigLIP2 image model (OpenVINO, on the GPU or the
  CPU), plus names, folders, captions, places and people. French and Arabic queries are also
  translated locally to English.
- **People** (faces found and grouped on your server; name, merge, hide), **Places** (a map on
  self-hosted tiles), **On this day**, **Albums**, **Favorites**, **Archive**, **Trash**,
  **Share links** (password, expiry, downloads).
- **Desk**: the built-in sorter files new phone uploads from `Camera Uploads` into Camera,
  Screenshots, Memes & graphics, Documents & receipts or Photos without camera info, by date;
  what it is unsure about waits for one tap. Tidy any folder the same way.
- **Folders**: the real tree, as it is on disk.
- **People of the house**: one sign-in (OwnWing ID) in front of one library per person, each in
  their own folder (ADR 0006).

## Layout

| Path | What |
|---|---|
| `server/` | Rust (axum, tokio, rusqlite, libvips, exiftool, ffmpeg): API, scanner, watcher, file operations, thumbnails, jobs, sorter, geocoding |
| `ml/` | photos-ml: OpenVINO (SigLIP2, Marian translation, SCRFD + ArcFace) on an Intel GPU or the CPU; `ml/bakeoff/` model and sorter calibration |
| `web/` | React 19 + Vite PWA (TypeScript, GSAP, Radix, Sonner, Solar icons, MapLibre) |
| `Dockerfile` | the image the OwnWing stack builds (services `photos`, `photos-ml`; an Intel GPU: the root's `compose.gpu.yaml`) |
| `scripts/` | test library, test/review servers, end-to-end file test, screenshots, places builder; `env.sh` holds this machine's settings |
| `docs/` | architecture, operations, decisions |
| `PRODUCT.md`, `DESIGN.md`, `.impeccable/` | product record and design system (Impeccable) |

## Develop

```bash
scripts/dev.sh cargo build --release          # Rust in the pinned dev container (photos-dev:1)
scripts/dev.sh cargo test --release
cd web && npm ci && npm run lint && npm run build
scripts/make-test-library.sh                  # ~260 real files as reflinks, zero risk
scripts/test-server.sh                        # http://127.0.0.1:8097 on the test library
python3 scripts/e2e-fileops.py                # every file operation, checked on disk
scripts/review-server.sh                      # read-only look at the real catalogue, :8098
```

The scripts read this machine's folders from the environment or from the repo-root
`local/env/photos.env` (git-ignored; `scripts/env.sh`): `PHOTOS_DEV_HOME` (caches and dev data, default
`~/.cache/ownwing/photos-dev`), `PHOTOS_TEST_ROOT` (test libraries, on the library's filesystem for
reflinks), `PHOTOS_LIBRARY` (the library the test copy is made from).

## Deploy

The OwnWing stack (the repo root's `compose.yaml`, `./ownwing`) runs Photos with everything else:
`docs/install.md` and `docs/configuration.md` at the repo root. Day-to-day operations are in
[docs/operations.md](docs/operations.md); how it works in [docs/architecture.md](docs/architecture.md).

## Credits

Icons: [Solar](https://www.figma.com/community/file/1166831539721848736) by 480 Design, licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). `web/src/icons.tsx` is generated from the pinned `@iconify-json/solar` package by `web/scripts/gen-icons.mjs` (only the icons the app uses; `weight` regular = Solar Linear, fill = Solar Bold, bold = Linear with a 2px stroke).
