# Architecture

Photos is called Photos in the code (the `photos` and `photos-ml` containers, the `photos` binary).

```
iPhone / Android / desktop (PWA)
      │ HTTPS
reverse proxy ── photos.<domain> ──► photos (Rust, :8080, no host port)
                                             ├─ web app (static, immutable hashed assets)
                                             ├─ API + media (thumbnails, previews, originals, video)
                                             ├─ scanner + watcher (inotify, root polling, nightly rescan)
                                             ├─ file operations (op log, undo, crash replay)
                                             ├─ jobs: thumbnails, video proxies, places, embeddings, faces
                                             ├─ sorter (Camera Uploads → library folders)
                                             └─► photos-ml (Python, OpenVINO on an Intel GPU or the CPU, internal network)
<users>/<username>/Photos   the library, the truth (rw as the folder's owner, PHOTOS_USER)
PHOTOS_APPDATA/               trash/, originals/ (edits, metadata backups), db-backups/
PHOTOS_DATA/                  catalog.db, thumbs/, video/, full/, faces/
PHOTOS_MODELS/                ov/ (SigLIP2), faces/ (ONNX), hf/ (translation), geo/, map/
```

## Identity: photos keep their faces, albums and favorites through renames and moves

- `asset` is the photo; `file` is a path. Renames and moves change `file.rel_path` only.
- `media_hash` = exiftool `ImageDataHash` (image or stream data only). It survives date, place,
  caption and orientation edits (verified for JPEG, HEIC, DNG, PNG, WebP, MP4, MOV). Thumbnails,
  embeddings and faces are keyed on it, so editing metadata never invalidates them.
- Watcher order of evidence: inotify rename pairs; then same inode + size (a move by another tool);
  then `media_hash` (copy + delete in either order, held 30 s before anything is called missing);
  then a 64-bit dHash + date + dimensions for "moved and modified". Same path with a different
  picture becomes a new asset.
- Some NAS ACLs (one vendor's ugacl, seen in 2026) refuse an inotify watch on the library root itself, so
  every folder below it is watched and the root is re-listed every 5 s. A queue overflow triggers a full
  scan; the nightly rescan (01:00, after the catalogue backup) catches anything else by
  size/mtime/ctime/inode, hashing only what changed.
- Safety: bind mounts refuse to create missing host paths, the library root must be the Btrfs volume
  and non-empty, and a scan or burst of events that would mark more than 5% of the library missing
  is refused (the app shows a banner instead).

## File operations

Every change is a row in `file_op` advanced through intent → copied → verified → removed → done and
replayed on start. Renames use `renameat2(RENAME_NOREPLACE)`, so nothing is ever overwritten.
Trash = Btrfs reflink into `<appdata>/trash/<asset>/` + unlink (instant, no extra space).
Metadata writes go through exiftool into a hidden `.<name>.photos.part` (ignored by this app and by
other apps' live scans) and are renamed over the original; a reflink of the previous file is kept for
30 days. Edits render from the kept original in `originals/<asset>/`; RAW files are never overwritten.

## Performance

- Timeline index: 32 bytes per photo (id, thumbnail key, date, size, flags, colour), ETag-cached;
  the browser lays out the whole library at once in a Web Worker.
- Grid: pooled tiles positioned once and moved by native scrolling; images load when a fling slows;
  the average colour, then a thumbhash, hold the space.
- Thumbnails: 128/360/720 px WebP + 2560 px JPEG preview per picture, generated once, cached
  immutable; Display P3 kept. Full resolution only on zoom.
- Search: all 1152-d embeddings in RAM, brute-force SIMD scan (≈11k × 1152 in a few ms).
- Background work runs at low priority; the ML service serialises GPU work (concurrent compile +
  inference deadlocked the OpenVINO GPU plugin) and restarts itself if a request sticks.

## Models

See [decisions/0001-search-model.md](decisions/0001-search-model.md) (SigLIP2 so400m chosen by a
bake-off on the library in three languages) and [decisions/0002-sorter.md](decisions/0002-sorter.md)
(sorter rules and calibration). Faces: InsightFace buffalo_l (SCRFD-10G + ArcFace r50; research
licence, personal use only: not covered by OwnWing's MIT licence, see operations.md § ML models), DBSCAN-style grouping (cosine ≥ 0.5, ≥ 3 faces); faces the owner placed by
hand are never moved by the clustering. Places: GeoNames towns (CC BY 4.0) with French and Arabic
names. Map: Protomaps planet extract (world to zoom 7, zoom 15 around the photos), © OpenStreetMap.
