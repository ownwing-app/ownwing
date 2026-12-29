//! Phone backup protocol tests, on a throwaway library in the temp folder (never the real share).
use super::*;
use crate::scan::Ctx;
use base64::Engine;
use std::path::Path as FsPath;

const TINY: &[u8] = include_bytes!("../../testdata/backup/tiny.jpg");
const NODATE: &[u8] = include_bytes!("../../testdata/backup/nodate.jpg");
const MOV: &[u8] = include_bytes!("../../testdata/backup/tiny.mov");

struct T {
    ctx: Ctx,
    root: PathBuf,
}
impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn setup() -> T {
    let root = std::env::temp_dir().join(format!("photos-backup-test-{}", random_id()));
    let (lib, app, data) = (root.join("photos"), root.join("appdata"), root.join("data"));
    for d in [&lib, &app, &data] {
        std::fs::create_dir_all(d).unwrap();
    }
    let db = crate::db::Db::open(&data.join("catalog.db"), 2).unwrap();
    let exif = crate::exif::ExifPool::new(1).unwrap();
    let ctx = Ctx { db, exif, library: lib, appdata: app, data, expected: Default::default(), generation: Default::default() };
    ctx.db.write(|c| {
        db::kv_set(c, "backup_free_floor", "0")?;
        db::kv_set(c, "backup_chunk_size", "4096")?;
        db::kv_set(c, "sorter_mode", "off")?;
        Ok(())
    }).unwrap();
    T { ctx, root }
}

