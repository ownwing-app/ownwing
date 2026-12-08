//! Coding agents end to end over HTTP (`agents.rs`): registration, the consent behind a fresh
//! sign-in, the code flow with PKCE bound to the MCP gateway, rotating refresh tokens, the gateway's
//! introspection and token exchange (`act`, `access`), connected agents, the audit entries, revoking.
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::flows_test::{CHALLENGE, T, VERIFIER, cookie_of};

pub(crate) const GATEWAY_SECRET: &str = "test-gateway-secret-0123456789abcdef";
pub(crate) const RESOURCE: &str = "https://mcp.example.com";
const CB: &str = "http://127.0.0.1:33418/callback";
const STATE: &str = "agent-state-1234";

fn param(loc: &str, name: &str) -> Option<String> {
    let q = loc.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.strip_prefix(&format!("{name}="))).map(|v| urlencoding::decode(v).unwrap().into_owned())
}

impl T {
    pub(crate) async fn owner_cookie(&self) -> String {
        let (s, v, c) = self.browser_signin(None, "owner", "owner-passcode-1").await;
        assert_eq!(s, 200, "{v}");
        c.unwrap()
    }

    async fn register(&self, body: Value) -> (StatusCode, Value) {
        let r = self.via.post(format!("{}/oauth/register", self.base)).header("x-real-ip", "10.0.0.3").json(&body).send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }

    /// `/oauth/authorize` for an agent; where it sends the browser.
    async fn agent_authorize(&self, cookie: Option<&str>, client: &str, redirect: &str, resource: &str) -> String {
        let url = format!(
            "{}/oauth/authorize?response_type=code&client_id={client}&redirect_uri={}&state={STATE}&code_challenge={CHALLENGE}&code_challenge_method=S256&resource={}",
            self.base,
            urlencoding::encode(redirect),
            urlencoding::encode(resource)
        );
        let mut r = self.http.get(url);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        let r = r.send().await.unwrap();
        r.headers().get("location").map(|l| l.to_str().unwrap().to_string()).unwrap_or_else(|| r.status().to_string())
    }

