//! The web sign-in (packages/contracts/auth/README.md § OpenID Connect, § A web app): authorization code +
//! PKCE, the code traded server to server, the ID token (an OwnWing token) verified with this
//! browser's nonce. Framework-free: you set the cookie and redirect with your own server.
//!
//! ```text
//! GET /auth/login?next     Pending::new(next) → `ow_state` cookie (HttpOnly; Secure; SameSite=Lax;
//!                          Path=/auth; Max-Age=600) = pending.cookie_value(); 302 authorize_url
//! GET /auth/callback       Pending::from_cookie; state == pending.state; iss == config.issuer;
//!                          finish(code, &pending, now) → Claims; your session; 302 pending.next
//! ```
use crate::token::{Claims, MemorySpent, Spent, parse_key, verify_token};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::VerifyingKey;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Where OwnWing ID is and who you are to it.
#[derive(Clone, Debug)]
pub struct Config {
    /// your client id: the manifest's `id`
    pub client_id: String,
    /// `OWNWING_ID_ISSUER`: OwnWing ID's address, the tokens' `iss`
    pub issuer: String,
    /// `OWNWING_ID_URL`: where browsers go (authorize, logout); usually the issuer
    pub url: String,
    /// `OWNWING_ID_TOKEN_URL`: where your server trades a code, on the stack's network
    pub token_url: String,
    /// your callback, exactly as registered: `https://<your host>/auth/callback`
    pub redirect_uri: String,
    /// where OwnWing ID sends the browser after signing out
    pub post_logout_redirect_uri: String,
    /// `OWNWING_ID_PUBLIC_KEY` (32 bytes, base64url); missing or malformed = every sign-in refused
    pub public_key: Option<String>,
}

impl Config {
    /// From the variables the stack sets: `OWNWING_ID_ISSUER`, `OWNWING_ID_URL`, `OWNWING_ID_TOKEN_URL`,
    /// `OWNWING_ID_PUBLIC_KEY`. `public_url` is your app's own origin.
    pub fn from_env(client_id: &str, public_url: &str) -> Self {
        Self::from_vars(client_id, public_url, |k| std::env::var(k).ok())
    }

    pub fn from_vars(client_id: &str, public_url: &str, var: impl Fn(&str) -> Option<String>) -> Self {
        let get = |k: &str| var(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let issuer = get("OWNWING_ID_ISSUER").unwrap_or_else(|| "https://id.ownwing.localhost".into());
        let public_url = public_url.trim_end_matches('/');
        Config {
            client_id: client_id.into(),
            url: get("OWNWING_ID_URL").unwrap_or_else(|| issuer.clone()).trim_end_matches('/').into(),
            issuer,
            token_url: get("OWNWING_ID_TOKEN_URL").unwrap_or_else(|| "http://id:3000/oauth/token".into()),
            redirect_uri: format!("{public_url}/auth/callback"),
            post_logout_redirect_uri: format!("{public_url}/"),
            public_key: get("OWNWING_ID_PUBLIC_KEY"),
        }
    }
}

/// Why a sign-in didn't finish.
#[derive(Debug, PartialEq)]
pub enum Refused {
    /// OWNWING_ID_PUBLIC_KEY is missing or malformed: answer 500 (fail closed)
    NotConfigured,
    /// OwnWing ID couldn't be reached, or answered something that isn't OAuth: answer 502
    Unreachable(String),
    /// OwnWing ID refused the code, or the ID token failed verification: answer 401
    Refused(String),
}

pub struct SignIn {
    pub config: Config,
    key: Option<VerifyingKey>,
    spent: Arc<dyn Spent>,
}

impl SignIn {
    pub fn new(config: Config) -> Self {
        let key = config.public_key.as_deref().and_then(parse_key);
        SignIn { config, key, spent: Arc::new(MemorySpent::default()) }
    }

    /// Keeps spent token ids in `spent` (your database) instead of in memory.
    pub fn with_spent(mut self, spent: Arc<dyn Spent>) -> Self {
        self.spent = spent;
        self
    }