fn sha(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}
fn digest(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

fn device(t: &T, iid: &str, name: &str) -> i64 {
    register(&t.ctx, &DeviceIn { install_id: iid.into(), name: name.into(), model: Some("iPhone17,1".into()) }).unwrap()["id"].as_i64().unwrap()
}

fn res(role: &str, name: &str, bytes: &[u8]) -> ResourceIn {
    ResourceIn { role: role.into(), name: name.into(), size: bytes.len() as i64, sha256: sha(bytes) }
}

fn manifest(dev: i64, key: &str, resources: Vec<ResourceIn>) -> AssetIn {
    AssetIn { device: dev, key: key.into(), taken: None, tz: None, lat: None, lon: None, favorite: false, resources, again: false }
}

/// Send every chunk of every resource (in reverse order, to prove order does not matter) and run
/// the whole-file check the way the HTTP handler would.
fn send_all(t: &T, begun: &Value, files: &[&[u8]]) -> String {
    let mut fin = None;
    for (r, bytes) in begun["resources"].as_array().unwrap().iter().zip(files) {
        let up = r["upload"].as_str().unwrap();
        let chunk = r["chunk_size"].as_i64().unwrap() as usize;
        for i in r["missing"].as_array().unwrap().iter().rev() {
            let i = i.as_i64().unwrap() as usize;
            let part = &bytes[i * chunk..((i + 1) * chunk).min(bytes.len())];
            let d = write_chunk(&t.ctx, up, i as i64, &digest(part), part).unwrap();
            if d.finalize.is_some() {
                fin = d.finalize;
            }
        }
    }
    finalize(&t.ctx, fin.expect("the last chunk claims the check")).unwrap()
}

fn exists(t: &T, rel: &str) -> bool {
    t.ctx.library.join(rel).exists()
}

fn staging_count(t: &T) -> usize {
    std::fs::read_dir(t.ctx.library.join(STAGING)).map(|r| r.count()).unwrap_or(0)
}

fn padded(n: usize) -> Vec<u8> {
    let mut v = TINY.to_vec();
    v.extend((0..n).map(|i| (i % 251) as u8));
    v
}

#[test]
fn names_are_made_safe() {
    assert_eq!(folder_name("Alex's iPhone"), "Alex's iPhone");
    assert_eq!(folder_name("../../etc"), "etc");
    assert_eq!(folder_name(". .hidden"), "hidden");
    assert!(!folder_name("../../etc").contains('/'));
    assert!(!folder_name("../../etc").starts_with('.'));
    assert_eq!(folder_name("a/b\\c:d"), "a b c d");
    assert_eq!(folder_name("   "), "iPhone");
    assert_eq!(folder_name("x\u{2215}y"), "x y");
    assert_eq!(folder_name(&"z".repeat(200)).len(), 60);
    for bad_name in ["../x.jpg", "a/b.jpg", ".x.jpg", "x.jpg.part", "x\0.jpg", "x\u{2215}y.jpg", "noext", ".jpg", "a\\b.jpg", "", "x\n.jpg"] {
        assert!(clean_name(bad_name).is_err(), "{bad_name:?} must be refused");
    }
    assert_eq!(clean_name(" IMG_0001.HEIC ").unwrap(), "IMG_0001.HEIC");
    assert!(role_allows("photo", "heic") && role_allows("raw", "dng") && role_allows("live_video", "mov"));
    assert!(!role_allows("photo", "mov") && !role_allows("raw", "jpg") && !role_allows("video", "exe") && !role_allows("evil", "jpg"));
}

#[test]
fn file_types_come_from_the_bytes() {
    assert_eq!(sniff(TINY), Some("jpeg"));
    assert_eq!(sniff(MOV), Some("video"));
    assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some("png"));
    assert_eq!(sniff(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic"), Some("heif"));
    assert_eq!(sniff(b"\0\0\0\x14ftypqt  \0\0\0\0qt  "), Some("video"));
    assert_eq!(sniff(b"II*\0\x08\0\0\0"), Some("tiff"));
    assert_eq!(sniff(b"MZ\x90\0 this is a program"), None);
    assert!(sniff_matches("jpeg", "jpg") && sniff_matches("tiff", "dng") && sniff_matches("heif", "heic"));
    assert!(!sniff_matches("jpeg", "png") && !sniff_matches("video", "jpg"));
}

#[test]
fn content_digest_header() {
    let d = digest(b"hello");
    let b = base64::engine::general_purpose::STANDARD.encode(d);
    assert_eq!(parse_digest(&format!("sha-256=:{b}:")), Some(d));
    assert_eq!(parse_digest(&format!("sha-512=:AAAA:, sha-256=:{b}:")), Some(d));
    assert_eq!(parse_digest("sha-256=:bm90IDMyIGJ5dGVz:"), None);
    assert_eq!(parse_digest("md5=:x:"), None);
}

#[test]
fn devices_register_once_and_get_their_own_folder() {
    let t = setup();
    let a = device(&t, "install-aaaa-1111", "Alex's iPhone");
    assert_eq!(device(&t, "install-aaaa-1111", "renamed on the phone"), a, "same install id, same device");
    let b = device(&t, "install-bbbb-2222", "Alex's iPhone");
    assert_ne!(a, b);
    let o = overview(&t.ctx).unwrap();
    let folders: Vec<&str> = o["devices"].as_array().unwrap().iter().map(|d| d["folder"].as_str().unwrap()).collect();
    assert!(folders.contains(&"Camera Uploads/Alex's iPhone") && folders.contains(&"Camera Uploads/Alex's iPhone (2)"));
    assert!(register(&t.ctx, &DeviceIn { install_id: "../../x".into(), name: "x".into(), model: None }).is_err());
    let v = update_device(&t.ctx, b, &DevicePatch { name: Some("Work phone".into()), paused: Some(true) }).unwrap();
    assert_eq!(v["folder"], "Camera Uploads/Work phone");
    assert_eq!(v["paused"], true);
    assert_eq!(o["destination"], "Camera Uploads");
    assert_eq!(o["chunk_size"], 4096);
}

#[test]
fn a_photo_goes_up_in_chunks_out_of_order_and_lands_in_the_inbox() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "Alex's iPhone");
    let big = padded(10_000); // three 4 KiB chunks
    let begun = begin(&t.ctx, &manifest(dev, "A1/L0/001", vec![res("photo", "IMG_0001.JPG", &big)])).unwrap();
    assert_eq!(begun["state"], "receiving");
    assert_eq!(begun["resources"][0]["chunks"], 3);
    assert_eq!(begun["resources"][0]["missing"], json!([0, 1, 2]));
    // resume: chunk 2 arrives, then the same manifest answers only what is missing
    let up = begun["resources"][0]["upload"].as_str().unwrap().to_string();
    let last = &big[8192..];
    write_chunk(&t.ctx, &up, 2, &digest(last), last).unwrap();
    write_chunk(&t.ctx, &up, 2, &digest(last), last).unwrap(); // a retry is harmless
    let again = begin(&t.ctx, &manifest(dev, "A1/L0/001", vec![res("photo", "IMG_0001.JPG", &big)])).unwrap();
    assert_eq!(again["id"], begun["id"]);
    assert_eq!(again["resources"][0]["missing"], json!([0, 1]));
    assert_eq!(send_all(&t, &again, &[&big]), "placed");
    let rel = "Camera Uploads/Alex's iPhone/2026/05/IMG_0001.JPG";
    assert!(exists(&t, rel), "dated by the file's own EXIF");
    assert_eq!(std::fs::read(t.ctx.library.join(rel)).unwrap(), big);
    assert_eq!(staging_count(&t), 0);
    let a = get_asset(&t.ctx, begun["id"].as_i64().unwrap()).unwrap();
    assert_eq!(a["state"], "placed", "the sorter is off: it waits in the inbox");
    // the same bytes are never asked for again, by this phone or another
    let other = device(&t, "install-bbbb-2222", "iPad");
    let c = check(&t.ctx, &CheckIn { device: other, items: vec![CheckItem { key: "k".into(), sha256: Some(sha(&big)), name: None, taken: None, w: None, h: None, kind: None }] }).unwrap();
    assert_eq!(c["results"][0]["state"], "have");
    let b = begin(&t.ctx, &manifest(other, "other-key", vec![res("photo", "IMG_0001.JPG", &big)])).unwrap();
    assert_eq!(b["state"], "have");
    let c = check(&t.ctx, &CheckIn { device: dev, items: vec![CheckItem { key: "A1/L0/001".into(), sha256: None, name: None, taken: None, w: None, h: None, kind: None }] }).unwrap();
    assert_eq!(c["results"][0]["state"], "have", "this phone's own key, after a reinstall");
}