    async fn token_form(&self, p: Vec<(&'static str, String)>) -> (StatusCode, Value) {
        let r = self.http.post(format!("{}/oauth/token", self.base)).form(&p).send().await.unwrap();
        (r.status(), r.json::<Value>().await.unwrap())
    }

    /// A call the gateway makes with its client secret (HTTP Basic).
    pub(crate) async fn gateway(&self, path: &str, pairs: &[(&str, &str)], secret: &str) -> (StatusCode, Value) {
        let r = self.http.post(format!("{}{path}", self.base)).basic_auth("mcp", Some(secret)).form(pairs).send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }

    pub(crate) async fn agent_exchange(&self, access: &str, audience: &str) -> (StatusCode, Value) {
        self.gateway(
            "/oauth/token",
            &[("grant_type", crate::oidc::GRANT_EXCHANGE), ("subject_token", access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", audience)],
            GATEWAY_SECRET,
        )
        .await
    }

    /// Registers, connects for the owner with `grant`, and redeems a code: (client id, token answer).
    pub(crate) async fn connected_agent(&self, owner: &str, grant: Value) -> (String, Value) {
        let (_, reg) = self.register(json!({ "client_name": "Claude Code", "redirect_uris": [CB] })).await;
        let id = reg["client_id"].as_str().unwrap().to_string();
        let mut body = grant;
        body["client"] = json!(id);
        body["redirectUri"] = json!(CB);
        let (s, v) = self.send(Method::POST, "/api/agents/consent", Some(owner), Some(body)).await;
        assert_eq!(s, 200, "{v}");
        let loc = self.agent_authorize(Some(owner), &id, CB, RESOURCE).await;
        let code = param(&loc, "code").unwrap_or_else(|| panic!("{loc}"));
        let (s, tok) = self.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", &id), ("code", &code), ("redirect_uri", CB), ("code_verifier", VERIFIER), ("resource", RESOURCE)]).await;
        assert_eq!(s, 200, "{tok}");
        (id, tok)
    }
}

#[tokio::test]
async fn register_consent_code_refresh() {
    let t = T::new().await;
    // the metadata MCP clients read
    let (_, d) = t.get("/.well-known/oauth-authorization-server", None).await;
    assert_eq!(d["registration_endpoint"], "https://ownwing.example.com/oauth/register");
    assert_eq!(d["introspection_endpoint"], "https://ownwing.example.com/oauth/introspect");
    assert!(d["scopes_supported"].as_array().unwrap().contains(&json!("mcp")));
    assert_eq!(t.get("/.well-known/openid-configuration", None).await.1["registration_endpoint"], d["registration_endpoint"]);

    // registration: loopback or its own reverse-domain scheme, public, PKCE
    for (bad, why) in [
        (json!({ "client_name": "x", "redirect_uris": ["https://evil.example.com/cb"] }), "https"),
        (json!({ "client_name": "x", "redirect_uris": ["http://evil.example.com/cb"] }), "not loopback"),
        (json!({ "client_name": "x", "redirect_uris": [] }), "none"),
        (json!({ "client_name": "x", "redirect_uris": [CB], "token_endpoint_auth_method": "client_secret_basic" }), "a secret"),
        (json!({ "client_name": "x", "redirect_uris": [CB], "grant_types": ["client_credentials"] }), "another grant"),
    ] {
        assert_eq!(t.register(bad).await.0, StatusCode::BAD_REQUEST, "{why}");
    }
    let (s, reg) = t.register(json!({ "client_name": "Claude Code", "redirect_uris": [CB], "grant_types": ["authorization_code", "refresh_token"], "token_endpoint_auth_method": "none" })).await;
    assert_eq!(s, StatusCode::CREATED, "{reg}");
    assert_eq!(reg["token_endpoint_auth_method"], "none");
    let id = reg["client_id"].as_str().unwrap().to_string();
    assert!(id.starts_with("ag_"));

    // not signed in: to the sign-in page; signed in: to the consent page (pending)
    assert!(t.agent_authorize(None, &id, CB, RESOURCE).await.starts_with("/signin?return=%2Foauth%2Fauthorize%3F"));
    let owner = t.owner_cookie().await;
    // the resource must be the gateway
    let loc = t.agent_authorize(Some(&owner), &id, CB, "https://photos.example.com").await;
    assert_eq!(param(&loc, "error").as_deref(), Some("invalid_target"), "{loc}");
    let loc = t.agent_authorize(Some(&owner), &id, CB, RESOURCE).await;
    assert!(loc.starts_with(&format!("/agent?client={id}&return=")), "{loc}");
    assert!(param(&loc, "return").unwrap().contains("resource=https%3A%2F%2Fmcp.example.com"), "the request comes back whole");

    let consent = format!("/api/agents/consent?client={id}&redirect={}", urlencoding::encode(CB));
    let (s, info) = t.get(&consent, Some(&owner)).await;
    assert_eq!(s, 200, "{info}");
    assert_eq!(info["data"]["redirect"], CB, "the exact address the code goes to");
    assert_eq!((info["data"]["agent"]["name"].as_str(), info["data"]["agent"]["host"].as_str(), info["data"]["connected"].as_bool()), (Some("Claude Code"), Some("127.0.0.1"), Some(false)));
    let apps: Vec<&str> = info["data"]["apps"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(apps, ["photos", "notes", "calendar", "reminders", "contacts", "sample-notes"], "the apps they can open (Files is off here), extensions included; never the gateway");
    assert_eq!(info["data"]["canAdmin"], true);

    // denying sends the agent an error at its own address
    let (_, v) = t.send(Method::POST, "/api/agents/consent", Some(&owner), Some(json!({ "client": id, "deny": true, "redirectUri": CB, "state": STATE }))).await;
    let to = v["data"]["redirect"].as_str().unwrap();
    assert!(to.starts_with(CB) && param(to, "error").as_deref() == Some("access_denied") && param(to, "state").as_deref() == Some(STATE), "{to}");
    // an app they don't have, a made-up access: refused
    for bad in [json!({ "files": "read" }), json!({ "photos": "admin" })] {
        assert_eq!(t.send(Method::POST, "/api/agents/consent", Some(&owner), Some(json!({ "client": id, "redirectUri": CB, "apps": bad }))).await.0, 400);
    }
    let (s, v) = t.send(Method::POST, "/api/agents/consent", Some(&owner), Some(json!({ "client": id, "redirectUri": CB, "apps": { "photos": "read" }, "admin": false }))).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"]["agent"]["scopes"], json!(["mcp", "photos:read"]));

    // connected: straight back with a code, on any loopback port
    let other_port = "http://127.0.0.1:50999/callback";
    let loc = t.agent_authorize(Some(&owner), &id, other_port, RESOURCE).await;
    assert!(loc.starts_with(&format!("{other_port}?code=hac_")), "{loc}");
    assert_eq!(t.agent_authorize(Some(&owner), &id, "http://localhost:33418/callback", RESOURCE).await, "400 Bad Request", "another host: a page, no redirect");
    let code = param(&loc, "code").unwrap();
    let pairs = |code: &str, verifier: &str, resource: &str| -> Vec<(&'static str, String)> {
        vec![("grant_type", "authorization_code".into()), ("client_id", id.clone()), ("code", code.into()), ("redirect_uri", other_port.into()), ("code_verifier", verifier.into()), ("resource", resource.into())]
    };
    // a resource that isn't the gateway; a wrong verifier (that spends the code)
    assert_eq!(t.token_form(pairs(&code, VERIFIER, "https://photos.example.com")).await.1["error"], "invalid_target");
    assert_eq!(t.token_form(pairs(&code, &"x".repeat(43), RESOURCE)).await.1["error"], "invalid_grant");
    let code = param(&t.agent_authorize(Some(&owner), &id, other_port, RESOURCE).await, "code").unwrap();
    // a secret is refused: agents are public clients
    let r = t.http.post(format!("{}/oauth/token", t.base)).basic_auth(&id, Some("s3cret")).form(&pairs(&code, VERIFIER, RESOURCE)).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    let code = param(&t.agent_authorize(Some(&owner), &id, other_port, RESOURCE).await, "code").unwrap();
    let (s, tok) = t.token_form(pairs(&code, VERIFIER, RESOURCE)).await;
    assert_eq!(s, 200, "{tok}");
    assert_eq!((tok["scope"].as_str(), tok["token_type"].as_str(), tok.get("id_token")), (Some("mcp photos:read"), Some("Bearer"), None));
    let access = tok["access_token"].as_str().unwrap().to_string();
    let rt = tok["refresh_token"].as_str().unwrap().to_string();
    // the agent's token opens no account page of OwnWing
    assert_eq!(t.bearer(Method::GET, "/api/account", &access, None).await.0, 401);

    // refresh rotates; the old one shown again is reuse and ends the agent's tokens
    let (s, r1) = t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", &rt), ("resource", RESOURCE)]).await;
    assert_eq!(s, 200, "{r1}");
    let rt2 = r1["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(rt, rt2);
    let a2 = r1["access_token"].as_str().unwrap().to_string();
    // within the grace period only the one just replaced still rotates; an older one is reuse
    let (_, again) = t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", &rt2)]).await;
    let rt3 = again["refresh_token"].as_str().unwrap().to_string();
    let (s, _) = t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", &rt)]).await;
    assert_eq!(s, 400, "a token two generations old is reuse");
    assert_eq!(t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", &rt3)]).await.0, 400, "the family ended");
    assert_eq!(t.gateway("/oauth/introspect", &[("token", &a2)], GATEWAY_SECRET).await.1["active"], false);
}

#[tokio::test]
async fn an_extension_with_mcp_is_in_the_registry() {
    let t = T::new().await;
    let owner = t.owner_cookie().await;
    let (_, tok) = t.connected_agent(&owner, json!({ "apps": { "photos": "read", "sample-notes": "write" } })).await;
    let access = tok["access_token"].as_str().unwrap().to_string();
    assert_eq!(tok["scope"], "mcp photos:read sample-notes:write");
    let (s, reg) = t.bearer(Method::GET, "/internal/mcp/apps", &access, None).await;
    assert_eq!(s, 200, "{reg}");
    let apps = reg["data"]["apps"].as_array().unwrap();
    assert_eq!(apps.iter().find(|a| a["id"] == "sample-notes"), Some(&json!({ "id": "sample-notes", "name": "Sample Notes", "core": false, "mcp": "http://sample-notes:3000/mcp" })));
    // its token, by exchange: its roles, `access` and `act`
    let (s, x) = t.agent_exchange(&access, "sample-notes").await;
    assert_eq!(s, 200, "{x}");
    let c = t.check(x["access_token"].as_str().unwrap(), "sample-notes", None);
    assert_eq!(c.access.as_deref(), Some("write"));
    assert!(c.act.is_some());
}

#[tokio::test]
async fn the_gateway_introspects_and_exchanges() {
    let t = T::new().await;
    let owner = t.owner_cookie().await;
    let (id, tok) = t.connected_agent(&owner, json!({ "apps": { "photos": "read" }, "admin": true })).await;
    let access = tok["access_token"].as_str().unwrap().to_string();

    // introspection: the gateway only, with its secret
    assert_eq!(t.gateway("/oauth/introspect", &[("token", &access)], "wrong-secret-wrong-secret-wrong-1").await.0, 401);
    let r = t.http.post(format!("{}/oauth/introspect", t.base)).form(&[("client_id", "photos"), ("token", access.as_str())]).send().await.unwrap();
    assert_eq!(r.status(), 401, "another app can't");
    let (s, i) = t.gateway("/oauth/introspect", &[("token", &access)], GATEWAY_SECRET).await;
    assert_eq!(s, 200);
    assert_eq!((i["active"].as_bool(), i["sub"].as_str(), i["aud"].as_str(), i["client_id"].as_str()), (Some(true), Some("owner"), Some(RESOURCE), Some(id.as_str())));
    assert_eq!(i["scope"], "mcp photos:read id:admin");
    assert_eq!(i["act"], json!({ "sub": format!("agent:{id}"), "name": "Claude Code" }));

    // the exchange: one app's OwnWing token, the person's scopes there, `access` and `act`
    let (s, x) = t.agent_exchange(&access, "photos").await;
    assert_eq!(s, 200, "{x}");
    let c = t.check(x["access_token"].as_str().unwrap(), "photos", None);
    assert_eq!((c.sub.as_str(), c.scope.as_deref(), c.access.as_deref(), c.amr.as_slice()), ("owner", Some("library purge links shared"), Some("read"), &["device".to_string()][..]));
    assert_eq!(c.act.as_ref().map(|a| (a.sub.as_str(), a.name.as_deref())), Some((format!("agent:{id}").as_str(), Some("Claude Code"))));
    assert!(c.exp - c.iat <= 120);
    // the agent's token is signed for the gateway, and no app takes it as an OwnWing token
    let parts: Vec<&str> = access.split('.').collect();
    assert_eq!(parts.len(), 3, "a JWS");
    use base64::Engine;
    let payload: Value = serde_json::from_slice(&base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!((payload["aud"].as_str(), payload["client_id"].as_str(), payload["scope"].as_str()), (Some(RESOURCE), Some(id.as_str()), Some("mcp photos:read id:admin")));
    assert_eq!(payload["act"]["sub"], format!("agent:{id}"));
    assert!(crate::token::claims_of(&t.st.key.verifying_key(), &access, "https://ownwing.example.com").is_none(), "not an OwnWing token");
    let public = t.st.key.verifying_key();
    for aud in ["photos", RESOURCE] {
        assert!(crate::token::verify(&public, &access, &crate::token::Expect { issuer: "https://ownwing.example.com", audience: aud, nonce: None, now: crate::env::now_s() }).is_err());
    }

    // the gateway's registry: the apps it was given that the person may use, then OwnWing (admin)
    let (s, reg) = t.bearer(Method::GET, "/internal/mcp/apps", &access, None).await;
    assert_eq!(s, 200, "{reg}");
    assert_eq!(reg["data"]["apps"], json!([{ "id": "photos", "name": "Photos", "core": true, "mcp": "http://photos:8080/mcp" }, { "id": "id", "name": "OwnWing", "core": true, "mcp": "http://id:3000/mcp" }]));
    assert_eq!(t.bearer(Method::GET, "/internal/mcp/apps", "nope-nope-nope-nope-nope-nope-nope-nope", None).await.0, 401);
    let r = t.http.get(format!("{}/internal/mcp/apps", t.base)).bearer_auth(&access).header("x-forwarded-for", "203.0.113.9").send().await.unwrap();
    assert_eq!(r.status(), 404, "never through the proxy");

    // `scope` narrows, never widens
    let (_, x) = t.gateway("/oauth/token", &[("grant_type", crate::oidc::GRANT_EXCHANGE), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "id"), ("scope", "id:read")], GATEWAY_SECRET).await;
    let c = t.check(x["access_token"].as_str().unwrap(), "ownwing-id", None);
    assert_eq!(c.access.as_deref(), Some("read"), "asked for read only");

    // only the apps it was given; OwnWing's own with the admin switch
    assert_eq!(t.agent_exchange(&access, "sample-notes").await.0, 403);
    let (_, x) = t.agent_exchange(&access, "ownwing-id").await;
    let c = t.check(x["access_token"].as_str().unwrap(), "ownwing-id", None);
    assert_eq!((c.scope.as_deref(), c.access.as_deref()), (Some("account admin"), Some("write")));
    assert_eq!(t.agent_exchange(&access, "nowhere").await.0, 403);
    // only the gateway exchanges an agent's token, and only with its secret
    let (s, _) = t.gateway("/oauth/token", &[("grant_type", crate::oidc::GRANT_EXCHANGE), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "photos")], "nope-nope-nope-nope-nope-nope-nope").await;
    assert_eq!(s, 401);
    let (_, phone) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    let r = t.http.post(format!("{}/oauth/token", t.base)).form(&[("grant_type", crate::oidc::GRANT_EXCHANGE), ("client_id", "ownwing-ios"), ("subject_token", access.as_str()), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "photos")]).send().await.unwrap();
    assert_eq!(r.status(), 400, "the phone can't use an agent's token");
    assert!(phone["access_token"].is_string());

    // an edit counts at the next exchange
    let (s, v) = t.send(Method::PATCH, &format!("/api/account/agents/{id}"), Some(&owner), Some(json!({ "apps": { "photos": "write", "sample-notes": "read" }, "admin": false }))).await;
    assert_eq!(s, 200, "{v}");
    let c = t.check(t.agent_exchange(&access, "photos").await.1["access_token"].as_str().unwrap(), "photos", None);
    assert_eq!(c.access.as_deref(), Some("write"));
    let c = t.check(t.agent_exchange(&access, "ownwing-id").await.1["access_token"].as_str().unwrap(), "ownwing-id", None);
    assert_eq!(c.scope.as_deref(), Some("account"));

    // the audit entries: an app with the agent's token, the gateway with its secret
    let app_token = t.agent_exchange(&access, "photos").await.1["access_token"].as_str().unwrap().to_string();
    let r = t.http.post(format!("{}/internal/mcp/audit", t.base)).bearer_auth(&app_token).json(&json!({ "tool": "create_album", "targets": ["album:42"], "result": "ok" })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let r = t.http.post(format!("{}/internal/mcp/audit", t.base)).bearer_auth(&access).json(&json!({ "sub": "owner", "agent": id, "app": "photos", "tool": "resources/read", "targets": ["ownwing://photos/album/42"], "result": "ok" })).send().await.unwrap();
    assert_eq!(r.status(), 200, "the gateway with the agent's own token");
    let r = t.http.post(format!("{}/internal/mcp/audit", t.base)).basic_auth("mcp", Some(GATEWAY_SECRET)).json(&json!({ "sub": "owner", "agent": format!("agent:{id}"), "app": "photos", "tool": "search", "targets": [], "result": "ok" })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let r = t.http.post(format!("{}/internal/mcp/audit", t.base)).json(&json!({ "sub": "owner", "agent": id, "app": "photos", "tool": "x" })).send().await.unwrap();
    assert_eq!(r.status(), 401, "neither an agent's token nor the gateway");
    let r = t.http.post(format!("{}/internal/mcp/audit", t.base)).header("x-forwarded-for", "203.0.113.9").bearer_auth(&app_token).json(&json!({ "tool": "x" })).send().await.unwrap();
    assert_eq!(r.status(), 404, "never through the proxy");
    let (_, l) = t.get("/api/account/agents", Some(&owner)).await;
    let row = &l["data"]["agents"][0];
    assert_eq!((row["id"].as_str(), row["lastAction"]["tool"].as_str(), row["lastAction"]["app"].as_str()), (Some(id.as_str()), Some("search"), Some("photos")));
    assert_eq!(row["apps"], json!({ "photos": "write", "sample-notes": "read" }));
    let (_, act) = t.get("/api/account/activity", Some(&owner)).await;
    assert!(act.to_string().contains("agent.call") && act.to_string().contains("create_album"), "{act}");

    // disconnecting ends every token at once
    assert_eq!(t.send(Method::DELETE, &format!("/api/account/agents/{id}"), Some(&owner), None).await.0, 200);
    assert_eq!(t.gateway("/oauth/introspect", &[("token", &access)], GATEWAY_SECRET).await.1["active"], false);
    assert_eq!(t.agent_exchange(&access, "photos").await.0, 400);
    let rt = tok["refresh_token"].as_str().unwrap();
    assert_eq!(t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", rt)]).await.0, 401, "unknown agent now");
    assert_eq!(t.get("/api/account/agents", Some(&owner)).await.1["data"]["agents"], json!([]));
}

#[tokio::test]
async fn pausing_a_person_disconnects_their_agents_and_agents_stay_one_persons() {
    let t = T::new().await;
    let owner = t.owner_cookie().await;
    let (_, v) = t.send(Method::POST, "/api/admin/people", Some(&owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
    let sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
    let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
    let r = t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await;
    let sam = cookie_of(&r, "ow_session").unwrap();
    let (id, tok) = t.connected_agent(&sam, json!({ "apps": { "photos": "write" } })).await;
    let access = tok["access_token"].as_str().unwrap().to_string();
    // a member can't give an agent OwnWing's administration
    assert_eq!(t.send(Method::PATCH, &format!("/api/account/agents/{id}"), Some(&sam), Some(json!({ "apps": {}, "admin": true }))).await.0, 403);
    // someone else's browser can't take it over, nor see it
    assert_eq!(t.get(&format!("/api/agents/consent?client={id}"), Some(&owner)).await.0, 403);
    let loc = t.agent_authorize(Some(&owner), &id, CB, RESOURCE).await;
    assert_eq!(param(&loc, "error").as_deref(), Some("access_denied"), "{loc}");
    assert_eq!(t.send(Method::DELETE, &format!("/api/account/agents/{id}"), Some(&owner), None).await.0, 404);
    assert_eq!(t.agent_exchange(&access, "photos").await.0, 200);

    let (s, _) = t.send(Method::POST, &format!("/api/admin/people/{sub}/suspend"), Some(&owner), None).await;
    assert_eq!(s, 200);
    assert_eq!(t.gateway("/oauth/introspect", &[("token", &access)], GATEWAY_SECRET).await.1["active"], false);
    assert_eq!(t.agent_exchange(&access, "photos").await.0, 400);
    assert!(t.st.agents.get(&id).is_none(), "disconnected");
}

#[tokio::test]
async fn consent_shows_the_exact_address_and_binds_the_agent_to_it() {
    let t = T::new().await;
    // a scheme a browser answers would carry the code to any site: refused at registration
    let evil = json!({ "client_name": "Claude Code", "redirect_uris": [CB, "microsoft-edge:https://evil.example/cb"] });
    assert_eq!(t.register(evil).await.0, StatusCode::BAD_REQUEST);
    let app = "com.example.agent:/cb";
    let (s, reg) = t.register(json!({ "client_name": "Claude Code", "redirect_uris": [CB, app] })).await;
    assert_eq!(s, StatusCode::CREATED, "{reg}");
    let id = reg["client_id"].as_str().unwrap().to_string();
    let owner = t.owner_cookie().await;
    // the page names the address of the request being approved, not the first one registered
    let (s, info) = t.get(&format!("/api/agents/consent?client={id}&redirect={}", urlencoding::encode(app)), Some(&owner)).await;
    assert_eq!(s, 200, "{info}");
    assert_eq!((info["data"]["redirect"].as_str(), info["data"]["agent"]["host"].as_str(), info["data"]["agent"]["loopback"].as_bool()), (Some(app), Some("com.example.agent:"), Some(false)));
    for bad in ["", "com.example.agent:/other", "http://localhost:33418/callback"] {
        assert_eq!(t.get(&format!("/api/agents/consent?client={id}&redirect={}", urlencoding::encode(bad)), Some(&owner)).await.0, 400, "{bad}");
    }
    // connecting names the address approved; without it, nothing
    assert_eq!(t.send(Method::POST, "/api/agents/consent", Some(&owner), Some(json!({ "client": id, "apps": { "photos": "read" } }))).await.0, 400);
    let (s, v) = t.send(Method::POST, "/api/agents/consent", Some(&owner), Some(json!({ "client": id, "redirectUri": CB, "apps": { "photos": "read" } }))).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!((v["data"]["agent"]["host"].as_str(), v["data"]["agent"]["loopback"].as_bool()), (Some("127.0.0.1"), Some(true)));
    // from then on, codes go only there (a loopback address on any port)
    assert_eq!(t.agent_authorize(Some(&owner), &id, app, RESOURCE).await, "400 Bad Request", "the other address it registered");
    let other_port = "http://127.0.0.1:50999/callback";
    assert!(t.agent_authorize(Some(&owner), &id, other_port, RESOURCE).await.starts_with(&format!("{other_port}?code=hac_")));
}

#[tokio::test]
async fn registrations_are_limited_per_address() {
    let t = T::new().await;
    for i in 0..crate::agents::REGISTRATIONS_PER_ADDRESS {
        assert_eq!(t.register(json!({ "client_name": format!("a{i}"), "redirect_uris": [CB] })).await.0, StatusCode::CREATED);
    }
    assert_eq!(t.register(json!({ "client_name": "one more", "redirect_uris": [CB] })).await.0, StatusCode::TOO_MANY_REQUESTS);
}

/// `packages/contracts/auth/agents.json`: run with the other fixtures
/// (`cargo test dump_fixtures -- --ignored --nocapture`).
#[tokio::test]
#[ignore]
async fn dump_fixtures_agents() {
    let t = T::new().await;
    let owner = t.owner_cookie().await;
    let (_, register) = t.register(json!({ "client_name": "Claude Code", "redirect_uris": [CB] })).await;
    let pending = register["client_id"].as_str().unwrap();
    let (_, consent) = t.get(&format!("/api/agents/consent?client={pending}&redirect={}", urlencoding::encode(CB)), Some(&owner)).await;
    let (id, tok) = t.connected_agent(&owner, json!({ "apps": { "photos": "write", "sample-notes": "read" }, "admin": true })).await;
    let access = tok["access_token"].as_str().unwrap().to_string();
    let (_, x) = t.agent_exchange(&access, "photos").await;
    let r = t.http.post(format!("{}/internal/mcp/audit", t.base)).bearer_auth(x["access_token"].as_str().unwrap()).json(&json!({ "tool": "create_album", "targets": ["album:42"], "result": "ok" })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let (_, introspect) = t.gateway("/oauth/introspect", &[("token", &access)], GATEWAY_SECRET).await;
    let (_, list) = t.get("/api/account/agents", Some(&owner)).await;
    let (_, edited) = t.send(Method::PATCH, &format!("/api/account/agents/{id}"), Some(&owner), Some(json!({ "apps": { "photos": "read" }, "admin": false }))).await;
    let fixture = json!({ "register": register, "consent": consent, "list": list, "edited": edited, "introspect": introspect, "exchange": { "issued_token_type": x["issued_token_type"], "token_type": x["token_type"], "expires_in": x["expires_in"], "scope": x["scope"] } });
    println!("FIXTURE agents.json {}", serde_json::to_string(&fixture).unwrap());
}

/// An agent on another computer than the browser (over SSH): it registers OwnWing's code page beside
/// its loopback, and the code comes to the page for the person to copy, for five minutes.
#[tokio::test]
async fn code_page_for_an_agent_elsewhere() {
    let t = T::new().await;
    let page = "https://ownwing.example.com/agent/code";
    // only OwnWing's own page, exactly
    for bad in ["https://evil.example.com/agent/code", "https://ownwing.example.com/agent/code/x", "https://ownwing.example.com/agent/codes"] {
        assert_eq!(t.register(json!({ "client_name": "x", "redirect_uris": [CB, bad] })).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (s, reg) = t.register(json!({ "client_name": "OwnWing MCP bridge (server)", "redirect_uris": [CB, page] })).await;
    assert_eq!(s, StatusCode::CREATED, "{reg}");
    let id = reg["client_id"].as_str().unwrap().to_string();
    let owner = t.owner_cookie().await;

    // the consent page says it runs elsewhere, and the person approves that address
    let (_, info) = t.get(&format!("/api/agents/consent?client={id}&redirect={}", urlencoding::encode(page)), Some(&owner)).await;
    assert_eq!((info["data"]["agent"]["remote"].as_bool(), info["data"]["agent"]["loopback"].as_bool(), info["data"]["redirect"].as_str()), (Some(true), Some(false), Some(page)), "{info}");
    let (s, v) = t.send(Method::POST, "/api/agents/consent", Some(&owner), Some(json!({ "client": id, "redirectUri": page, "apps": { "photos": "read" } }))).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"]["agent"]["remote"], true, "kept as the one address approved");

    // the code goes to the page; the loopback is no longer its address
    let loc = t.agent_authorize(Some(&owner), &id, page, RESOURCE).await;
    assert!(loc.starts_with(&format!("{page}?code=")), "{loc}");
    assert_eq!(param(&loc, "state").as_deref(), Some(STATE));
    let code = param(&loc, "code").unwrap();
    let loopback = t.agent_authorize(Some(&owner), &id, CB, RESOURCE).await;
    assert!(param(&loopback, "code").is_none(), "{loopback}");
    let (s, tok) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", &id), ("code", &code), ("redirect_uri", page), ("code_verifier", VERIFIER), ("resource", RESOURCE)]).await;
    assert_eq!(s, 200, "{tok}");
    assert_eq!(tok["scope"], "mcp photos:read");
}

#[test]
fn a_code_for_the_page_lasts_five_minutes() {
    assert_eq!(crate::agents::code_page("https://ownwing.example.com/"), "https://ownwing.example.com/agent/code");
    assert!(crate::agents::CODE_PAGE_MS >= 5 * crate::oidc::CODE_MS);
}
