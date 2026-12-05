-- Photos catalogue, schema version 1. Applied by db::migrate when PRAGMA user_version < 1.
-- The library files are the truth; this database adds identity (asset ids that survive renames and
-- moves), derived data (thumbnails, embeddings, faces) and app-only state (favorites, albums, people).

CREATE TABLE asset (
  id            INTEGER PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('photo','video','live')),
  status        TEXT NOT NULL DEFAULT 'present' CHECK (status IN ('present','missing','trashed')),
  missing_since INTEGER,                 -- unix seconds; cleaned up 30 days later
  trashed_at    INTEGER,
  -- when the picture was taken, as local wall-clock seconds (naive time read as UTC) so days group
  -- the way the photographer lived them; tz_offset (minutes) when the file records one
  taken_at      INTEGER NOT NULL,
  tz_offset     INTEGER,
  taken_src     TEXT NOT NULL,           -- exif | quicktime | filename | createdate | folder | mtime
  width         INTEGER NOT NULL DEFAULT 0,  -- as displayed (orientation applied)
  height        INTEGER NOT NULL DEFAULT 0,
  orientation   INTEGER NOT NULL DEFAULT 1,
  duration_ms   INTEGER,
  mime          TEXT NOT NULL,
  make          TEXT, model TEXT, lens TEXT,
  fnumber REAL, exposure REAL, iso INTEGER, focal REAL,
  lat REAL, lon REAL, alt REAL,
  place_id      INTEGER,
  description   TEXT,
  video_codec   TEXT,
  favorite      INTEGER NOT NULL DEFAULT 0,
  archived      INTEGER NOT NULL DEFAULT 0,
  media_hash    TEXT,                    -- hash of image/stream data only (exiftool ImageDataHash)
  pixel_hash    INTEGER,                 -- 64-bit dHash of the picture, the fallback matcher
  thumb_key     INTEGER,                 -- 64-bit key: blake3(media_hash, orientation); names thumbnails
  thumbhash     BLOB,
  avg_color     INTEGER,                 -- 0xRRGGBB
  thumbs_ok     INTEGER NOT NULL DEFAULT 0,
  live_id       TEXT,                    -- Apple ContentIdentifier (pairs a Live Photo's HEIC and MOV)
  live_video_id INTEGER REFERENCES asset(id) ON DELETE SET NULL,  -- on the photo: its motion part
  hidden_part   INTEGER NOT NULL DEFAULT 0,  -- the MOV half of a Live Photo: not shown on its own
  stack_id      INTEGER,
  created_at    INTEGER NOT NULL,
  updated_at    INTEGER NOT NULL
);
CREATE INDEX asset_timeline ON asset(taken_at DESC) WHERE status = 'present' AND hidden_part = 0;
CREATE INDEX asset_media ON asset(media_hash);
CREATE INDEX asset_pixel ON asset(pixel_hash);
CREATE INDEX asset_live ON asset(live_id) WHERE live_id IS NOT NULL;
CREATE INDEX asset_status ON asset(status);
-- asset_stack (stack_id) is added by migration v5 in db.rs

-- One row per path in the library. Renames and moves change rel_path; the asset stays.
CREATE TABLE file (
  id        INTEGER PRIMARY KEY,
  asset_id  INTEGER NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  rel_path  TEXT NOT NULL UNIQUE,
  folder    TEXT NOT NULL,               -- rel_path's directory ('' for the root)
  size      INTEGER NOT NULL,
  mtime_ns  INTEGER NOT NULL,
  ctime_ns  INTEGER NOT NULL,
  inode     INTEGER NOT NULL,
  file_hash TEXT,                        -- blake3 of the whole file: change and exact-copy detection only
  role      TEXT NOT NULL DEFAULT 'main' CHECK (role IN ('main','sidecar')),
  seen_at   INTEGER NOT NULL
);
CREATE INDEX file_asset ON file(asset_id);
CREATE INDEX file_folder ON file(folder);
CREATE INDEX file_hash ON file(file_hash);
CREATE INDEX file_inode ON file(inode);

