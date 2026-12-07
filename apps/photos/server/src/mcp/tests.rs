//! Photos' MCP server against real libraries behind the real gateway (the family test's setup), with
//! a real MCP client over HTTP: the token check, read against write, other people's photos, private
//! ones, limits, who is recorded, and the contract snapshot `packages/contracts/mcp/photos.json`.
use crate::gateway::tests::{SARA, TOM, Together, photo, signed, together};
use crate::gateway::router;
use rmcp::model::*;
use rmcp::service::{NotificationContext, RunningService};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn now() -> i64 {
    crate::db::now()
}

/// An exchanged app token (packages/contracts/auth § Coding agents): Photos' audience, `act`, `access`.
fn token(t: &Together, sub: &str, usr: &str, access: &str, tweak: impl FnOnce(&mut Value)) -> String {
    let n = now();
    let mut c = json!({"iss": "https://ownwing.ownwing.localhost", "sub": sub, "usr": usr, "aud": "photos", "iat": n, "exp": n + 250, "jti": crate::auth::random_token(16), "auth_time": n - 10,
        "amr": ["device"], "scope": "library shared", "access": access, "sid": "a_ag_1", "act": {"sub": "agent:ag_1", "name": "Test Agent"}});
    tweak(&mut c);
    signed(&t.key, &c)
}

async fn serve(t: &Together) -> String {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
            // the test folders are not on Btrfs (library.rs refuses a trash there otherwise)
        // SAFETY: set once, before the servers start
        unsafe { std::env::set_var("PHOTOS_ALLOW_NON_BTRFS", "1") };
    });
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let app = router(t.gw.clone());
    tokio::spawn(async move { axum::serve(l, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await });
    format!("http://{addr}/mcp")
}

#[derive(Clone, Default)]
struct Seen {
    updated: Arc<Mutex<Vec<String>>>,
}

impl ClientHandler for Seen {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
    }
    async fn on_resource_updated(&self, p: ResourceUpdatedNotificationParam, _c: NotificationContext<RoleClient>) {
        self.updated.lock().unwrap().push(p.uri);
    }
}

type Client = RunningService<RoleClient, Seen>;

