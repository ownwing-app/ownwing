//! OwnWing ID's own MCP server (`mcp.rs`) end to end: a real MCP client over HTTP, with the OwnWing
//! token the gateway would get by exchange. Who may call what, that changes are the web's own
//! (same audit, naming the agent), that no secret appears in any answer, and the contract snapshot.
use reqwest::{Method, StatusCode};
use rmcp::model::*;
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};

use crate::agents_test::GATEWAY_SECRET;
use crate::flows_test::{T, cookie_of};

type Client = RunningService<RoleClient, ()>;

impl T {
    /// An MCP client of OwnWing ID's `/mcp` carrying `token` (an exchanged OwnWing token).
    async fn mcp(&self, token: &str) -> Client {
        let cfg = StreamableHttpClientTransportConfig::with_uri(format!("{}/mcp", self.base)).auth_header(token.to_string());
        ().serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the agent connects")
    }

    /// The gateway's exchange of an agent's token for OwnWing ID itself, narrowed by `scope` when given.
    async fn id_token(&self, access: &str, scope: Option<&str>) -> String {
        let mut p = vec![("grant_type", crate::oidc::GRANT_EXCHANGE), ("subject_token", access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "id")];
        if let Some(s) = scope {
            p.push(("scope", s));
        }
        let (s, v) = self.gateway("/oauth/token", &p, GATEWAY_SECRET).await;
        assert_eq!(s, 200, "{v}");
        v["access_token"].as_str().unwrap().to_string()
    }

    /// The owner's agent connected with `grant`: (client id, an OwnWing ID token for it).
    async fn owner_agent(&self, grant: Value) -> (String, String) {
        let owner = self.owner_cookie().await;
        let (id, tok) = self.connected_agent(&owner, grant).await;
        let t = self.id_token(tok["access_token"].as_str().unwrap(), None).await;
        (id, t)
    }

