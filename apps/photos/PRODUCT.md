# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Rust where it is clearly faster (axum API server, file scanner and indexer, thumbnail pipeline on libvips, video on ffmpeg, with Intel Quick Sync when there is an Intel GPU), SQLite as the catalogue, machine-learning models through OpenVINO on an Intel GPU or the CPU. React 19 + Vite single-page app in TypeScript, GSAP for motion, Radix primitives, Sonner, Vaul, Solar icons, served as static files by the Rust server (no Node at runtime). Self-hosted with Docker Compose as part of OwnWing, behind the stack's reverse proxy at `photos.<domain>`; nothing needs to face the public internet. Responsive, installable as a PWA, and native in the OwnWing iPhone and Android apps. Called Photos in the code.

## Users

The people of one household, each with their own library in their own folder on the server (ADR 0006), signed in through OwnWing ID. They browse and search their own photos on the phone (on the couch, out with friends showing a picture, right after taking shots), on a laptop or desktop at home (sorting, renaming, moving, fixing dates, editing), and from wherever their server is reachable. Anyone else receives share links (an album or a few photos), optionally with a password and an expiry.

## Product Purpose

One private app for the whole photo library that works directly on the plain files in each person's `Photos` folder. Every action changes the real files, so it also shows up in Files, over a network share and in the terminal: deleting moves the file to a trash, renaming renames the file, moving moves it between folders, editing the date, place or description writes it into the file's metadata, and crop, rotate and adjustments are written into the file while the original stays recoverable. Changes made elsewhere (other apps, a network share, the terminal) are picked up on their own. It also files new uploads itself: a built-in sorter files phone uploads from Camera Uploads into the agreed folders by date and asks about what it cannot tell. On top of the files it adds what people want from Google and Apple Photos: a timeline by date taken, a viewer with gestures and video, smart search typed in French, English or Arabic, people, places on a map, memories and "on this day", albums, favorites, archive and sharing.

Success: people stop wanting Immich, Nextcloud Memories or Google Photos, because this app is faster than all of them on their library, never loses or silently changes a photo, and keeps people, albums and favorites attached when files are renamed or moved, whatever tool moved them.

## Positioning

Unlike Immich (which owns an upload library, cannot rename files, and whose edits never reach the original) and Nextcloud Memories (no iPhone app, no free-text search), Photos treats the folder tree as the source of truth: the app is a fast, intelligent view and editor over files that stay readable and usable without it. Identity follows the photo's content, not its path, so the catalogue survives moves made by any tool.

## Operating Context

- Libraries: tens of thousands of files over many years, from Android phones and iPhones: JPEG, HEIC, Apple ProRAW DNG, PNG, WebP, MP4 and MOV (Live Photo pairs, HEVC video).
- Folder layout: `Camera/YYYY/YYYY-MM/`, `Photos without camera info/YYYY/`, `Screenshots/YYYY/`, `Memes & graphics/YYYY/`, `Documents & receipts/YYYY/`, `To review/`. `Duplicates/` (exact copies set aside) and `Camera Uploads/` (the inbox: phone backups land in `Camera Uploads/<device>/YYYY/MM`, emptied within seconds by the sorter) are excluded from the library.
- Phone backup is Photos' own (2026-11-30): the OwnWing iPhone app's Photos › Backup sends the camera roll to the server by itself (`docs/decisions/0006-phone-backup.md`).
- Storage: Btrfs is the best fit (reflinks make trash, kept originals and test copies instant and free; snapshots guard the library); other filesystems work with `PHOTOS_ALLOW_NON_BTRFS=1`. Fast storage (an SSD) holds the catalogue and the thumbnails. The app writes as the folders' owner (`PHOTOS_USER`).
- Trash and the kept originals of edited photos live in an app folder on the same filesystem as the library, outside the people's folders, so other apps only ever show real photos. Trash empties after 30 days.
- Favorites, people, albums and archive state live in the app's catalogue only; they are not written into the files. Date taken, location, description and photo edits are always written into the files.
- Hardware: a home server or NAS, often shared with other services, so background work stays short and polite. An Intel GPU (`/dev/dri/renderD128`) is used when given (the stack's `compose.gpu.yaml`); otherwise everything runs on the CPU.

## Capabilities and Constraints

- Built-in sorter: inbox → Camera / Photos without camera info / Screenshots / Memes & graphics / Documents & receipts / To review, by date taken; duplicates to Duplicates; review queue and Tidy folder; files every new upload.
- Must have: timeline by date taken; viewer with gestures (swipe, pinch, swipe down to close) and video playback; multilingual smart search (French, English, Arabic); faces and people; map and places; memories and "on this day"; albums; favorites; archive; trash; sharing through links; file actions that reach the real files (delete to trash, rename, move between folders, edit date, location and description, crop, rotate and adjust with the original recoverable); pick up outside changes (inotify plus a periodic rescan); keep faces, albums and favorites attached across renames and moves by content hash.
- Smart features, all on the server (added 2026-11-28): the sorter learns from the person's own folders and pre-labels the To review photos it is sure about (the person applies); text in photos (OCR, FR/EN/AR) is searchable, and can be selected and copied right on the photo (like Live Text); ID documents and cards are kept private (off Home, Memories and share links); similar photos with the best shot picked and "More like this"; a written description of each photo; questions in plain language read into people, places, dates and kinds; each photo's score from quality and, once shown, the person's taste; "Same person?", "Maybe this person" and Pets.
- Compute is a constraint as much as speed: every model runs only where it can pay off (gated on what is already known), the existing library is worked through at night, GPU models live in a worker process that leaves when idle, and nothing is inferred twice.
- Performance is a top priority: very fast first paint and buttery scrolling on huge libraries, on every platform.
- Sign-in is OwnWing ID's (OpenID Connect); Photos has no password, passcode or passkey of its own.
- Never added: cloud processing of photos.
- Undecided: French or Arabic interface (English first, strings catalogued); writing favorites, people or albums into files as XMP (possible later as an export).

## Brand Commitments

- Name: Photos ("OwnWing Photos" where it stands alone), the suite's photo app (owner's decision, 2026-12-01; it was Photos from 2026-11-26, and the code keeps that name). Shown as "Photos" on the iPhone and Android home screens.
- The design quality of the suite's best web app, built with the Impeccable skill, matched: considered, calm, motion that explains change, light and dark both first-class.

## Evidence on Hand

A person's real library is the content: no sample data is needed except in automated tests, which use made-up or reflinked copies (never the real library). No logo or brand asset exists beyond the mark in `web/public/icons/`.

## Product Principles

1. The files are the truth. Every visible change is a change to a real file, and a file changed anywhere else is reflected here.
2. Nothing is lost. Deletes go to a trash, edits keep the original, every file operation is logged and undoable.
3. Identity follows the photo, not the path. Faces, albums and favorites stay attached through renames, moves and outside tools.
4. Speed is a feature. The library opens instantly and scrolls without a dropped frame; heavy work runs ahead of time, in the background, on the right hardware.
5. The photos lead. The interface recedes so the pictures carry the screen.

## Accessibility & Inclusion

WCAG AA contrast in light and dark themes, full keyboard use (grid, viewer, selection), reduced-motion support that keeps meaning, 16px minimum inputs on phones, right-to-left text handled correctly in Arabic searches, descriptions and file names.