#[test]
fn damaged_chunks_and_wrong_lengths_are_refused() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let big = padded(5000);
    let begun = begin(&t.ctx, &manifest(dev, "k", vec![res("photo", "IMG_0002.JPG", &big)])).unwrap();
    let up = begun["resources"][0]["upload"].as_str().unwrap();
    let part = &big[..4096];
    let status = |e: anyhow::Error| e.downcast_ref::<Refuse>().map(|r| r.0.as_u16()).unwrap_or(500);
    assert_eq!(status(write_chunk(&t.ctx, up, 0, &digest(b"something else"), part).err().unwrap()), 422);
    assert_eq!(status(write_chunk(&t.ctx, up, 0, &digest(&part[..100]), &part[..100]).err().unwrap()), 400);
    let long = [part, b"x"].concat();
    assert_eq!(status(write_chunk(&t.ctx, up, 0, &digest(&long), &long).err().unwrap()), 413);
    assert_eq!(status(write_chunk(&t.ctx, up, 9, &digest(part), part).err().unwrap()), 400);
    assert_eq!(status(write_chunk(&t.ctx, "0123456789abcdef01234567", 0, &digest(part), part).err().unwrap()), 404);
    assert_eq!(status(write_chunk(&t.ctx, "../../../etc/passwd00000", 0, &digest(part), part).err().unwrap()), 404);
}

#[test]
fn a_file_that_does_not_match_its_checksum_or_type_fails_and_is_cleaned_up() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    // the manifest promises other bytes than the chunks carry (each chunk is self-consistent)
    let mut r = res("photo", "IMG_0003.JPG", TINY);
    r.sha256 = sha(b"not these bytes");
    let begun = begin(&t.ctx, &manifest(dev, "k3", vec![r])).unwrap();
    assert_eq!(send_all(&t, &begun, &[TINY]), "failed");
    let a = get_asset(&t.ctx, begun["id"].as_i64().unwrap()).unwrap();
    assert_eq!(a["state"], "failed");
    assert!(a["error"].as_str().unwrap().contains("checksum"));
    assert_eq!(staging_count(&t), 0);
    assert!(!exists(&t, "Camera Uploads"));
    // a program renamed to .jpg
    let exe = b"MZ\x90\0\x03\0\0\0this program cannot be run in DOS mode".repeat(3);
    let begun = begin(&t.ctx, &manifest(dev, "k4", vec![res("photo", "IMG_0004.JPG", &exe)])).unwrap();
    assert_eq!(send_all(&t, &begun, &[&exe]), "failed");
    assert!(get_asset(&t.ctx, begun["id"].as_i64().unwrap()).unwrap()["error"].as_str().unwrap().contains("not the photo"));
    // a failed photo starts over when sent again
    let begun = begin(&t.ctx, &manifest(dev, "k4", vec![res("photo", "IMG_0004.JPG", &exe)])).unwrap();
    assert_eq!(begun["state"], "receiving");
}

#[test]
fn manifests_are_validated() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let try_ = |rs: Vec<ResourceIn>| begin(&t.ctx, &manifest(dev, "k", rs)).err().map(|e| format!("{e}")).unwrap_or_default();
    assert!(!try_(vec![]).is_empty());
    assert!(try_(vec![res("photo", "../IMG.JPG", TINY)]).contains("not a valid"));
    assert!(try_(vec![res("photo", "IMG.EXE", TINY)]).contains("cannot be"));
    assert!(try_(vec![res("photo", "A.JPG", TINY), res("photo", "B.HEIC", TINY)]).contains("own role"));
    let mut huge = res("video", "IMG.MOV", MOV);
    huge.size = MAX_FILE + 1;
    assert!(try_(vec![huge]).contains("too big"));
    let mut bad_sha = res("photo", "IMG.JPG", TINY);
    bad_sha.sha256 = "xyz".into();
    assert!(try_(vec![bad_sha]).contains("SHA-256"));
    assert!(begin(&t.ctx, &manifest(9999, "k", vec![res("photo", "IMG.JPG", TINY)])).is_err());
}

#[test]
fn a_live_photo_keeps_one_name_and_never_overwrites() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    // a different photo already has the name
    let dir = t.ctx.library.join("Camera Uploads/iPhone/2026/05");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("IMG_0005.JPG"), b"someone else").unwrap();
    let begun = begin(&t.ctx, &manifest(dev, "live", vec![res("photo", "IMG_0005.JPG", TINY), res("live_video", "IMG_0005.MOV", MOV)])).unwrap();
    assert_eq!(send_all(&t, &begun, &[TINY, MOV]), "placed");
    assert_eq!(std::fs::read(dir.join("IMG_0005.JPG")).unwrap(), b"someone else");
    assert!(dir.join("IMG_0005 (1).JPG").exists() && dir.join("IMG_0005 (1).MOV").exists(), "both halves share the free stem");
    assert!(!dir.join("IMG_0005.MOV").exists());
}

