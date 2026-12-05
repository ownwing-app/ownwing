//! Phase 4 through the real router, with the deterministic stand-in for `photos-ml` (`fake`,
//! `fake-gpu`: words share a vector bucket with their synonyms, a "picture" names what it shows and
//! the text in it): the indexing pass, OCR into the words index, search blending words and meaning,
//! types and the guard, duplicates, tips and suggestions, the Vault left out, and the GPU gate.
use serde_json::{Value, json};

use super::{SARA, T};

fn id(v: &Value) -> i64 {
    v["id"].as_i64().unwrap_or_else(|| panic!("no id in {v}"))
}

fn names(v: &Value) -> Vec<String> {
    v["items"].as_array().unwrap_or_else(|| panic!("no items in {v}")).iter().map(|n| n["name"].as_str().unwrap().to_string()).collect()
}

fn with_ml(ml: &str) -> T {
    let ml = ml.to_string();
    T::with(move |c| c.ml = Some(ml))
}

impl T {
    /// Runs the person's indexing pass to the end (after any already running).
    async fn index(&self, sub: &str, usr: &str) {
        let s = super::space_of(self, sub, usr);
        let app = self.app.clone();
        tokio::task::spawn_blocking(move || crate::ai::run(&app, &s)).await.unwrap();
    }
}