    /// The public key, or None when sign-in can't work yet.
    pub fn key(&self) -> Option<&VerifyingKey> {
        self.key.as_ref()
    }

    /// The spent-token store, to verify events and phone tokens with the same one.
    pub fn spent(&self) -> &dyn Spent {
        self.spent.as_ref()
    }

    /// OwnWing ID's authorization endpoint for this sign-in.
    pub fn authorize_url(&self, p: &Pending, fresh: &Fresh) -> String {
        let c = &self.config;
        let mut u = format!(
            "{}/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope=openid%20profile&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
            c.url,
            enc(&c.client_id),
            enc(&c.redirect_uri),
            enc(&p.state),
            enc(&p.nonce),
            p.challenge()
        );
        if let Some(pr) = fresh.prompt {
            u.push_str(&format!("&prompt={pr}"));
        }
        if let Some(m) = fresh.max_age {
            u.push_str(&format!("&max_age={m}"));
        }
        u
    }

    /// The token request for a code, if you bring your own HTTP client: POST `token_url` with this
    /// form (`application/x-www-form-urlencoded`), then [`parse_token_answer`].
    pub fn token_request(&self, code: &str, verifier: &str) -> Vec<(&'static str, String)> {
        vec![
            ("grant_type", "authorization_code".into()),
            ("code", code.into()),
            ("redirect_uri", self.config.redirect_uri.clone()),
            ("code_verifier", verifier.into()),
            ("client_id", self.config.client_id.clone()),
        ]
    }

    /// Trades the code for its ID token, server to server: a public client, PKCE, no secret. Blocking.
    #[cfg(feature = "redeem")]
    pub fn redeem(&self, code: &str, verifier: &str) -> Result<String, Refused> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None)
            .timeout_connect(Some(std::time::Duration::from_secs(5)))
            .timeout_global(Some(std::time::Duration::from_secs(15)))
            .build()
            .into();
        let url = &self.config.token_url;
        let form = self.token_request(code, verifier);
        let mut res = agent
            .post(url)
            .header("accept", "application/json")
            .send_form(form.iter().map(|(k, v)| (*k, v.as_str())))
            .map_err(|e| Refused::Unreachable(format!("{url}: {e}")))?;
        let status = res.status().as_u16();
        let body = res.body_mut().with_config().limit(256 * 1024).read_to_string().map_err(|e| Refused::Unreachable(format!("{url}: {e}")))?;
        parse_token_answer(status, &body)
    }

    /// GET /auth/callback, once the state and `iss` are checked: trades the code and verifies the
    /// ID token (this browser's nonce, single use). Blocking: call it off your async threads.
    #[cfg(feature = "redeem")]
    pub fn finish(&self, code: &str, p: &Pending, now: i64) -> Result<Claims, Refused> {
        if self.key.is_none() {
            return Err(Refused::NotConfigured);
        }
        let id_token = self.redeem(code, &p.verifier)?;
        self.verify_id_token(&id_token, p, now)
    }

    /// Verifies the ID token the token endpoint answered for this sign-in.
    pub fn verify_id_token(&self, id_token: &str, p: &Pending, now: i64) -> Result<Claims, Refused> {
        let key = self.key.as_ref().ok_or(Refused::NotConfigured)?;
        verify_token(key, &self.config.issuer, &self.config.client_id, id_token, Some(&p.nonce), now, self.spent.as_ref()).map_err(|e| Refused::Refused(e.into()))
    }

    /// OwnWing ID's sign-out for this browser, then back to you: send the browser there after
    /// ending your own session.
    pub fn logout_url(&self) -> String {
        format!("{}/oauth/logout?client_id={}&post_logout_redirect_uri={}", self.config.url, enc(&self.config.client_id), enc(&self.config.post_logout_redirect_uri))
    }
}