#[test]
fn missing_dates_and_places_are_filled_from_the_phone_never_overwritten() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let mut m = manifest(dev, "nodate", vec![res("photo", "IMG_0006.JPG", NODATE)]);
    m.taken = Some(1_700_000_000); // 2023-11-14 22:13:20 local
    m.tz = Some(-300);
    m.lat = Some(45.5);
    m.lon = Some(-73.6);
    let begun = begin(&t.ctx, &m).unwrap();
    assert_eq!(send_all(&t, &begun, &[NODATE]), "placed");
    let p = t.ctx.library.join("Camera Uploads/iPhone/2023/11/IMG_0006.JPG");
    let meta = t.ctx.exif.read(&p).unwrap();
    assert_eq!(meta.date_original.as_deref().map(|d| &d[..19]), Some("2023:11:14 22:13:20"));
    assert!((meta.lat.unwrap() - 45.5).abs() < 1e-4 && (meta.lon.unwrap() + 73.6).abs() < 1e-4);
    // a file with its own date keeps it
    let mut m = manifest(dev, "dated", vec![res("photo", "IMG_0007.JPG", TINY)]);
    m.taken = Some(1_700_000_000);
    let begun = begin(&t.ctx, &m).unwrap();
    send_all(&t, &begun, &[TINY]);
    let p = t.ctx.library.join("Camera Uploads/iPhone/2026/05/IMG_0007.JPG");
    assert_eq!(std::fs::read(&p).unwrap(), TINY, "untouched");
}

#[test]
fn the_sorter_files_it_at_once_and_it_reaches_the_catalogue() {
    let t = setup();
    // as on a new install: nobody chose a mode
    t.ctx.db.write(|c| Ok(c.execute("DELETE FROM kv WHERE k='sorter_mode'", [])?)).unwrap();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let mut m = manifest(dev, "fav", vec![res("photo", "IMG_0008.JPG", TINY)]);
    m.favorite = true;
    let begun = begin(&t.ctx, &m).unwrap();
    let id = begun["id"].as_i64().unwrap();
    assert_eq!(send_all(&t, &begun, &[TINY]), "placed");
    let filed = "Camera/2026/2026-05/IMG_0008.JPG";
    assert!(exists(&t, filed), "a camera photo goes to Camera/YYYY/YYYY-MM");
    assert!(!exists(&t, "Camera Uploads/iPhone/2026/05/IMG_0008.JPG"));
    assert_eq!(get_asset(&t.ctx, id).unwrap()["state"], "filed");
    // the watcher would index it; do what it does
    let st = library::stat(&t.ctx.library.join(filed)).unwrap();
    let mut rep = crate::scan::Report::default();
    crate::scan::reconcile(&t.ctx, vec![], vec![crate::scan::Found { rel: filed.into(), st, kind: library::Kind::Image }], vec![], false, &mut rep).unwrap();
    let a = get_asset(&t.ctx, id).unwrap();
    assert_eq!(a["state"], "done");
    let lib = a["asset_id"].as_i64().unwrap();
    let (fav, sha256): (i64, String) = t.ctx.db.read(|c| Ok(c.query_row(
        "SELECT a.favorite, f.sha256 FROM asset a JOIN file f ON f.asset_id=a.id WHERE a.id=?1", [lib], |r| Ok((r.get(0)?, r.get(1)?)))?)).unwrap();
    assert_eq!(fav, 1, "a favorite on the phone is a favorite in Photos");
    assert_eq!(sha256, sha(TINY), "the scan stores the SHA-256");
    let src = t.ctx.db.read(|c| source_of(c, lib)).unwrap();
    assert_eq!(src["device"], "iPhone");
}

#[test]
fn limits_pause_quota_and_space() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let status = |r: Result<Value>| r.err().and_then(|e| e.downcast_ref::<Refuse>().map(|x| x.0.as_u16())).unwrap_or(200);
    update_device(&t.ctx, dev, &DevicePatch { name: None, paused: Some(true) }).unwrap();
    assert_eq!(status(begin(&t.ctx, &manifest(dev, "p", vec![res("photo", "A.JPG", TINY)]))), 423);
    assert_eq!(report(&t.ctx, dev, &ReportIn { state: "uploading".into(), pending: 3, pending_bytes: 9, issues: 0, current: Some("A.JPG".into()) }).unwrap()["paused"], true);
    update_device(&t.ctx, dev, &DevicePatch { name: None, paused: Some(false) }).unwrap();
    t.ctx.db.write(|c| db::kv_set(c, "backup_quota_bytes", "100")).unwrap();
    assert_eq!(status(begin(&t.ctx, &manifest(dev, "q", vec![res("photo", "A.JPG", TINY)]))), 507);
    t.ctx.db.write(|c| {
        db::kv_set(c, "backup_quota_bytes", "0")?;
        db::kv_set(c, "backup_free_floor", &(1i64 << 42).to_string())
    }).unwrap();
    assert_eq!(status(begin(&t.ctx, &manifest(dev, "f", vec![res("photo", "A.JPG", TINY)]))), 507);
    t.ctx.db.write(|c| db::kv_set(c, "backup_free_floor", "0")).unwrap();
    assert_eq!(status(begin(&t.ctx, &manifest(dev, "ok", vec![res("photo", "A.JPG", TINY)]))), 200);
    let o = overview(&t.ctx).unwrap();
    assert_eq!(o["devices"][0]["report"]["pending"], 3);
    assert_eq!(o["devices"][0]["in_flight"], 1);
}