fn item<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["items"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("{name} not in {v}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_pass_reads_words_pictures_and_scans() {
    let t = with_ml("fake");
    let owner = t.owner();
    t.put(&owner, 1, "Home.txt", b"Rental agreement for the apartment on Maple street. The tenant pays each month.", json!({})).await;
    t.put(&owner, 1, "Invoice 2026-03.txt", b"Invoice number 42. Amount due: 80 dollars.", json!({})).await;
    t.put(&owner, 1, "boiler.png", b"FAKEIMG: heater label on the wall\n", json!({})).await;
    let scan = t.put(&owner, 1, "scan.png", b"FAKEIMG: paper\nOCR: IBAN FR76 3000 6000 0112 3456 7890 189 bank details\n", json!({})).await;
    t.index("owner", "alex").await;

    let (s, st) = t.call("GET", "/api/ai", &owner, None).await;
    assert_eq!(s, 200, "{st}");
    assert_eq!((st["on"].clone(), st["ml"].clone(), st["gpu"].clone()), (json!(true), json!(true), json!(false)));
    assert_eq!(st["total"], 4);
    assert_eq!(st["indexed"], 4, "{st}");
    assert_eq!(st["sensitive"], 1);
    assert!(st["types"].as_array().unwrap().iter().any(|x| x["type"] == "invoice" && x["count"] == 1), "{st}");

    // by meaning: none of these words is in the file, but the meaning is
    let (_, v) = t.call("GET", "/api/search?q=flat%20lease", &owner, None).await;
    assert_eq!(item(&v, "Home.txt")["match"], "meaning", "{v}");
    assert!(item(&v, "Home.txt")["snippet"].as_str().unwrap().contains("Rental"));
    // a picture by what it shows
    let (_, v) = t.call("GET", "/api/search?q=boiler", &owner, None).await;
    assert_eq!(item(&v, "boiler.png")["match"], "both", "the name and the picture: {v}");
    let (_, v) = t.call("GET", "/api/search?q=heater", &owner, None).await;
    assert_eq!(item(&v, "boiler.png")["match"], "meaning", "{v}");
    // OCR's words went into the words index
    let (_, v) = t.call("GET", "/api/search?q=bank%20details&meaning=false", &owner, None).await;
    assert_eq!(names(&v), ["scan.png"]);
    assert!(item(&v, "scan.png")["snippet"].as_str().unwrap().contains('\u{2}'));
    assert!(item(&v, "scan.png").get("match").is_none(), "words only: no blending");
    // types and the guard: a field on hits, and filters
    let (_, v) = t.call("GET", "/api/search?doctype=invoice", &owner, None).await;
    assert_eq!(names(&v), ["Invoice 2026-03.txt"]);
    assert_eq!(v["items"][0]["doctype"], "invoice");
    let (_, v) = t.call("GET", "/api/search?sensitive=true", &owner, None).await;
    assert_eq!(names(&v), ["scan.png"]);
    let (_, v) = t.call("GET", &format!("/api/nodes/{}/ai", id(&scan)), &owner, None).await;
    assert_eq!(v["sensitive"], json!(["iban"]), "{v}");
    assert_eq!(v["ocr"], true);
    assert_eq!(v["indexed"], true);

    // another person sees none of it
    let sara = t.sara();
    let (_, v) = t.call("GET", "/api/search?q=flat%20lease", &sara, None).await;
    assert!(names(&v).is_empty(), "{v}");
    let _ = SARA;

    // a change is read again; switched off, nothing blends and the pass stops
    let (s, v) = t.call("PUT", "/api/ai", &owner, Some(json!({ "on": false }))).await;
    assert_eq!((s.as_u16(), v["on"].clone()), (200, json!(false)));
    let (_, v) = t.call("GET", "/api/search?q=flat%20lease", &owner, None).await;
    assert!(names(&v).is_empty(), "off: words only: {v}");
    let (_, v) = t.call("POST", "/api/ai/rebuild", &owner, None).await;
    assert_eq!(v["indexed"], 0, "{v}");
    t.call("PUT", "/api/ai", &owner, Some(json!({ "on": true }))).await;
    t.index("owner", "alex").await;
    let (_, st) = t.call("GET", "/api/ai", &owner, None).await;
    assert_eq!(st["indexed"], 4, "rebuilt: {st}");
}

#[tokio::test(flavor = "multi_thread")]
async fn words_and_meaning_blend() {
    let t = with_ml("fake");
    let owner = t.owner();
    t.put(&owner, 1, "Garden notes.txt", b"heater repair notes: the boiler is fixed", json!({})).await;
    t.put(&owner, 1, "Other.txt", b"the chaudiere broke again", json!({})).await;
    t.put(&owner, 1, "boiler list.txt", b"nothing relevant here at all", json!({})).await;
    t.put(&owner, 1, "Groceries.txt", b"milk eggs bread", json!({})).await;
    t.index("owner", "alex").await;
    let (_, v) = t.call("GET", "/api/search?q=boiler", &owner, None).await;
    let got = names(&v);
    assert_eq!(got[0], "Garden notes.txt", "words and meaning both: first: {v}");
    assert_eq!(v["items"][0]["match"], "both");
    assert_eq!(item(&v, "Other.txt")["match"], "meaning");
    assert_eq!(item(&v, "boiler list.txt")["match"], "words");
    assert!(!got.contains(&"Groceries.txt".to_string()), "{v}");
    // the filters hold for both lists
    let (_, v) = t.call("GET", "/api/search?q=boiler&type=folder", &owner, None).await;
    assert!(names(&v).is_empty(), "{v}");
    // words only on request
    let (_, v) = t.call("GET", "/api/search?q=boiler&meaning=false", &owner, None).await;
    assert!(!names(&v).contains(&"Other.txt".to_string()));
    // the search across the apps keeps its shape
    let (_, v) = t.call("GET", "/api/search?q=boiler&limit=5", &owner, None).await;
    assert_eq!(v["app"], "files");
    let hits = v["items"].as_array().unwrap();
    assert_eq!(hits.len(), 3, "{v}");
    for h in hits {
        let mut keys: Vec<&str> = h.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["date", "id", "kind", "subtitle", "title", "url"], "{h}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_vault_is_never_indexed() {
    let t = with_ml("fake-gpu");
    let owner = t.owner();
    let (_, v) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    let vid = id(&v["node"]);
    let tok = t.step_up("owner", "alex", Some("bio"), 1);
    let (s, _) = t.raw("POST", "/api/vault/unlock", &owner, b"", &[("x-ownwing-step-up", &tok)]).await;
    assert_eq!(s, 200);
    let diary = id(&t.put(&owner, vid, "diary.txt", b"Rental agreement for the apartment, my secret", json!({})).await);
    let pic = id(&t.put(&owner, vid, "id.png", b"FAKEIMG: heater\nOCR: PASSEPORT date de naissance\n", json!({})).await);
    t.put(&owner, 1, "open.txt", b"groceries milk", json!({})).await;
    t.index("owner", "alex").await;
    let space = super::space_of(&t, "owner", "alex");
    {
        let c = space.db.lock().unwrap();
        for n in [diary, pic] {
            for table in ["ai_seen", "ai_vec"] {
                let k: i64 = c.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE node=?1"), [n], |r| r.get(0)).unwrap();
                assert_eq!(k, 0, "{table} holds a Vault item");
            }
            let words: i64 = c.query_row("SELECT COUNT(*) FROM doc_text WHERE rowid=?1", [pic], |r| r.get(0)).unwrap();
            assert_eq!(words, 0, "OCR never read the Vault");
        }
    }
    let (_, st) = t.call("GET", "/api/ai", &owner, None).await;
    assert_eq!((st["total"].clone(), st["indexed"].clone()), (json!(1), json!(1)), "{st}");
    // even with the Vault open, search, ask and the rest leave it out
    let (_, v) = t.call("GET", "/api/search?q=flat%20lease", &owner, None).await;
    assert!(names(&v).is_empty(), "{v}");
    let (s, v) = t.call("POST", "/api/ai/ask", &owner, Some(json!({ "question": "flat lease?" }))).await;
    assert_eq!(s, 200, "{v}");
    assert!(v["sources"].as_array().unwrap().is_empty(), "{v}");
    let (_, v) = t.call("GET", &format!("/api/nodes/{diary}/ai"), &owner, None).await;
    assert_eq!(v["indexed"], false);
    // a file moved into the Vault is forgotten
    let out = id(&t.put(&owner, 1, "lease.txt", b"Rental agreement", json!({})).await);
    t.index("owner", "alex").await;
    t.call("POST", "/api/nodes/move", &owner, Some(json!({ "ids": [out], "parent": vid }))).await;
    t.index("owner", "alex").await;
    let c = space.db.lock().unwrap();
    let k: i64 = c.query_row("SELECT COUNT(*) FROM ai_vec WHERE node=?1", [out], |r| r.get(0)).unwrap();
    assert_eq!(k, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn ask_and_summaries_need_a_gpu() {
    let t = with_ml("fake");
    let owner = t.owner();
    let home = id(&t.put(&owner, 1, "Home.txt", b"Rental agreement for the apartment. The lease ends on 30 June 2027.", json!({})).await);
    t.index("owner", "alex").await;
    let (s, v) = t.call("POST", "/api/ai/ask", &owner, Some(json!({ "question": "When does my lease end?" }))).await;
    assert_eq!((s.as_u16(), v["needs"].clone()), (409, json!("gpu")), "{v}");
    let (s, v) = t.call("POST", &format!("/api/nodes/{home}/summary"), &owner, None).await;
    assert_eq!((s.as_u16(), v["needs"].clone()), (409, json!("gpu")));
    let (_, st) = t.call("GET", "/api/ai", &owner, None).await;
    assert_eq!(st["gpu"], false);

    let t = with_ml("fake-gpu");
    let owner = t.owner();
    let home = id(&t.put(&owner, 1, "Home.txt", b"Rental agreement for the apartment. The lease ends on 30 June 2027.", json!({})).await);
    let pass = id(&t.put(&owner, 1, "Papers.txt", b"PASSEPORT date de naissance 01 01 1990, rental apartment lease", json!({})).await);
    t.index("owner", "alex").await;
    let (_, st) = t.call("GET", "/api/ai", &owner, None).await;
    assert_eq!(st["gpu"], true);
    let (s, v) = t.call("POST", "/api/ai/ask", &owner, Some(json!({ "question": "When does my flat lease end?" }))).await;
    assert_eq!(s, 200, "{v}");
    let src: Vec<i64> = v["sources"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect();
    assert_eq!(src, [home], "a flagged file is never given to the model: {v}");
    assert_eq!(v["sources"][0]["name"], "Home.txt");
    assert_eq!(v["sources"][0]["n"], 1);
    assert!(v["answer"].as_str().unwrap().contains("[1]"), "{v}");
    let (s, v) = t.call("POST", &format!("/api/nodes/{home}/summary"), &owner, None).await;
    assert_eq!((s.as_u16(), v["cached"].clone()), (200, json!(false)), "{v}");
    let (_, again) = t.call("POST", &format!("/api/nodes/{home}/summary"), &owner, None).await;
    assert_eq!(again["cached"], true);
    assert_eq!(again["summary"], v["summary"]);
    let (_, ai) = t.call("GET", &format!("/api/nodes/{home}/ai"), &owner, None).await;
    assert_eq!(ai["summary"], v["summary"]);
    let (s, _) = t.call("POST", &format!("/api/nodes/{pass}/summary"), &owner, None).await;
    assert_eq!(s, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn duplicates_tips_and_suggestions() {
    let t = with_ml("fake");
    let owner = t.owner();
    let (_, docs) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Documents" }))).await;
    let a = id(&t.put(&owner, 1, "a.txt", b"the very same words in both", json!({})).await);
    let b = id(&t.put(&owner, id(&docs["node"]), "b.txt", b"the very same words in both", json!({})).await);
    let f = id(&t.put(&owner, 1, "Facture mars.txt", b"Facture 42, total 80", json!({})).await);
    let other = id(&t.put(&owner, 1, "Groceries.txt", b"milk eggs", json!({})).await);
    t.index("owner", "alex").await;

    let (_, d) = t.call("GET", "/api/ai/duplicates", &owner, None).await;
    let copies: Vec<&Value> = d["groups"].as_array().unwrap().iter().filter(|g| g["kind"] == "copies").collect();
    assert_eq!(copies.len(), 1, "{d}");
    assert_eq!(copies[0]["wasted"], 27);
    assert_eq!(d["wasted"], 27);
    let (_, sim) = t.call("GET", &format!("/api/nodes/{a}/similar"), &owner, None).await;
    assert_eq!(sim["items"][0]["id"], b, "{sim}");
    assert_eq!(sim["items"][0]["copy"], true);
    let (_, tips) = t.call("GET", "/api/ai/tips", &owner, None).await;
    assert_eq!(tips["duplicates"]["groups"], 1, "{tips}");
    assert!(tips["largest"].as_array().unwrap().is_empty());

    let (_, sg) = t.call("GET", "/api/ai/suggestions", &owner, None).await;
    let fs = sg["items"].as_array().unwrap().iter().find(|x| x["item"]["id"] == f).unwrap_or_else(|| panic!("{sg}"));
    assert_eq!(fs["why"], "type");
    assert_eq!(fs["folder"]["new"], true);
    assert_eq!(fs["folder"]["name"], "Invoices");
    // a: by meaning, next to its twin in Documents
    let fa = sg["items"].as_array().unwrap().iter().find(|x| x["item"]["id"] == a).unwrap_or_else(|| panic!("{sg}"));
    assert_eq!((fa["why"].clone(), fa["folder"]["name"].clone()), (json!("meaning"), json!("Documents")));
    let (s, v) = t.call("POST", &format!("/api/ai/suggestions/{f}/accept"), &owner, Some(json!({ "name": "Invoices" }))).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(t.names(&owner, "root").await.contains(&"Invoices".to_string()), true);
    let inv = v["node"]["parent"].as_i64().unwrap();
    assert_eq!(t.names(&owner, &inv.to_string()).await, ["Facture mars.txt"]);
    let (s, _) = t.call("POST", &format!("/api/ai/suggestions/{other}/dismiss"), &owner, None).await;
    assert_eq!(s, 200);
    let (_, sg) = t.call("GET", "/api/ai/suggestions", &owner, None).await;
    assert!(sg["items"].as_array().unwrap().iter().all(|x| x["item"]["id"] != f && x["item"]["id"] != other), "{sg}");
}

/// The P4 fixtures in `packages/contracts/files/`:
/// `scripts/dev.sh cargo test --release dump_p4_fixtures -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn dump_p4_fixtures() {
    let t = with_ml("fake-gpu");
    let owner = t.owner();
    let out = |name: &str, v: &Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    let (_, docs) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": 1, "name": "Home" }))).await;
    t.put(&owner, id(&docs["node"]), "Lease.txt", b"Rental agreement for the apartment on Maple street. The lease ends on 30 June 2027.", json!({})).await;
    t.put(&owner, 1, "Facture mars.txt", b"Facture 42. Montant du: 80 dollars.", json!({})).await;
    t.put(&owner, 1, "boiler.png", b"FAKEIMG: heater label\n", json!({})).await;
    let scan = t.put(&owner, 1, "scan.png", b"FAKEIMG: paper\nOCR: IBAN FR76 3000 6000 0112 3456 7890 189\n", json!({})).await;
    t.put(&owner, 1, "copy of boiler.png", b"FAKEIMG: heater label\n", json!({})).await;
    t.index("owner", "alex").await;
    out("ai-status.json", &t.call("GET", "/api/ai", &owner, None).await.1);
    out("search-meaning.json", &t.call("GET", "/api/search?q=flat%20lease", &owner, None).await.1);
    out("ai-node.json", &t.call("GET", &format!("/api/nodes/{}/ai", id(&scan)), &owner, None).await.1);
    let (_, all) = t.call("GET", "/api/search?q=boiler", &owner, None).await;
    let b = all["items"].as_array().unwrap().iter().find(|x| x["name"] == "boiler.png").unwrap()["id"].as_i64().unwrap();
    out("similar.json", &t.call("GET", &format!("/api/nodes/{b}/similar"), &owner, None).await.1);
    out("duplicates.json", &t.call("GET", "/api/ai/duplicates", &owner, None).await.1);
    out("tips.json", &t.call("GET", "/api/ai/tips", &owner, None).await.1);
    out("suggestions.json", &t.call("GET", "/api/ai/suggestions", &owner, None).await.1);
    out("ask.json", &t.call("POST", "/api/ai/ask", &owner, Some(json!({ "question": "When does my flat lease end?" }))).await.1);
    let nogpu = with_ml("fake");
    let o2 = nogpu.owner();
    out("ask-needs-gpu.json", &nogpu.call("POST", "/api/ai/ask", &o2, Some(json!({ "question": "When does my lease end?" }))).await.1);
}
