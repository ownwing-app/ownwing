//! HTTP behind a trait: `Ureq` on a real network (Windows' certificate store, so an install's own CA
//! that the person trusted works; verification is never off), a fake server in the tests
//! (`sync/fake.rs`). Bodies are streams: a download is never held whole in memory.
use std::io::Read;
use std::time::Duration;

use crate::{Error, Result};

pub struct Request {
    pub method: &'static str,
    pub url: String,
    /// names in lower case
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

    /// A form body. Every value is percent-encoded (`url::form_urlencoded`): a proxy in front of
    /// OwnWing blocks a raw `=http://`.
    pub fn form(self, pairs: &[(&str, &str)]) -> Self {
        let mut s = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in pairs {
            s.append_pair(k, v);
        }
        let mut r = self.header("content-type", "application/x-www-form-urlencoded");
        r.body = s.finish().into_bytes();
        r
    }

    #[cfg(test)]
    pub fn get_header(&self, k: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
}

pub struct Response {
    pub status: u16,
    /// names in lower case
    pub headers: Vec<(String, String)>,
    pub body: Box<dyn Read + Send>,
}

impl Response {
    pub fn header(&self, k: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    pub fn bytes(mut self) -> Result<Vec<u8>> {
        let mut v = vec![];
        self.body.read_to_end(&mut v)?;
        Ok(v)
    }

    pub fn json<T: serde::de::DeserializeOwned>(self) -> Result<T> {
        Ok(serde_json::from_slice(&self.bytes()?)?)
    }

    /// The body as JSON when 2xx, else `Error::Http` with the server's sentence.
    pub fn ok_json<T: serde::de::DeserializeOwned>(self) -> Result<T> {
        self.ok()?.json()
    }

    /// Itself when 2xx (or 304), else `Error::Http` with the server's sentence: `error_description`,
    /// `error` (a string, as OwnWing's and Files' APIs write it), or the status.
    pub fn ok(self) -> Result<Self> {
        if (200..300).contains(&self.status) || self.status == 304 {
            return Ok(self);
        }
        Err(self.refusal())
    }

    /// The error for a refused answer.
    pub fn refusal(self) -> Error {
        let status = self.status;
        let body = self.bytes().unwrap_or_default();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let message = v["error_description"].as_str().or(v["error"].as_str()).map(str::to_string).unwrap_or_else(|| format!("HTTP {status}"));
        Error::Http { status, message }
    }
}

pub trait Transport: Send + Sync {
    fn send(&self, req: Request) -> Result<Response>;
}

/// The real network.
pub struct Ureq {
    agent: ureq::Agent,
}

impl Ureq {
    pub fn new(user_agent: &str) -> Self {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        // no overall timeout: a download or the change stream can take as long as it takes
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_send_request(Some(Duration::from_secs(120)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .user_agent(user_agent)
            .tls_config(tls)
            .build();
        Ureq { agent: config.into() }
    }
}

impl Transport for Ureq {
    fn send(&self, req: Request) -> Result<Response> {
        let mut b = ureq::http::Request::builder().method(req.method).uri(&req.url);
        for (k, v) in &req.headers {
            b = b.header(k.as_str(), v.as_str());
        }
        let r = b.body(req.body.as_slice()).map_err(|e| Error::Protocol(e.to_string()))?;
        let resp = self.agent.run(r).map_err(|e| Error::Network(e.to_string()))?;
        let (parts, body) = resp.into_parts();
        let headers = parts.headers.iter().filter_map(|(k, v)| Some((k.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_string()))).collect();
        Ok(Response { status: parts.status.as_u16(), headers, body: Box::new(body.into_reader()) })
    }
}