fn library_photo(t: &T, rel: &str, taken: i64, w: i64, h: i64) {
    t.ctx.db.write(|c| {
        c.execute("INSERT INTO asset(kind, taken_at, taken_src, width, height, mime, created_at, updated_at) VALUES('photo',?1,'exif',?2,?3,'image/heic',0,0)", params![taken, w, h])?;
        let id = c.last_insert_rowid();
        c.execute("INSERT INTO file(asset_id, rel_path, folder, size, mtime_ns, ctime_ns, inode, seen_at) VALUES(?1,?2,?3,1,0,0,?1,0)", params![id, rel, library::folder_of(rel)])?;
        Ok(())
    }).unwrap();
}

#[test]
fn nextcloud_era_copies_are_recognised_without_their_bytes() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    // Nextcloud named it by date; the phone calls it IMG_1234
    library_photo(&t, "Camera/2025/2025-07/25-07-04 18-30-00 0042.heic", 1_751_653_800, 4032, 3024);
    library_photo(&t, "Camera/2025/2025-07/IMG_2000.HEIC", 1_751_653_900 + 3600 * 5, 3024, 4032);
    let item = |key: &str, name: &str, taken: i64, w: i64, h: i64| CheckItem { key: key.into(), sha256: None, name: Some(name.into()), taken: Some(taken), w: Some(w), h: Some(h), kind: Some("photo".into()) };
    let r = check(&t.ctx, &CheckIn { device: dev, items: vec![
        item("a", "IMG_1234.HEIC", 1_751_653_800, 3024, 4032),  // same second, turned dimensions
        item("b", "IMG_1235.HEIC", 1_751_653_800, 3024, 4032),  // a burst: only one library photo there
        item("c", "IMG_2000.HEIC", 1_751_653_900, 3024, 4032),  // same name, five hours apart (time zone)
        item("d", "IMG_3000.HEIC", 1_751_653_901, 4032, 3024),  // one second off, other name: not it
        item("e", "IMG_2001.HEIC", 1_751_653_900, 3024, 4032),  // time zone shift but another name: not it
    ]}).unwrap();
    let states: Vec<&str> = r["results"].as_array().unwrap().iter().map(|x| x["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["likely", "missing", "likely", "missing", "missing"]);
    assert!(check(&t.ctx, &CheckIn { device: dev, items: vec![item("x", "x", 0, 1, 1); 501] }).is_err());
}

#[test]
fn unfinished_uploads_are_collected() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let begun = begin(&t.ctx, &manifest(dev, "old", vec![res("photo", "A.JPG", TINY)])).unwrap();
    let id = begun["id"].as_i64().unwrap();
    assert_eq!(staging_count(&t), 1);
    t.ctx.db.write(|c| {
        c.execute("UPDATE backup_asset SET updated_at=?2 WHERE id=?1", params![id, db::now() - 8 * 86400])?;
        Ok(())
    }).unwrap();
    // a stray staging file nobody knows, from two days ago
    let stray = t.ctx.library.join(STAGING).join("ffffffffffffffffffffffff.jpg");
    std::fs::write(&stray, b"x").unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(2 * 86400);
    std::fs::File::options().write(true).open(&stray).unwrap().set_modified(old).unwrap();
    assert_eq!(collect(&t.ctx).unwrap(), 2);
    assert_eq!(staging_count(&t), 0);
    assert_eq!(get_asset(&t.ctx, id).unwrap()["state"], "failed");
}

#[test]
fn forgetting_a_device_keeps_its_photos_and_hashes() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let begun = begin(&t.ctx, &manifest(dev, "a", vec![res("photo", "IMG_0009.JPG", TINY)])).unwrap();
    send_all(&t, &begun, &[TINY]);
    let pending = begin(&t.ctx, &manifest(dev, "b", vec![res("photo", "IMG_0010.JPG", NODATE)])).unwrap();
    assert_eq!(pending["state"], "receiving");
    forget_device(&t.ctx, dev).unwrap();
    assert!(exists(&t, "Camera Uploads/iPhone/2026/05/IMG_0009.JPG"));
    assert_eq!(staging_count(&t), 0);
    let again = device(&t, "install-cccc-3333", "iPhone");
    assert_eq!(begin(&t.ctx, &manifest(again, "a", vec![res("photo", "IMG_0009.JPG", TINY)])).unwrap()["state"], "have");
}