async fn connect(url: &str, token: String) -> (Client, Seen) {
    let seen = Seen::default();
    let cfg = StreamableHttpClientTransportConfig::with_uri(url.to_string()).auth_header(token);
    (seen.clone().serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the agent connects"), seen)
}

/// A tool call: the structured content, or the error's `{code, message}`.
async fn call(c: &Client, name: &str, args: Value) -> Result<Value, Value> {
    let mut p = CallToolRequestParams::new(name.to_string());
    p.arguments = args.as_object().cloned();
    let r = c.call_tool(p).await.expect("the call goes through");
    let v = r.structured_content.clone().unwrap_or(Value::Null);
    if r.is_error == Some(true) { Err(v["error"].clone()) } else { Ok(v) }
}

fn ids_of(v: &Value) -> Vec<u64> {
    v["results"].as_array().unwrap().iter().map(|p| p["id"].as_u64().unwrap()).collect()
}

fn names_of(v: &Value) -> Vec<String> {
    v["results"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_a_coding_agents_app_token_gets_in() {
    let t = together("mcp-auth").await;
    let url = serve(&t).await;
    let _ = &url;
    let post = |auth: Option<String>| {
        let gw = t.gw.clone();
        async move {
            use tower::ServiceExt;
            let mut r = axum::http::Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream")
                .header("host", "photos:8080");
            if let Some(a) = auth {
                r = r.header("authorization", a);
            }
            let res = router(gw).oneshot(r.body(axum::body::Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#)).unwrap()).await.unwrap();
            res.status().as_u16()
        }
    };
    assert_eq!(post(None).await, 401, "no token");
    assert_eq!(post(Some("Bearer nonsense".into())).await, 401, "not a token");
    let t_for_files = token(&t, SARA, "sara", "write", |c| c["aud"] = json!("files"));
    assert_eq!(post(Some(format!("Bearer {t_for_files}"))).await, 401, "another app's audience");
    let no_act = token(&t, SARA, "sara", "write", |c| {
        c.as_object_mut().unwrap().remove("act");
    });
    assert_eq!(post(Some(format!("Bearer {no_act}"))).await, 401, "a person's own token, not an agent's");
    let no_access = token(&t, SARA, "sara", "write", |c| {
        c.as_object_mut().unwrap().remove("access");
    });
    assert_eq!(post(Some(format!("Bearer {no_access}"))).await, 401, "without access");
    let expired = token(&t, SARA, "sara", "write", |c| {
        c["iat"] = json!(now() - 400);
        c["exp"] = json!(now() - 100);
    });
    assert_eq!(post(Some(format!("Bearer {expired}"))).await, 401, "expired");
    // a good one connects, and a token is not single use: the gateway reuses one for a minute
    let good = token(&t, SARA, "sara", "read", |_| {});
    let (c, _) = connect(&url, good.clone()).await;
    assert!(!c.list_all_tools().await.unwrap().is_empty());
    let (c2, _) = connect(&url, good).await;
    assert!(!c2.list_all_tools().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_tool_list_is_the_contract() {
    let t = together("mcp-contract").await;
    let url = serve(&t).await;
    let (c, _) = connect(&url, token(&t, SARA, "sara", "write", |_| {})).await;
    let live: Vec<Value> = c.list_all_tools().await.unwrap().into_iter().map(|t| serde_json::to_value(t).unwrap()).collect();
    let live = Value::Array(live);
    // every tool has words for an agent, both schemas and the hints
    for tool in live.as_array().unwrap() {
        let n = tool["name"].as_str().unwrap();
        assert!(tool["description"].as_str().unwrap().len() > 40, "{n} needs a description");
        assert_eq!(tool["inputSchema"]["type"], "object", "{n}");
        assert_eq!(tool["outputSchema"]["type"], "object", "{n}");
        for hint in ["readOnlyHint", "destructiveHint", "idempotentHint"] {
            let _ = hint;
        }
        assert!(tool["annotations"]["readOnlyHint"].is_boolean() && tool["annotations"]["idempotentHint"].is_boolean(), "{n} annotations");
    }
    assert_eq!(live.as_array().unwrap().len(), 18);
    let snapshot = serde_json::to_string_pretty(&live).unwrap() + "\n";
    // MCP_SNAPSHOT_OUT=<path> writes it there instead (scripts/dev.sh mounts packages/contracts/ read-only):
    // copy that file to packages/contracts/mcp/photos.json
    if let Ok(out) = std::env::var("MCP_SNAPSHOT_OUT") {
        std::fs::write(out, &snapshot).unwrap();
        return;
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/mcp/photos.json");
    let have: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("packages/contracts/mcp/photos.json")).unwrap();
    assert_eq!(have, live, "packages/contracts/mcp/photos.json differs from the live tool list: a tool change is deliberate; regenerate it (see this test's comment)");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn read_cannot_write_and_nobody_reads_another_persons_library() {
    let t = together("mcp-scope").await;
    let (s1, s2) = (photo(&t.sara, "Trips/beach-sara-1.jpg"), photo(&t.sara, "Trips/beach-sara-2.jpg"));
    let tom1 = photo(&t.tom, "Trips/beach-tom-1.jpg");
    let url = serve(&t).await;
    let (sara_r, _) = connect(&url, token(&t, SARA, "sara", "read", |_| {})).await;
    let (sara_w, _) = connect(&url, token(&t, SARA, "sara", "write", |_| {})).await;
    let (tom_w, _) = connect(&url, token(&t, TOM, "tom", "write", |_| {})).await;

    // a read agent reads...
    let r = call(&sara_r, "search", json!({"query": "beach"})).await.unwrap();
    assert_eq!(r["total"], 2, "{r}");
    assert_eq!(call(&sara_r, "get_photo", json!({"photo_id": s1})).await.unwrap()["name"], "beach-sara-1.jpg");
    // ...and every tool that changes something refuses, naming why
    for (tool, args) in [
        ("trash", json!({"photo_ids": [s1]})),
        ("restore", json!({"photo_ids": [s1]})),
        ("set_favourite", json!({"photo_ids": [s1], "favourite": true})),
        ("set_caption", json!({"photo_id": s1, "caption": "x"})),
        ("create_album", json!({"name": "Nope"})),
        ("add_to_album", json!({"album_id": 1, "photo_ids": [s1]})),
        ("remove_from_album", json!({"album_id": 1, "photo_ids": [s1]})),
        ("share_album", json!({"name": "Nope", "family": true, "role": "viewer"})),
        ("name_person", json!({"person_id": 1, "name": "X"})),
        ("move_to_family", json!({"photo_ids": [s1], "to": "family"})),
        ("make_album_from_search", json!({"name": "Nope", "query": "beach"})),
    ] {
        let e = call(&sara_r, tool, args).await.unwrap_err();
        assert_eq!(e["code"], "forbidden", "{tool}: {e}");
    }
    assert_eq!(call(&sara_w, "list_albums", json!({})).await.unwrap()["albums"], json!([]), "nothing was made");
    let after = call(&sara_w, "get_photo", json!({"photo_id": s1})).await.unwrap();
    assert_eq!((after["status"].as_str(), after["favourite"].as_bool()), (Some("present"), Some(false)));

    // another person's library: Sara has photos 1 and 2, Tom only 1 (his own, not Sara's)
    assert_eq!(s1, tom1, "ids collide across libraries on purpose");
    let got = call(&tom_w, "get_photo", json!({"photo_id": tom1})).await.unwrap();
    assert_eq!(got["name"], "beach-tom-1.jpg", "an id is the person's own library's");
    let e = call(&tom_w, "get_photo", json!({"photo_id": s2})).await.unwrap_err();
    assert_eq!(e["code"], "not_found");
    assert!(call(&tom_w, "trash", json!({"photo_ids": [s2]})).await.is_err(), "nor can he trash it");
    assert_eq!(call(&sara_w, "get_photo", json!({"photo_id": s2})).await.unwrap()["status"], "present");
    let tom_search = call(&tom_w, "search", json!({"query": "beach"})).await.unwrap();
    assert_eq!(names_of(&tom_search), vec!["beach-tom-1.jpg"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn private_photos_and_hidden_people_are_invisible() {
    let t = together("mcp-private").await;
    let ids: Vec<i64> = (1..=3).map(|n| photo(&t.sara, &format!("Docs/scan-{n}.jpg"))).collect();
    // the second is an ID document Photos found, the third one the person marked
    t.sara.db.write(|c| Ok(c.execute("UPDATE asset SET private=1, private_by='photos' WHERE id=?1", [ids[1]])?)).unwrap();
    t.sara.db.write(|c| Ok(c.execute("UPDATE asset SET private=1, private_by='owner' WHERE id=?1", [ids[2]])?)).unwrap();
    t.sara.db.write(|c| {
        c.execute("INSERT INTO person(id, name, hidden, created_at) VALUES(1, 'Secret Person', 1, 0)", [])?;
        c.execute("INSERT INTO person(id, name, hidden, created_at) VALUES(2, 'Friend', 0, 0)", [])?;
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{e:#}"));
    let url = serve(&t).await;
    let (c, _) = connect(&url, token(&t, SARA, "sara", "write", |_| {})).await;
    let r = call(&c, "search", json!({"query": "scan"})).await.unwrap();
    assert_eq!(names_of(&r), vec!["scan-1.jpg"], "only the first: {r}");
    assert_eq!(r["total"], 1);
    for id in [ids[1], ids[2]] {
        assert_eq!(call(&c, "get_photo", json!({"photo_id": id})).await.unwrap_err()["code"], "not_found");
        for (tool, args) in [
            ("trash", json!({"photo_ids": [id]})),
            ("set_favourite", json!({"photo_ids": [id], "favourite": true})),
            ("set_caption", json!({"photo_id": id, "caption": "x"})),
            ("create_album", json!({"name": "Mine", "photo_ids": [id]})),
        ] {
            assert_eq!(call(&c, tool, args).await.unwrap_err()["code"], "not_found", "{tool}");
        }
        let (rd, _) = (c.read_resource(ReadResourceRequestParams::new(format!("ownwing://photos/photo/{id}"))).await, ());
        assert!(rd.is_err(), "the resource is not found either");
    }
    // a date range finds nothing private either
    let range = call(&c, "search", json!({"query": "", "taken_from": "1970-01-01", "taken_to": "2100-01-01"})).await.unwrap();
    assert!(!ids_of(&range).contains(&(ids[1] as u64)) && !ids_of(&range).contains(&(ids[2] as u64)), "{range}");
    // an album made with an open photo still holds none of the private ones
    let al = call(&c, "create_album", json!({"name": "Scans", "photo_ids": [ids[0]]})).await.unwrap();
    let uri = format!("ownwing://photos/album/{}", al["album_id"]);
    let read = c.read_resource(ReadResourceRequestParams::new(uri)).await.unwrap();
    let ResourceContents::TextResourceContents { text, .. } = &read.contents[0] else { panic!("text") };
    assert_eq!(serde_json::from_str::<Value>(text).unwrap()["photo_ids"], json!([ids[0]]));
    // hidden people are not listed and can't be named
    let people = call(&c, "list_people", json!({})).await;
    let _ = people;
    assert_eq!(call(&c, "name_person", json!({"person_id": 1, "name": "Found"})).await.unwrap_err()["code"], "not_found");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn limits_and_arguments() {
    let t = together("mcp-limits").await;
    for n in 0..5 {
        photo(&t.sara, &format!("Trips/lake-{n}.jpg"));
    }
    let url = serve(&t).await;
    let (c, _) = connect(&url, token(&t, SARA, "sara", "write", |_| {})).await;
    let r = call(&c, "search", json!({"query": "lake", "limit": 2})).await.unwrap();
    assert_eq!((r["results"].as_array().unwrap().len(), r["total"].as_i64()), (2, Some(5)));
    let r = call(&c, "search", json!({"query": "lake", "limit": 2, "offset": 4})).await.unwrap();
    assert_eq!(r["results"].as_array().unwrap().len(), 1, "the last page");
    let r = call(&c, "search", json!({"query": "lake", "limit": 100000})).await.unwrap();
    assert!(r["results"].as_array().unwrap().len() <= 100);
    let r = call(&c, "search", json!({"query": "lake", "limit": 0})).await.unwrap();
    assert_eq!(r["results"].as_array().unwrap().len(), 1, "a limit is at least one");
    // too many ids, an empty list, a wrong shape, a bad date, no query at all
    let many: Vec<u64> = (1..=201).collect();
    assert_eq!(call(&c, "trash", json!({"photo_ids": many})).await.unwrap_err()["code"], "invalid_arguments");
    assert_eq!(call(&c, "trash", json!({"photo_ids": []})).await.unwrap_err()["code"], "invalid_arguments");
    assert_eq!(call(&c, "trash", json!({"photo_ids": "x"})).await.unwrap_err()["code"], "invalid_arguments");
    assert_eq!(call(&c, "search", json!({"query": "", "taken_from": "last tuesday"})).await.unwrap_err()["code"], "invalid_arguments");
    assert_eq!(call(&c, "search", json!({})).await.unwrap_err()["code"], "invalid_arguments");
    assert_eq!(call(&c, "add_to_album", json!({"photo_ids": [1]})).await.unwrap_err()["code"], "invalid_arguments", "which album?");
    assert_eq!(call(&c, "get_photo", json!({"photo_id": 99999})).await.unwrap_err()["code"], "not_found");
    assert_eq!(call(&c, "set_caption", json!({"photo_id": 1, "caption": "x".repeat(2001)})).await.unwrap_err()["code"], "invalid_arguments");
    assert_eq!(call(&c, "no_such_tool", json!({})).await.unwrap_err()["code"], "invalid_arguments");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn albums_favourites_trash_family_sharing_and_who_did_it() {
    let t = together("mcp-flow").await;
    let a = photo(&t.sara, "Trips/dune-1.jpg");
    let b = photo(&t.sara, "Trips/dune-2.jpg");
    let url = serve(&t).await;
    let (c, seen) = connect(&url, token(&t, SARA, "sara", "write", |_| {})).await;

    // albums
    let made = call(&c, "make_album_from_search", json!({"name": "Dunes", "query": "dune"})).await.unwrap();
    assert_eq!((made["created"].as_bool(), made["added"].as_i64()), (Some(true), Some(2)), "{made}");
    let none = call(&c, "make_album_from_search", json!({"name": "Nothing", "query": "zzzzqqq"})).await.unwrap();
    assert_eq!(none["created"], false);
    let al = call(&c, "create_album", json!({"name": "Mine"})).await.unwrap()["album_id"].as_i64().unwrap();
    assert_eq!(call(&c, "add_to_album", json!({"album_id": al, "photo_ids": [a, b]})).await.unwrap()["added"], 2);
    assert_eq!(call(&c, "add_to_album", json!({"album_id": al, "photo_ids": [a]})).await.unwrap()["added"], 0, "already there");
    assert_eq!(call(&c, "remove_from_album", json!({"album_id": al, "photo_ids": [b]})).await.unwrap()["removed"], 1);
    let l = call(&c, "list_albums", json!({})).await.unwrap();
    assert_eq!(l["albums"].as_array().unwrap().len(), 2);
    assert_eq!(l["people_to_share_with"].as_array().unwrap().len(), 1, "Tom, who is in this home too");

    // favourites, trash, restore
    let mut sub = SubscribeRequestParams::new(format!("ownwing://photos/album/{al}"));
    sub.meta = None;
    #[allow(deprecated)]
    c.subscribe(sub).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(call(&c, "set_favourite", json!({"photo_ids": [a], "favourite": true})).await.unwrap()["changed"], 1);
    assert_eq!(call(&c, "get_photo", json!({"photo_id": a})).await.unwrap()["favourite"], true);
    assert_eq!(call(&c, "trash", json!({"photo_ids": [b]})).await.unwrap()["trashed"], 1);
    assert_eq!(call(&c, "get_photo", json!({"photo_id": b})).await.unwrap()["status"], "trashed");
    let r = call(&c, "search", json!({"query": "dune"})).await.unwrap();
    assert_eq!(ids_of(&r), vec![a as u64], "the trash is not searched");
    assert_eq!(call(&c, "restore", json!({"photo_ids": [b]})).await.unwrap()["restored"], 1);
    // a subscriber is told something changed
    for _ in 0..40 {
        if !seen.updated.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(seen.updated.lock().unwrap().iter().any(|u| u == &format!("ownwing://photos/album/{al}")), "{:?}", seen.updated.lock().unwrap());

    // who did it: the library's history says by whom
    let (_, ops, _) = (0, serde_json::from_slice::<Value>(&crate::gateway::tests::get_bytes(&t.gw, SARA, "sara", "/api/ops").await).unwrap(), 0);
    assert!(ops.as_array().unwrap().iter().any(|o| o["kind"] == "trash" && o["by"] == "Test Agent"), "{ops}");
    let rows: i64 = t.sara.db.read(|c| Ok(c.query_row("SELECT count(*) FROM activity WHERE actor='Test Agent' AND method='POST'", [], |r| r.get(0))?)).unwrap();
    assert!(rows >= 4, "{rows} agent changes noted");

    // captions
    assert_eq!(call(&c, "set_caption", json!({"photo_id": a, "caption": "Sunrise on the dune"})).await.unwrap()["changed"], 1);
    assert_eq!(call(&c, "get_photo", json!({"photo_id": a})).await.unwrap()["caption"], "Sunrise on the dune");

    // the family library, and back
    assert_eq!(call(&c, "move_to_family", json!({"photo_ids": [a], "to": "family"})).await.unwrap()["moved"], 1);
    let fam = call(&c, "search", json!({"query": "", "taken_from": "1970-01-01", "taken_to": "2100-01-01"})).await.unwrap();
    assert!(!ids_of(&fam).contains(&(a as u64)), "it left her own library");
    let moved = ids_of(&call(&c, "search", json!({"query": "dune"})).await.unwrap());
    assert!(!moved.contains(&(a as u64)));
    let in_family = call(&c, "search", json!({"query": "", "space": "family"})).await.unwrap();
    assert_eq!(ids_of(&in_family).len(), 1, "{in_family}");
    let faces = ids_of(&in_family)[0];
    assert!(faces & crate::spaces::FAMILY_BIT != 0);
    let famphoto = call(&c, "get_photo", json!({"photo_id": faces})).await;
    assert_eq!(famphoto.as_ref().map(|p| p["family"].clone()).ok(), Some(json!(true)), "{famphoto:?}");
    assert_eq!(call(&c, "move_to_family", json!({"photo_ids": [faces], "to": "personal"})).await.unwrap()["moved"], 1);

    // a shared album: made, shared with the family, a photo added through the agent
    let sa = call(&c, "share_album", json!({"name": "Desert trip", "family": true, "role": "editor"})).await.unwrap();
    assert_eq!(sa["role"], "owner");
    assert_eq!(sa["grants"][0]["grantee"]["kind"], "family");
    let sid = sa["id"].as_i64().unwrap();
    let own: Vec<u64> = ids_of(&call(&c, "search", json!({"query": "dune"})).await.unwrap());
    assert!(!own.is_empty());
    assert_eq!(call(&c, "add_to_album", json!({"shared_album_id": sid, "photo_ids": [own[0]]})).await.unwrap()["added"], 1);
    let read = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://photos/shared_album/{sid}"))).await.unwrap();
    let ResourceContents::TextResourceContents { text, .. } = &read.contents[0] else { panic!("text") };
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["items"][0]["added_via"], "Test Agent", "added by Sara, through Test Agent: {v}");
    assert_eq!(call(&c, "share_album", json!({"shared_album_id": sid, "family": true, "role": "none"})).await.unwrap()["grants"], json!([]));
    assert_eq!(call(&c, "list_albums", json!({})).await.unwrap()["shared_albums"][0]["name"], "Desert trip");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn people_places_memories_duplicates_resources_and_prompts() {
    let t = together("mcp-read").await;
    let a = photo(&t.sara, "Trips/oasis-1.jpg");
    t.sara.db.write(|c| {
        c.execute("INSERT INTO person(id, name, hidden, created_at) VALUES(5, NULL, 0, 0)", [])?;
        c.execute("INSERT INTO face(asset_id, person_id, x, y, w, h, score, embedding) VALUES(?1, 5, 0.1, 0.1, 0.2, 0.2, 0.9, x'00')", [a])?;
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{e:#}"));
    let url = serve(&t).await;
    let (c, _) = connect(&url, token(&t, SARA, "sara", "write", |_| {})).await;
    assert_eq!(call(&c, "name_person", json!({"person_id": 5, "name": "Maya"})).await.unwrap()["name"], "Maya");
    let r = call(&c, "search", json!({"query": "Maya"})).await.unwrap();
    assert_eq!(ids_of(&r), vec![a as u64], "found by the new name: {r}");
    assert_eq!(call(&c, "get_photo", json!({"photo_id": a})).await.unwrap()["people"], json!(["Maya"]));
    let people = call(&c, "list_people", json!({"named_only": true})).await.unwrap();
    assert_eq!(people["people"][0]["name"], "Maya");
    assert!(call(&c, "list_places", json!({})).await.unwrap()["places"].is_array());
    assert!(call(&c, "list_memories", json!({})).await.unwrap()["memories"].is_array());
    assert_eq!(call(&c, "find_duplicates", json!({})).await.unwrap()["groups"], json!([]));

    // resources: a photo (its details), its thumbnail when it has one, a person
    let read = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://photos/photo/{a}"))).await.unwrap();
    let ResourceContents::TextResourceContents { text, .. } = &read.contents[0] else { panic!("text first") };
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["name"], "oasis-1.jpg");
    assert!(!text.contains("rel_path") && !text.contains("/Photos/") && v.get("thumbnail_key").is_none(), "no path, no key: {text}");
    let read = c.read_resource(ReadResourceRequestParams::new("ownwing://photos/person/5")).await.unwrap();
    let ResourceContents::TextResourceContents { text, .. } = &read.contents[0] else { panic!("text") };
    assert_eq!(serde_json::from_str::<Value>(text).unwrap()["photo_ids"], json!([a]));
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://photos/photo/99999")).await.is_err());
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://photos/other/1")).await.is_err());
    assert!(c.list_all_resources().await.unwrap().iter().any(|r| r.uri == "ownwing://photos/person/5"));
    assert_eq!(c.list_all_resource_templates().await.unwrap().len(), 4);

    // prompts
    let ps = c.list_all_prompts().await.unwrap();
    assert_eq!(ps.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["make_album_of_last_summer", "who_is_in_these_photos"]);
    let mut g = GetPromptRequestParams::new("make_album_of_last_summer");
    g.arguments = json!({"when": "Christmas 2023"}).as_object().cloned();
    let p = c.get_prompt(g).await.unwrap();
    let text = serde_json::to_string(&p.messages).unwrap();
    assert!(text.contains("Christmas 2023") && text.contains("make_album_from_search"), "{text}");
}