CREATE TABLE album (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT,
  cover_asset_id INTEGER REFERENCES asset(id) ON DELETE SET NULL,
  smart_rule TEXT,                       -- JSON for smart albums (person, place, …); NULL = manual
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE TABLE album_asset (
  album_id INTEGER NOT NULL REFERENCES album(id) ON DELETE CASCADE,
  asset_id INTEGER NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  added_at INTEGER NOT NULL, PRIMARY KEY (album_id, asset_id)
) WITHOUT ROWID;
CREATE INDEX album_asset_rev ON album_asset(asset_id);

CREATE TABLE person (
  id INTEGER PRIMARY KEY, name TEXT, hidden INTEGER NOT NULL DEFAULT 0,
  cover_face_id INTEGER, birth_date TEXT, created_at INTEGER NOT NULL
);
CREATE TABLE face (
  id INTEGER PRIMARY KEY,
  asset_id INTEGER NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  person_id INTEGER REFERENCES person(id) ON DELETE SET NULL,
  x REAL NOT NULL, y REAL NOT NULL, w REAL NOT NULL, h REAL NOT NULL,  -- normalised 0..1, displayed orientation
  score REAL NOT NULL, embedding BLOB NOT NULL, assigned_by TEXT NOT NULL DEFAULT 'auto'
);
CREATE INDEX face_asset ON face(asset_id);
CREATE INDEX face_person ON face(person_id);

CREATE TABLE embedding (
  asset_id INTEGER NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  model TEXT NOT NULL, vec BLOB NOT NULL,  -- f16 little-endian, L2-normalised
  PRIMARY KEY (asset_id, model)
) WITHOUT ROWID;

CREATE TABLE place (
  id INTEGER PRIMARY KEY, geoname_id INTEGER UNIQUE, name TEXT NOT NULL,
  name_fr TEXT, name_ar TEXT, admin1 TEXT, country TEXT, lat REAL, lon REAL
);

CREATE TABLE edit (
  asset_id INTEGER PRIMARY KEY REFERENCES asset(id) ON DELETE CASCADE,
  ops TEXT NOT NULL,                     -- JSON edit stack
  original_path TEXT NOT NULL,           -- in appdata/originals
  updated_at INTEGER NOT NULL
);

-- Every change the app makes to the library, crash-safe: rows advance through states and are
-- replayed on start. Holds what undo needs.
CREATE TABLE file_op (
  id INTEGER PRIMARY KEY,
  batch TEXT,                            -- groups a multi-file action ("sorted 12 photos")
  kind TEXT NOT NULL,                    -- trash | restore | rename | move | meta | edit | revert | sort | purge
  asset_id INTEGER,
  src TEXT, dst TEXT,                    -- library-relative or appdata-relative paths
  state TEXT NOT NULL DEFAULT 'intent',  -- intent | copied | verified | removed | done | failed | undone
  detail TEXT,                           -- JSON: old values, hashes, error
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX file_op_state ON file_op(state) WHERE state NOT IN ('done','undone','failed');
CREATE INDEX file_op_batch ON file_op(batch);

CREATE TABLE share (
  id INTEGER PRIMARY KEY, token TEXT NOT NULL UNIQUE, title TEXT,
  album_id INTEGER REFERENCES album(id) ON DELETE CASCADE, asset_ids TEXT,
  password_hash TEXT, expires_at INTEGER, allow_download INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL
);

CREATE TABLE job (
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL, asset_id INTEGER, payload TEXT,
  state TEXT NOT NULL DEFAULT 'queued', attempts INTEGER NOT NULL DEFAULT 0, error TEXT,
  run_after INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL,
  UNIQUE (kind, asset_id)
);
CREATE INDEX job_queue ON job(state, kind, run_after);

CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT NOT NULL) WITHOUT ROWID;

CREATE VIRTUAL TABLE fts_asset USING fts5(
  name, folder, description, place, people, content='', contentless_delete=1, tokenize='trigram remove_diacritics 1'
);
