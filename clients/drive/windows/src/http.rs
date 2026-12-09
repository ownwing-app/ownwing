//! HTTP behind a trait: `Ureq` on a real network (Windows' certificate store, so an install's own CA
//! that the person trusted works; verification is never off), a fake in the tests.
use std::io::Read;
use std::time::Duration;

use crate::account::Error;

pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: &'static str, url: impl Into<String>) -> Self {
        Request { method, url: url.into(), headers: vec![], body: vec![] }
    }

    pub fn header(mut self, k: &str, v: impl Into<String>) -> Self {
        self.headers.push((k.to_ascii_lowercase(), v.into()));
        self
    }

    pub fn bearer(self, token: &str) -> Self {
        self.header("authorization", format!("Bearer {token}"))
    }

    pub fn json(self, v: &serde_json::Value) -> Self {
        let mut r = self.header("content-type", "application/json");
        r.body = serde_json::to_vec(v).unwrap_or_default();
        r
    }

    pub fn form(self, pairs: &[(&str, &str)]) -> Self {
        let mut s = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in pairs {
            s.append_pair(k, v);
        }
        let mut r = self.header("content-type", "application/x-www-form-urlencoded");
        r.body = s.finish().into_bytes();
        r
    }
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }

    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The server's sentence for a refusal: `error_description`, `error` (a string, as OwnWing's
    /// API writes it), or the status.
    pub fn message(&self) -> String {
        let v = self.json();
        v["error_description"].as_str().or(v["error"].as_str()).map(str::to_string).unwrap_or_else(|| format!("HTTP {}", self.status))
    }
}

pub trait Transport: Send + Sync {
    fn send(&self, req: Request) -> Result<Response, Error>;
}

pub struct Ureq {
    agent: ureq::Agent,
}

impl Ureq {
    pub fn new(user_agent: &str) -> Self {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent(user_agent)
            .tls_config(tls)
            .build();
        Ureq { agent: config.into() }
    }
}

impl Transport for Ureq {
    fn send(&self, req: Request) -> Result<Response, Error> {
        let mut b = ureq::http::Request::builder().method(req.method).uri(&req.url);
        for (k, v) in &req.headers {
            b = b.header(k.as_str(), v.as_str());
        }
        let r = b.body(req.body).map_err(|e| Error::Network(e.to_string()))?;
        let resp = self.agent.run(r).map_err(|e| Error::Network(e.to_string()))?;
        let (parts, body) = resp.into_parts();
        let mut bytes = vec![];
        body.into_reader().take(4 << 20).read_to_end(&mut bytes).map_err(|e| Error::Network(e.to_string()))?;
        Ok(Response { status: parts.status.as_u16(), body: bytes })
    }
}