    /// A signed-in member: (sub, session cookie).
    async fn member(&self, owner: &str) -> (String, String) {
        let (_, v) = self.send(Method::POST, "/api/admin/people", Some(owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
        let sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
        let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
        let r = self.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await;
        (sub, cookie_of(&r, "ow_session").unwrap())
    }

    /// An OwnWing ID token as the gateway would get it, made by hand (stale, narrowed or malformed).
    fn forge(&self, sub: &str, agent: Option<&str>, aud: &str, scope: &str, access: &str, auth_time: i64) -> String {
        let now = crate::env::now_s();
        crate::token::sign(
            &self.st.key,
            &crate::token::Claims {
                iss: "https://id.example.com".into(),
                sub: sub.into(),
                aud: aud.into(),
                iat: now,
                exp: now + 120,
                jti: crate::token::random_b64(16),
                auth_time,
                amr: vec!["device".into()],
                nonce: None,
                name: None,
                usr: None,
                kind: None,
                scope: Some(scope.into()),
                theme: None,
                locale: None,
                sid: None,
                acr: None,
                act: agent.map(|a| crate::token::Act { sub: format!("agent:{a}"), name: Some("Claude Code".into()) }),
                access: Some(access.into()),
            },
        )
    }
}

fn call(name: &str, args: Value) -> CallToolRequestParams {
    let mut p = CallToolRequestParams::new(name.to_string());
    p.arguments = args.as_object().cloned();
    p
}

fn names(r: &ListToolsResult) -> Vec<String> {
    r.tools.iter().map(|t| t.name.to_string()).collect()
}

/// A tool's answer: `Ok(structured content)` or `Err(error code)`.
async fn run(c: &Client, name: &str, args: Value) -> Result<Value, String> {
    let r = c.call_tool(call(name, args)).await.expect("the call is answered");
    let v = r.structured_content.clone().expect("structured content");
    if r.is_error == Some(true) { Err(v["error"]["code"].as_str().unwrap().to_string()) } else { Ok(v) }
}

#[tokio::test]
async fn an_admins_agent_runs_the_admin_tools_and_the_audit_names_it() {
    let t = T::new().await;
    let (agent, token) = t.owner_agent(json!({ "apps": {}, "admin": true })).await;
    let c = t.mcp(&token).await;

    let tools = c.list_tools(None).await.unwrap();
    assert_eq!(names(&tools), ["whoami", "list_apps", "list_people", "invite_person", "set_roles", "pause_person", "list_app_passwords", "revoke_app_password", "audit_log"]);
    for tool in &tools.tools {
        assert!(tool.output_schema.is_some() && tool.annotations.as_ref().is_some_and(|a| a.read_only_hint.is_some()), "{} has an output schema and annotations", tool.name);
    }

    let me = run(&c, "whoami", json!({})).await.unwrap();
    assert_eq!((me["person"]["sub"].as_str(), me["agent"]["admin"].as_bool(), me["agent"]["name"].as_str()), (Some("owner"), Some(true), Some("Claude Code")));
    let apps = run(&c, "list_apps", json!({})).await.unwrap();
    assert!(apps["apps"].as_array().unwrap().iter().any(|a| a["id"] == "photos"));

    // invite: the same function as the web, a link back
    let invited = run(&c, "invite_person", json!({ "username": "sam", "name": "Sam", "kind": "member" })).await.unwrap();
    let sub = invited["person"]["sub"].as_str().unwrap().to_string();
    assert!(invited["setupLink"].as_str().unwrap().starts_with("https://id.example.com/welcome#"));
    assert_eq!(run(&c, "invite_person", json!({ "username": "sam", "name": "Sam" })).await.unwrap_err(), "invalid_arguments", "the web's validation: a username is never reused");
    assert_eq!(run(&c, "invite_person", json!({ "username": "kim", "name": "Kim", "kind": "boss" })).await.unwrap_err(), "invalid_arguments");
    let people = run(&c, "list_people", json!({})).await.unwrap();
    assert_eq!(people["people"].as_array().unwrap().len(), 2);

    // roles: kind, validated against the apps the person has
    let edited = run(&c, "set_roles", json!({ "sub": sub, "kind": "guest", "apps": {} })).await.unwrap();
    assert_eq!(edited["person"]["kind"], "guest");
    assert_eq!(run(&c, "set_roles", json!({ "sub": sub })).await.unwrap_err(), "invalid_arguments");
    assert_eq!(run(&c, "set_roles", json!({ "sub": "u_nobodynobod", "kind": "member" })).await.unwrap_err(), "not_found");
    assert_eq!(run(&c, "set_roles", json!({ "sub": sub, "apps": { "photos": "no-such-role" } })).await.unwrap_err(), "invalid_arguments");

    // app passwords of a person: listed, never their letters or hash, revoked
    let mut apps = std::collections::BTreeMap::new();
    apps.insert("calendar".to_string(), crate::app_passwords::Access::Read);
    let p = t.st.app_passwords.add(&sub, "Sam's iPhone", apps, crate::session::hash_passcode("abcd-efgh-jkmn-pqrs")).unwrap();
    let listed = run(&c, "list_app_passwords", json!({ "sub": sub })).await.unwrap();
    assert_eq!(listed["passwords"][0]["name"], "Sam's iPhone");
    assert_eq!(run(&c, "revoke_app_password", json!({ "sub": sub, "id": "nope" })).await.unwrap_err(), "not_found");
    assert_eq!(run(&c, "revoke_app_password", json!({ "sub": sub, "id": p.id })).await.unwrap()["revoked"], true);
    assert_eq!(run(&c, "list_app_passwords", json!({ "sub": sub })).await.unwrap()["passwords"], json!([]));

    // the resource
    let r = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://id/person/{sub}"))).await.unwrap();
    assert!(serde_json::to_string(&r).unwrap().contains("Sam"));
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://id/person/u_nobodynobod")).await.is_err());
    assert!(c.list_resources(None).await.unwrap().resources.iter().any(|r| r.uri == format!("ownwing://id/person/{sub}")));

    // pause: through the web's function, the person's sessions end; never the owner or oneself
    assert_eq!(run(&c, "pause_person", json!({ "sub": "owner" })).await.unwrap_err(), "invalid_arguments");
    assert_eq!(run(&c, "pause_person", json!({ "sub": sub })).await.unwrap()["person"]["status"], "suspended");

    // the audit: the person, through the agent, in the entries and in the log tool
    let events = t.st.audit.recent(None, None, 50);
    for ev in ["admin.create", "admin.edit", "admin.apppassword.revoke", "admin.suspend"] {
        let e = events.iter().find(|e| e["event"] == ev).unwrap_or_else(|| panic!("{ev} in {events:?}"));
        assert_eq!(e["actor"], "owner");
        assert_eq!(e["detail"]["by"], "Owner, through Claude Code", "{ev}");
        assert_eq!(e["detail"]["through"]["agent"], agent.as_str());
    }
    let log = run(&c, "audit_log", json!({ "limit": 5 })).await.unwrap();
    assert_eq!(log["events"].as_array().unwrap().len(), 5);
    assert_eq!(log["events"][0]["event"], "admin.suspend");
    let theirs = run(&c, "audit_log", json!({ "sub": sub })).await.unwrap();
    assert!(theirs["events"].as_array().unwrap().iter().all(|e| e["subject"] == sub.as_str() || e["actor"] == sub.as_str()));
}

#[tokio::test]
async fn no_secret_is_ever_in_an_answer() {
    let t = T::new().await;
    let (_, token) = t.owner_agent(json!({ "apps": {}, "admin": true })).await;
    let c = t.mcp(&token).await;
    let invited = run(&c, "invite_person", json!({ "username": "sam", "name": "Sam" })).await.unwrap();
    let sub = invited["person"]["sub"].as_str().unwrap().to_string();
    let link = invited["setupLink"].as_str().unwrap().to_string();
    let code = link.split('#').nth(1).unwrap().to_string();
    let mut apps = std::collections::BTreeMap::new();
    apps.insert("calendar".to_string(), crate::app_passwords::Access::Write);
    t.st.app_passwords.add("owner", "Mac", apps, crate::session::hash_passcode("abcd-efgh-jkmn-pqrs")).unwrap();
    // a person with two-step codes, a passkey-less passcode: every secret the store holds
    let mut secrets: Vec<String> = vec![code, token.clone(), "abcd-efgh-jkmn-pqrs".into(), "scrypt".into(), "owner-passcode-1".into()];
    for u in t.st.users.all() {
        secrets.extend(u.passcode_hash.clone());
        secrets.push(u.webauthn_id.clone());
    }
    for p in t.st.app_passwords.list("owner") {
        secrets.push(serde_json::to_value(&p).unwrap()["hash"].as_str().unwrap().to_string());
    }
    // the agent's own access token
    let owner = t.owner_cookie().await;
    let (_, tok) = t.connected_agent(&owner, json!({ "apps": {}, "admin": true })).await;
    secrets.push(tok["access_token"].as_str().unwrap().into());
    secrets.push(tok["refresh_token"].as_str().unwrap().into());

    let mut out = vec![];
    for (name, args) in [("whoami", json!({})), ("list_apps", json!({})), ("list_people", json!({})), ("list_app_passwords", json!({ "sub": "owner" })), ("list_app_passwords", json!({ "sub": sub })), ("audit_log", json!({ "limit": 200 }))] {
        out.push(serde_json::to_string(&run(&c, name, args).await.unwrap()).unwrap());
    }
    out.push(serde_json::to_string(&c.read_resource(ReadResourceRequestParams::new("ownwing://id/person/owner".to_string())).await.unwrap()).unwrap());
    out.push(serde_json::to_string(&c.list_tools(None).await.unwrap()).unwrap());
    let all = out.join("\n");
    for s in secrets.iter().filter(|s| !s.is_empty()) {
        assert!(!all.contains(s.as_str()), "a secret is in an answer: {s}");
    }
    // and no key that holds one
    for key in ["passcodeHash", "passcode_hash", "totp", "hash\"", "refresh"] {
        assert!(!all.contains(key), "{key}");
    }
}

#[tokio::test]
async fn only_admins_with_the_switch_and_write_and_a_fresh_confirmation() {
    let t = T::new().await;
    let owner = t.owner_cookie().await;

    // an admin's agent without the switch: whoami and list_apps only
    let (_, tok) = t.connected_agent(&owner, json!({ "apps": {}, "admin": false })).await;
    let c = t.mcp(&t.id_token(tok["access_token"].as_str().unwrap(), None).await).await;
    assert_eq!(names(&c.list_tools(None).await.unwrap()), ["whoami", "list_apps"]);
    assert_eq!(run(&c, "whoami", json!({})).await.unwrap()["agent"]["admin"], false);
    for (name, args) in [("list_people", json!({})), ("audit_log", json!({})), ("invite_person", json!({ "username": "kim", "name": "Kim" })), ("list_app_passwords", json!({ "sub": "owner" }))] {
        assert_eq!(run(&c, name, args).await.unwrap_err(), "forbidden", "{name}");
    }
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://id/person/owner".to_string())).await.is_err());
    assert!(c.list_resources(None).await.unwrap().resources.is_empty());
    assert!(t.st.users.by_username("kim").is_none());

    // a member's agent can't have the switch; a token that claims it anyway is not an admin's
    let (sam, sam_cookie) = t.member(&owner).await;
    let (id, tok) = t.connected_agent(&sam_cookie, json!({ "apps": { "photos": "read" } })).await;
    let c = t.mcp(&t.id_token(tok["access_token"].as_str().unwrap(), None).await).await;
    assert_eq!(names(&c.list_tools(None).await.unwrap()), ["whoami", "list_apps"]);
    assert_eq!(run(&c, "list_people", json!({})).await.unwrap_err(), "forbidden");
    let forged = t.forge(&sam, Some(&id), "ownwing-id", "account admin", "write", crate::env::now_s());
    let c = t.mcp(&forged).await;
    assert_eq!(run(&c, "list_people", json!({})).await.unwrap_err(), "forbidden", "the person is not an admin now, whatever the token says");

    // the owner's admin agent, narrowed to read: reads, never changes
    let (_, tok) = t.connected_agent(&owner, json!({ "apps": {}, "admin": true })).await;
    let access = tok["access_token"].as_str().unwrap().to_string();
    let c = t.mcp(&t.id_token(&access, Some("id:read")).await).await;
    assert_eq!(run(&c, "list_people", json!({})).await.unwrap()["people"].as_array().unwrap().len(), 2);
    assert_eq!(run(&c, "invite_person", json!({ "username": "kim", "name": "Kim" })).await.unwrap_err(), "read_only");
    assert_eq!(run(&c, "pause_person", json!({ "sub": sam })).await.unwrap_err(), "read_only");

    // a stale confirmation: the web would ask for a step-up, so the tool says to do it in OwnWing ID
    let (id, _) = (id, 0);
    let _ = id;
    let admin_agent = t.st.agents.list("owner").into_iter().find(|a| a.admin).unwrap().client_id;
    let stale = t.forge("owner", Some(&admin_agent), "ownwing-id", "account admin", "write", crate::env::now_s() - 3600);
    let c = t.mcp(&stale).await;
    assert_eq!(run(&c, "list_people", json!({})).await.unwrap()["people"].as_array().unwrap().len(), 2, "reading needs no confirmation");
    let r = c.call_tool(call("pause_person", json!({ "sub": sam }))).await.unwrap();
    assert_eq!(r.is_error, Some(true));
    let m = r.structured_content.unwrap();
    assert_eq!(m["error"]["code"], "step_up_required");
    assert!(m["error"]["message"].as_str().unwrap().contains("in OwnWing ID"));
    assert_eq!(t.st.users.get(&sam).unwrap().status, crate::users::Status::Active);

    // the admin switch taken away, or the agent disconnected, counts at the next call
    let fresh = t.forge("owner", Some(&admin_agent), "ownwing-id", "account admin", "write", crate::env::now_s());
    let c = t.mcp(&fresh).await;
    assert_eq!(run(&c, "pause_person", json!({ "sub": sam })).await.unwrap()["person"]["status"], "suspended");
    let (s, _) = t.send(Method::PATCH, &format!("/api/account/agents/{admin_agent}"), Some(&owner), Some(json!({ "apps": {}, "admin": false }))).await;
    assert_eq!(s, 200);
    assert_eq!(run(&c, "list_people", json!({})).await.unwrap_err(), "forbidden", "the grant as it is now");
    t.send(Method::DELETE, &format!("/api/account/agents/{admin_agent}"), Some(&owner), None).await;
    let r = t.http.post(format!("{}/mcp", t.base)).bearer_auth(&fresh).header("accept", "application/json, text/event-stream").json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "disconnected");
}

#[tokio::test]
async fn the_endpoint_wants_an_exchanged_agent_token() {
    let t = T::new().await;
    let owner = t.owner_cookie().await;
    let (id, tok) = t.connected_agent(&owner, json!({ "apps": { "photos": "read" }, "admin": true })).await;
    let access = tok["access_token"].as_str().unwrap();
    let now = crate::env::now_s();
    let post = |auth: Option<String>, extra: Option<(&'static str, &'static str)>| {
        let mut r = t.http.post(format!("{}/mcp", t.base)).header("accept", "application/json, text/event-stream").json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
        if let Some(a) = auth {
            r = r.bearer_auth(a);
        }
        if let Some((k, v)) = extra {
            r = r.header(k, v);
        }
        async move { r.send().await.unwrap().status() }
    };
    assert_eq!(post(None, None).await, StatusCode::UNAUTHORIZED);
    assert_eq!(post(Some("garbage".into()), None).await, StatusCode::UNAUTHORIZED);
    // the agent's own access token, an app's token, an expired or a no-agent token: not this server's
    assert_eq!(post(Some(access.into()), None).await, StatusCode::UNAUTHORIZED);
    let photos = t.agent_exchange(access, "photos").await.1["access_token"].as_str().unwrap().to_string();
    assert_eq!(post(Some(photos), None).await, StatusCode::UNAUTHORIZED, "another audience");
    assert_eq!(post(Some(t.forge("owner", None, "ownwing-id", "account admin", "write", now)), None).await, StatusCode::FORBIDDEN, "no act: not an agent");
    assert_eq!(post(Some(t.forge("owner", Some("ag_unknown"), "ownwing-id", "account admin", "write", now)), None).await, StatusCode::UNAUTHORIZED, "an agent OwnWing ID does not know");
    assert_eq!(post(Some(t.forge("owner", Some(&id), "ownwing-id", "library", "write", now)), None).await, StatusCode::FORBIDDEN, "no account scope");
    // the good one passes, but never through a proxy
    let good = t.id_token(access, None).await;
    let st = post(Some(good.clone()), None).await;
    assert!(![StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND].contains(&st), "it reaches the MCP server: {st}");
    assert_eq!(post(Some(good), Some(("x-forwarded-for", "203.0.113.9"))).await, StatusCode::NOT_FOUND);
}

fn contract() -> String {
    serde_json::to_string_pretty(&json!({ "server": "ownwing-id", "tools": crate::mcp::catalogue(), "resources": ["ownwing://id/person/{sub}"] })).unwrap() + "\n"
}

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/mcp/id.json")
}

/// `packages/contracts/mcp/id.json`: the live tool list (names, descriptions, input and output schemas,
/// annotations) must be the snapshot. A change is deliberate: review it, then
/// `tools/scripts/agent/cargo.sh apps/auth/server test dump_mcp_contract -- --ignored` rewrites it.
#[test]
fn mcp_contract() {
    let snapshot = std::fs::read_to_string(contract_path()).expect("packages/contracts/mcp/id.json (dump_mcp_contract writes it)");
    assert_eq!(snapshot, contract(), "OwnWing ID's MCP tools changed: review it, then run dump_mcp_contract and commit packages/contracts/mcp/id.json");
}

#[test]
#[ignore]
fn dump_mcp_contract() {
    std::fs::create_dir_all(contract_path().parent().unwrap()).unwrap();
    std::fs::write(contract_path(), contract()).unwrap();
}