#[test]
fn backfill_hashes_older_files() {
    let t = setup();
    std::fs::create_dir_all(t.ctx.library.join("Camera")).unwrap();
    std::fs::write(t.ctx.library.join("Camera/old.jpg"), TINY).unwrap();
    library_photo(&t, "Camera/old.jpg", 0, 8, 6);
    assert_eq!(backfill_sha256(&t.ctx, 1 << 30).unwrap(), 1);
    let s: String = t.ctx.db.read(|c| Ok(c.query_row("SELECT sha256 FROM file", [], |r| r.get(0))?)).unwrap();
    assert_eq!(s, sha(TINY));
    assert_eq!(library::hash_file(FsPath::new(&t.ctx.library.join("Camera/old.jpg"))).unwrap().1, s);
    assert_eq!(backfill_sha256(&t.ctx, 1 << 30).unwrap(), 0);
}

/// What the watcher does when a file appears: catalogue it.
fn catalogue(t: &T, rel: &str) {
    let st = library::stat(&t.ctx.library.join(rel)).unwrap();
    let kind = if rel.to_lowercase().ends_with(".mov") { library::Kind::Video } else { library::Kind::Image };
    let mut rep = crate::scan::Report::default();
    crate::scan::reconcile(&t.ctx, vec![], vec![crate::scan::Found { rel: rel.into(), st, kind }], vec![], false, &mut rep).unwrap();
}

fn held(t: &T, dev: i64, files: &[(&[u8], i64)]) -> Vec<bool> {
    let files = files.iter().map(|(b, size)| HeldFile { size: *size, sha256: sha(b) }).collect();
    let r = verify(&t.ctx, &VerifyIn { device: dev, items: vec![HeldItem { key: "k".into(), files }] }).unwrap();
    r["results"][0]["held"].as_array().unwrap().iter().map(|v| v.as_bool().unwrap()).collect()
}

#[test]
fn free_up_space_only_trusts_what_the_library_holds_now() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let n = TINY.len() as i64;
    let begun = begin(&t.ctx, &manifest(dev, "live", vec![res("photo", "IMG_0020.JPG", TINY), res("live_video", "IMG_0020.MOV", MOV)])).unwrap();
    assert_eq!(send_all(&t, &begun, &[TINY, MOV]), "placed");
    // in the inbox but not catalogued yet: not confirmed
    assert_eq!(held(&t, dev, &[(TINY, n)]), [false]);
    assert_eq!(check(&t.ctx, &CheckIn { device: dev, items: vec![CheckItem { key: "x".into(), sha256: Some(sha(TINY)), name: None, taken: None, w: None, h: None, kind: None }] })
        .unwrap()["results"][0]["state"], "have", "check says have; verify is stricter");
    catalogue(&t, "Camera Uploads/iPhone/2026/05/IMG_0020.JPG");
    assert_eq!(held(&t, dev, &[(TINY, n), (MOV, MOV.len() as i64)]), [true, false], "the Live Photo's video is not catalogued yet");
    catalogue(&t, "Camera Uploads/iPhone/2026/05/IMG_0020.MOV");
    assert_eq!(held(&t, dev, &[(TINY, n), (MOV, MOV.len() as i64)]), [true, true]);
    // the wrong size, an unknown hash
    assert_eq!(held(&t, dev, &[(TINY, n + 1), (NODATE, NODATE.len() as i64)]), [false, false]);
    // trashed in Photos: the hash was backed up once, but the library no longer holds it
    let id: i64 = t.ctx.db.read(|c| Ok(c.query_row("SELECT asset_id FROM file WHERE sha256=?1", [sha(TINY)], |r| r.get(0))?)).unwrap();
    t.ctx.db.write(|c| { c.execute("UPDATE asset SET status='trashed' WHERE id=?1", [id])?; Ok(()) }).unwrap();
    assert_eq!(held(&t, dev, &[(TINY, n)]), [false]);
    t.ctx.db.write(|c| { c.execute("UPDATE asset SET status='present' WHERE id=?1", [id])?; Ok(()) }).unwrap();
    assert_eq!(held(&t, dev, &[(TINY, n)]), [true]);
    // the file changed on disk since its hash was recorded
    let p = t.ctx.library.join("Camera Uploads/iPhone/2026/05/IMG_0020.JPG");
    std::fs::write(&p, padded(10)).unwrap();
    assert_eq!(held(&t, dev, &[(TINY, n)]), [false]);
    // gone from the disk
    std::fs::remove_file(&p).unwrap();
    assert_eq!(held(&t, dev, &[(TINY, n)]), [false]);
    // limits
    assert!(verify(&t.ctx, &VerifyIn { device: dev, items: vec![HeldItem { key: "e".into(), files: vec![] }] }).is_err());
    assert!(verify(&t.ctx, &VerifyIn { device: 999, items: vec![] }).is_err(), "an unknown device");
}