/// The ID token from the token endpoint's answer, or why not.
pub fn parse_token_answer(status: u16, body: &str) -> Result<String, Refused> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| Refused::Unreachable(format!("the token endpoint answered {status} without JSON")))?;
    match (status, v.get("id_token").and_then(|t| t.as_str())) {
        (200, Some(t)) => Ok(t.to_string()),
        (200, None) => Err(Refused::Refused("no ID token in OwnWing ID's answer".into())),
        _ => {
            let what = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().take(200).collect::<String>();
            Err(Refused::Refused(format!("{} {}", what("error"), what("error_description")).trim().to_string()))
        }
    }
}

/// A sign-in on its way, from `/auth/login` to `/auth/callback`, in the `ow_state` cookie as
/// `state.nonce.verifier.base64url(next)`.
#[derive(Debug, PartialEq, Clone)]
pub struct Pending {
    pub state: String,
    /// the ID token's `nonce` must be this
    pub nonce: String,
    /// PKCE: 64 URL-safe characters (RFC 7636 asks 43–128)
    pub verifier: String,
    /// where to go back to (a same-site path)
    pub next: String,
}

impl Pending {
    pub fn new(next: &str) -> Self {
        Pending { state: random_token(24), nonce: random_token(24), verifier: random_token(48), next: safe_next(Some(next)).into() }
    }

    /// The PKCE challenge: base64url(SHA-256(verifier)), 43 characters.
    pub fn challenge(&self) -> String {
        B64.encode(Sha256::digest(self.verifier.as_bytes()))
    }

    pub fn cookie_value(&self) -> String {
        format!("{}.{}.{}.{}", self.state, self.nonce, self.verifier, B64.encode(&self.next))
    }

    /// The cookie back; anything else (an older cookie, an edited one) is no sign-in of ours.
    pub fn from_cookie(v: &str) -> Option<Self> {
        let mut it = v.splitn(4, '.');
        let (state, nonce, verifier, next) = (it.next()?, it.next()?, it.next()?, it.next()?);
        let url_safe = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !url_safe(state) || !url_safe(nonce) || !url_safe(verifier) || !(43..=128).contains(&verifier.len()) {
            return None;
        }
        let next = B64.decode(next).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        Some(Pending { state: state.into(), nonce: nonce.into(), verifier: verifier.into(), next: safe_next(Some(&next)).into() })
    }

    /// The callback's `state` is this sign-in's (constant time).
    pub fn same_state(&self, state: Option<&str>) -> bool {
        state.is_some_and(|s| s.len() == self.state.len() && s.bytes().zip(self.state.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0)
    }
}

/// A fresh sign-in OwnWing ID may be asked for: `prompt` (`login`: Face ID or the passcode
/// again; `none`; `consent`) and `max_age` (seconds since the last real check).
#[derive(Debug, Default, PartialEq)]
pub struct Fresh {
    pub prompt: Option<&'static str>,
    pub max_age: Option<u64>,
}

impl Fresh {
    /// From `/auth/login`'s query; unknown values are dropped.
    pub fn of(prompt: Option<&str>, max_age: Option<&str>) -> Self {
        let prompt = match prompt {
            Some("login") => Some("login"),
            Some("none") => Some("none"),
            Some("consent") => Some("consent"),
            _ => None,
        };
        let max_age = max_age.filter(|m| !m.is_empty() && m.len() <= 9 && m.bytes().all(|b| b.is_ascii_digit())).and_then(|m| m.parse().ok());
        Fresh { prompt, max_age }
    }
}

/// Only same-site paths: "/" then not "/" or "\" (which browsers read as "//"), no control characters.
pub fn safe_next(next: Option<&str>) -> &str {
    match next {
        Some(n) if n.starts_with('/') && !n[1..].starts_with(['/', '\\']) && !n.contains('\\') && !n.chars().any(|c| c.is_whitespace() || c.is_control()) => n,
        _ => "/",
    }
}

/// `bytes` random bytes, base64url.
pub fn random_token(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("the system's random source");
    B64.encode(b)
}

/// Percent-encodes a query value (RFC 3986 unreserved characters pass).
fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
