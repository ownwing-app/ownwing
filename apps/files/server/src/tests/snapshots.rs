//! Earlier days of a folder, from a folder of snapshots laid out like the Users share
//! (`<snapshot>/<username>/…`): the list of days, what each holds against the folder now, and a
//! restore that never deletes and keeps what it replaces as a version.
use std::path::{Path, PathBuf};

use axum::http::StatusCode;
use serde_json::json;

use super::T;

fn snaps(t: &T) -> PathBuf {
    t.root.join("snaps")
}

fn snap_file(t: &T, snapshot: &str, rel: &str, body: &str, mtime: i64) {
    let p = snaps(t).join(snapshot).join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, body).unwrap();
    let f = std::fs::File::options().write(true).open(&p).unwrap();
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(mtime as u64)).unwrap();
}

fn with_snapshots() -> T {
    T::with(|c| c.snapshots = Some(c.data.parent().unwrap().join("snaps")))
}

fn read(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn without_snapshots_the_feature_is_off() {
    let t = T::new();
    let owner = t.owner();
    let (s, v) = t.call("GET", "/api/nodes/root/snapshots", &owner, None).await;
    assert_eq!((s, &v), (StatusCode::OK, &json!({ "enabled": false, "days": [] })));
    let (s, _) = t.call("GET", "/api/nodes/root/snapshots/daily-2026-12-01", &owner, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.call("POST", "/api/nodes/root/snapshots/daily-2026-12-01/restore", &owner, Some(json!({}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_lists_the_days_it_existed() {
    let t = with_snapshots();
    let owner = t.owner();
    let f = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Taxes" }))).await.1["node"]["id"].as_i64().unwrap();
    snap_file(&t, "daily-2026-11-30_0300", "alex/Taxes/a.txt", "a", 1_000_000);
    snap_file(&t, "daily-2026-12-01_0300", "alex/Taxes/a.txt", "a", 1_000_000);
    snap_file(&t, "daily-2026-12-01_1500", "alex/Taxes/a.txt", "a", 1_000_000);
    snap_file(&t, "daily-2026-12-01_1500", "alex/Taxes/b.txt", "b", 1_000_000);
    snap_file(&t, "daily-2026-11-29_0300", "alex/Other/x.txt", "x", 1_000_000);
    snap_file(&t, "daily-2026-11-28_0300", "sara/Taxes/s.txt", "SARA", 1_000_000);
    std::fs::create_dir_all(snaps(&t).join("not-a-day")).unwrap();
    let (s, v) = t.call("GET", &format!("/api/nodes/{f}/snapshots"), &owner, None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["enabled"], true);
    assert_eq!(v["days"], json!([
        { "day": "2026-12-01", "snapshot": "daily-2026-12-01_1500", "items": 2 },
        { "day": "2026-11-30", "snapshot": "daily-2026-11-30_0300", "items": 1 },
    ]), "newest first, the latest snapshot of a day, only days the folder was there, never someone else's");
    // the root: every day with the person's own folder
    let (_, v) = t.call("GET", "/api/nodes/root/snapshots", &owner, None).await;
    assert_eq!(v["days"].as_array().unwrap().len(), 3, "11-28 only has sara's folder");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_day_is_set_against_the_folder_now() {
    let t = with_snapshots();
    let owner = t.owner();
    let f = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Taxes" }))).await.1["node"]["id"].as_i64().unwrap();
    t.put(&owner, f, "same.txt", b"same", json!({})).await;
    t.put(&owner, f, "changed.txt", b"now", json!({})).await;
    let live_m = std::fs::metadata(t.files("alex").join("Taxes/same.txt")).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/same.txt", "same", live_m);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/changed.txt", "then, longer", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/gone.txt", "gone", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/.DS_Store", "junk", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/Sub/deep.txt", "deep", 5_000);
    std::os::unix::fs::symlink("/etc/passwd", snaps(&t).join("daily-2026-12-01/alex/Taxes/link")).unwrap();
    let (s, v) = t.call("GET", &format!("/api/nodes/{f}/snapshots/daily-2026-12-01"), &owner, None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["day"], "2026-12-01");
    let states: Vec<(String, String)> = v["items"].as_array().unwrap().iter().map(|i| (i["name"].as_str().unwrap().into(), i["state"].as_str().unwrap().into())).collect();
    assert_eq!(
        states,
        [("changed.txt", "changed"), ("gone.txt", "missing"), ("same.txt", "same"), ("Sub", "missing")].map(|(a, b)| (a.to_string(), b.to_string())),
        "the .DS_Store and the symlink are not there"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn restoring_brings_back_and_never_deletes() {
    let t = with_snapshots();
    let owner = t.owner();
    let f = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Taxes" }))).await.1["node"]["id"].as_i64().unwrap();
    t.put(&owner, f, "changed.txt", b"now", json!({})).await;
    t.put(&owner, f, "new-since.txt", b"keep me", json!({})).await;
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/changed.txt", "then, longer", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/gone.txt", "gone", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/Sub/deep.txt", "deep", 5_000);
    let (s, v) = t.call("POST", &format!("/api/nodes/{f}/snapshots/daily-2026-12-01/restore"), &owner, Some(json!({}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["restored"].as_i64(), v["replaced"].as_i64(), v["skipped"].as_i64()), (Some(3), Some(1), Some(0)), "gone.txt, Sub, Sub/deep.txt back; changed.txt replaced");
    let dir = t.files("alex").join("Taxes");
    assert_eq!(read(dir.join("gone.txt")), "gone");
    assert_eq!(read(dir.join("Sub/deep.txt")), "deep");
    assert_eq!(read(dir.join("changed.txt")), "then, longer");
    assert_eq!(read(dir.join("new-since.txt")), "keep me", "what the day didn't have stays");
    // the file it replaced is an earlier version, the old time came back with it
    let names = t.names(&owner, &f.to_string()).await;
    assert_eq!(names, ["Sub", "changed.txt", "gone.txt", "new-since.txt"]);
    let (_, kids) = t.call("GET", &format!("/api/nodes/{f}/children"), &owner, None).await;
    let ch = kids["items"].as_array().unwrap().iter().find(|n| n["name"] == "changed.txt").unwrap();
    assert_eq!(ch["mtime"], 5_000_000);
    let (_, vs) = t.call("GET", &format!("/api/nodes/{}/versions", ch["id"]), &owner, None).await;
    assert_eq!(vs["items"].as_array().unwrap().len(), 1);
    // the activity says what happened
    let (_, a) = t.call("GET", &format!("/api/nodes/{f}/activity"), &owner, None).await;
    assert!(a["items"].as_array().unwrap().iter().any(|e| e["what"] == "snapshot" && e["detail"] == "2026-12-01"), "{a}");
    // again: nothing left to do
    let (_, v) = t.call("POST", &format!("/api/nodes/{f}/snapshots/daily-2026-12-01/restore"), &owner, Some(json!({}))).await;
    assert_eq!((v["restored"].as_i64(), v["replaced"].as_i64()), (Some(0), Some(0)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_can_take_only_the_names_asked() {
    let t = with_snapshots();
    let owner = t.owner();
    let f = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Taxes" }))).await.1["node"]["id"].as_i64().unwrap();
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/a.txt", "a", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/b.txt", "b", 5_000);
    let (_, v) = t.call("POST", &format!("/api/nodes/{f}/snapshots/daily-2026-12-01/restore"), &owner, Some(json!({ "names": ["B.TXT"] }))).await;
    assert_eq!(v["restored"], 1);
    assert_eq!(t.names(&owner, &f.to_string()).await, ["b.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_keeps_the_rules_of_the_drive() {
    let t = T::with(|c| {
        c.snapshots = Some(c.data.parent().unwrap().join("snaps"));
        c.app_folders = crate::names::AppFolders::parse("sample-notes=Sample Notes:ro").0;
    });
    let owner = t.owner();
    std::fs::create_dir_all(t.files("alex").join("Sample Notes")).unwrap();
    let (_, v) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    let vname = v["node"]["name"].as_str().unwrap().to_string();
    t.put(&owner, 1, "now.txt", b"now", json!({})).await;
    snap_file(&t, "daily-2026-12-01", "alex/Sample Notes/n.md", "OLD", 5_000);
    snap_file(&t, "daily-2026-12-01", &format!("alex/{vname}/secret.txt"), "SECRET", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/.files/uploads/x", "x", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/#recycle/y", "y", 5_000);
    snap_file(&t, "daily-2026-12-01", "alex/Back.txt", "back", 5_000);
    let (s, v) = t.call("POST", "/api/nodes/root/snapshots/daily-2026-12-01/restore", &owner, Some(json!({}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(read(t.files("alex").join("Back.txt")), "back");
    assert!(!t.files("alex").join("Sample Notes/n.md").exists(), "a read-only app folder is skipped");
    assert_eq!(v["skipped"], 1);
    assert!(!t.files("alex").join(&vname).join("secret.txt").exists(), "the Vault is never touched");
    assert!(!t.files("alex").join(".files/uploads/x").exists() && !t.files("alex").join("#recycle").exists());
    // the day's listing leaves them out too
    let (_, v) = t.call("GET", "/api/nodes/root/snapshots/daily-2026-12-01", &owner, None).await;
    let names: Vec<&str> = v["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert!(!names.contains(&vname.as_str()) && !names.contains(&".files") && !names.contains(&"#recycle"), "{names:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_listed_snapshot_is_read() {
    let t = with_snapshots();
    let owner = t.owner();
    let f = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Taxes" }))).await.1["node"]["id"].as_i64().unwrap();
    snap_file(&t, "daily-2026-12-01", "alex/Taxes/a.txt", "a", 5_000);
    std::fs::create_dir_all(t.root.join("outside/alex/Taxes")).unwrap();
    std::fs::write(t.root.join("outside/alex/Taxes/stolen.txt"), "x").unwrap();
    for snap in ["..%2Foutside", "%2e%2e", "not-listed", "daily-2026-12-01%2F..%2F..%2Foutside"] {
        for m in ["GET", "POST"] {
            let uri = format!("/api/nodes/{f}/snapshots/{snap}{}", if m == "POST" { "/restore" } else { "" });
            let (s, _) = t.call(m, &uri, &owner, if m == "POST" { Some(json!({})) } else { None }).await;
            assert!(s == StatusCode::NOT_FOUND || s == StatusCode::BAD_REQUEST || s == StatusCode::METHOD_NOT_ALLOWED, "{snap} {m}: {s}");
        }
    }
    assert!(!t.files("alex").join("Taxes/stolen.txt").exists());
    // and not someone else's folder id, nor the trash
    let sara = t.sara();
    let (s, _) = t.call("GET", &format!("/api/nodes/{f}/snapshots"), &sara, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [f] }))).await;
    let (s, _) = t.call("GET", &format!("/api/nodes/{f}/snapshots"), &owner, None).await;
    assert!(s == StatusCode::CONFLICT || s == StatusCode::NOT_FOUND, "{s}");
}

/// The P5 fixtures in packages/contracts/files/ come from here (`FIXTURE <file> <json>` lines):
/// `scripts/dev.sh cargo test --release dump_p5_fixtures -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn dump_p5_fixtures() {
    let t = with_snapshots();
    let owner = t.owner();
    let out = |name: &str, v: &serde_json::Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    let f = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Taxes" }))).await.1["node"]["id"].as_i64().unwrap();
    t.put(&owner, f, "Return 2025.pdf", b"now", json!({})).await;
    t.put(&owner, f, "Receipts.txt", b"same", json!({})).await;
    let m = std::fs::metadata(t.files("alex").join("Taxes/Receipts.txt")).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    snap_file(&t, "daily-2026-11-30_0300", "alex/Taxes/Receipts.txt", "same", m);
    snap_file(&t, "daily-2026-12-01_0300", "alex/Taxes/Receipts.txt", "same", m);
    snap_file(&t, "daily-2026-12-01_0300", "alex/Taxes/Return 2025.pdf", "then, longer", 1_796_000_000);
    snap_file(&t, "daily-2026-12-01_0300", "alex/Taxes/Old/Letter.txt", "dear", 1_796_000_000);
    out("snapshots.json", &t.call("GET", &format!("/api/nodes/{f}/snapshots"), &owner, None).await.1);
    out("snapshot-day.json", &t.call("GET", &format!("/api/nodes/{f}/snapshots/daily-2026-12-01_0300"), &owner, None).await.1);
    out("snapshot-restore.json", &t.call("POST", &format!("/api/nodes/{f}/snapshots/daily-2026-12-01_0300/restore"), &owner, Some(json!({}))).await.1);
    let off = T::new();
    out("snapshots-off.json", &off.call("GET", "/api/nodes/root/snapshots", &off.owner(), None).await.1);
}