#[test]
fn free_up_space_finds_a_file_whose_date_the_server_filled_in() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let mut m = manifest(dev, "nodate", vec![res("photo", "IMG_0021.JPG", NODATE)]);
    m.taken = Some(1_700_000_000);
    let begun = begin(&t.ctx, &m).unwrap();
    assert_eq!(send_all(&t, &begun, &[NODATE]), "placed");
    let rel = "Camera Uploads/iPhone/2023/11/IMG_0021.JPG";
    assert_ne!(std::fs::read(t.ctx.library.join(rel)).unwrap(), NODATE, "the date was written into the file");
    catalogue(&t, rel);
    assert_eq!(held(&t, dev, &[(NODATE, NODATE.len() as i64)]), [true], "found by the phone's hash all the same");
    // moved in Photos afterwards: still found
    std::fs::create_dir_all(t.ctx.library.join("Camera/2023")).unwrap();
    std::fs::rename(t.ctx.library.join(rel), t.ctx.library.join("Camera/2023/IMG_0021.JPG")).unwrap();
    t.ctx.db.write(|c| { c.execute("UPDATE file SET rel_path='Camera/2023/IMG_0021.JPG', folder='Camera/2023' WHERE rel_path=?1", [rel])?; Ok(()) }).unwrap();
    assert_eq!(held(&t, dev, &[(NODATE, NODATE.len() as i64)]), [true]);
}

/// Back up one photo all the way into the catalogue (sorter on), as the watcher would.
fn backed_up(t: &T, dev: i64, key: &str, name: &str, bytes: &[u8]) -> i64 {
    t.ctx.db.write(|c| db::kv_set(c, "sorter_mode", "active")).unwrap();
    let begun = begin(&t.ctx, &manifest(dev, key, vec![res("photo", name, bytes)])).unwrap();
    let id = begun["id"].as_i64().unwrap();
    send_all(t, &begun, &[bytes]);
    let filed = get_asset(&t.ctx, id).unwrap()["resources"][0]["path"].as_str().unwrap().to_string();
    catalogue(t, &filed);
    let a = get_asset(&t.ctx, id).unwrap();
    assert_eq!(a["state"], "done", "{a}");
    a["asset_id"].as_i64().unwrap()
}

fn gone_keys(t: &T, dev: i64) -> Vec<(String, String, Option<i64>)> {
    gone(&t.ctx, dev).unwrap()["gone"].as_array().unwrap().iter()
        .map(|g| (g["key"].as_str().unwrap().to_string(), g["why"].as_str().unwrap().to_string(), g["asset"].as_i64()))
        .collect()
}

#[test]
fn photos_deleted_in_photos_are_reported_as_gone() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let lib = backed_up(&t, dev, "k1", "IMG_0030.JPG", TINY);
    assert!(gone_keys(&t, dev).is_empty(), "in the library: not gone");
    let set = |status: &str| t.ctx.db.write(|c| { c.execute("UPDATE asset SET status=?2 WHERE id=?1", params![lib, status])?; Ok(()) }).unwrap();
    set("trashed");
    assert_eq!(gone_keys(&t, dev), [("k1".to_string(), "trash".to_string(), Some(lib))], "in Photos' trash, with the photo to restore");
    set("missing");
    assert_eq!(gone_keys(&t, dev), [("k1".to_string(), "missing".to_string(), None)]);
    set("present");
    assert!(gone_keys(&t, dev).is_empty(), "restored: backed up again");
    // the trash emptied: the asset row is gone
    t.ctx.db.write(|c| { c.execute("DELETE FROM asset WHERE id=?1", [lib])?; Ok(()) }).unwrap();
    assert_eq!(gone_keys(&t, dev), [("k1".to_string(), "deleted".to_string(), None)]);
    // another copy of the same bytes is in the library: the photo is still held, not gone
    std::fs::create_dir_all(t.ctx.library.join("Camera/Copy")).unwrap();
    std::fs::write(t.ctx.library.join("Camera/Copy/copy.jpg"), TINY).unwrap();
    catalogue(&t, "Camera/Copy/copy.jpg");
    assert!(gone_keys(&t, dev).is_empty());
    // another device's photos are its own
    let other = device(&t, "install-bbbb-2222", "iPad");
    assert!(gone_keys(&t, other).is_empty());
    assert!(gone(&t.ctx, 999).is_err(), "an unknown device");
}

#[test]
fn back_up_again_sends_a_photo_deleted_in_photos_once_more() {
    let t = setup();
    let dev = device(&t, "install-aaaa-1111", "iPhone");
    let lib = backed_up(&t, dev, "k2", "IMG_0031.JPG", TINY);
    t.ctx.db.write(|c| { c.execute("DELETE FROM asset WHERE id=?1", [lib])?; Ok(()) }).unwrap();
    // one-way by default: the same manifest is not sent again
    let m = manifest(dev, "k2", vec![res("photo", "IMG_0031.JPG", TINY)]);
    assert_eq!(begin(&t.ctx, &m).unwrap()["state"], "done");
    assert_eq!(check(&t.ctx, &CheckIn { device: dev, items: vec![CheckItem { key: "k2".into(), sha256: Some(sha(TINY)), name: None, taken: None, w: None, h: None, kind: None }] })
        .unwrap()["results"][0]["state"], "have", "check keeps backup one-way");
    // asked for again: a fresh upload, which lands and makes the key present again
    let mut again = m.clone();
    again.again = true;
    let begun = begin(&t.ctx, &again).unwrap();
    assert_eq!(begun["state"], "receiving", "{begun}");
    send_all(&t, &begun, &[TINY]);
    let id = begun["id"].as_i64().unwrap();
    let filed = get_asset(&t.ctx, id).unwrap()["resources"][0]["path"].as_str().unwrap().to_string();
    catalogue(&t, &filed);
    assert_eq!(get_asset(&t.ctx, id).unwrap()["state"], "done");
    assert!(gone_keys(&t, dev).is_empty());
    // again on a photo the library still holds: nothing to send
    assert_eq!(begin(&t.ctx, &again).unwrap()["state"], "done");
}

// ---------- over HTTP, with a real session ----------

fn app(t: &T) -> (axum::Router, String) {
    let st = AppState {
        ctx: t.ctx.clone(),
        throttle: std::sync::Arc::new(crate::shares::Throttle::new()),
        gateway: None,
        ownwing_id: std::sync::Arc::new(crate::ownwing_id::OwnWingId::new(Err("off in tests".into()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "http://localhost")),
        secure_cookies: false,
        started: 0,
        wake_jobs: std::sync::Arc::new(|| {}),
        index: Default::default(),
    };
    let token = t.ctx.db.write(|c| crate::auth::create_session(c, Some("test"), None)).unwrap();
    (crate::api::router(st, t.root.join("web")), format!("photos_session={token}"))
}

async fn call(app: &axum::Router, method: &str, uri: &str, cookie: Option<&str>, headers: &[(&str, String)], body: Vec<u8>) -> (u16, Value) {
    use tower::ServiceExt;
    let mut b = axum::http::Request::builder().method(method).uri(uri).header("content-type", "application/json");
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    for (k, v) in headers {
        b = b.header(*k, v);
    }
    let r = app.clone().oneshot(b.body(axum::body::Body::from(body)).unwrap()).await.unwrap();
    let status = r.status().as_u16();
    let bytes = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn over_http() {
    let t = setup();
    let (app, cookie) = app(&t);
    let c = Some(cookie.as_str());
    assert_eq!(call(&app, "GET", "/api/backup", None, &[], vec![]).await.0, 401, "only the signed-in owner");
    let (s, d) = call(&app, "POST", "/api/backup/devices", c, &[], json!({"install_id": "install-http-0001", "name": "Test iPhone", "model": "iPhone17,1"}).to_string().into_bytes()).await;
    assert_eq!(s, 200);
    let dev = d["id"].as_i64().unwrap();
    let body = json!({"device": dev, "key": "h1", "favorite": false, "resources": [{"role": "photo", "name": "IMG_0100.JPG", "size": TINY.len(), "sha256": sha(TINY)}]});
    let (s, a) = call(&app, "POST", "/api/backup/assets", c, &[], body.to_string().into_bytes()).await;
    assert_eq!(s, 200, "{a}");
    let up = a["resources"][0]["upload"].as_str().unwrap();
    let uri = format!("/api/backup/uploads/{up}/0");
    assert_eq!(call(&app, "PUT", &uri, c, &[], TINY.to_vec()).await.0, 400, "a chunk needs its digest");
    let dig = format!("sha-256=:{}:", base64::engine::general_purpose::STANDARD.encode(digest(TINY)));
    let (s, r) = call(&app, "PUT", &uri, c, &[("content-digest", dig)], TINY.to_vec()).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["state"], "verifying");
    let id = a["id"].as_i64().unwrap();
    let mut state = String::new();
    for _ in 0..50 {
        let (_, v) = call(&app, "GET", &format!("/api/backup/assets/{id}"), c, &[], vec![]).await;
        state = v["state"].as_str().unwrap_or("").to_string();
        if state != "verifying" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state, "placed");
    assert!(exists(&t, "Camera Uploads/Test iPhone/2026/05/IMG_0100.JPG"));
    let (s, o) = call(&app, "GET", "/api/backup", c, &[], vec![]).await;
    assert_eq!(s, 200);
    assert_eq!(o["devices"][0]["backed_up"], 1);
    let (s, _) = call(&app, "POST", "/api/backup/check", c, &[], json!({"device": dev, "items": [{"key": "h1"}]}).to_string().into_bytes()).await;
    assert_eq!(s, 200);
    let (s, v) = call(&app, "POST", "/api/backup/verify", c, &[], json!({"device": dev, "items": [{"key": "h1", "files": [{"role": "photo", "size": TINY.len(), "sha256": sha(TINY)}]}]}).to_string().into_bytes()).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["results"][0]["held"], json!([false]), "placed but not catalogued yet");
    let (s, g) = call(&app, "GET", &format!("/api/backup/devices/{dev}/gone"), c, &[], vec![]).await;
    assert_eq!(s, 200, "{g}");
    assert_eq!(g["gone"], json!([]));
    assert_eq!(call(&app, "DELETE", &format!("/api/backup/devices/{dev}"), c, &[], vec![]).await.0, 200);
}
