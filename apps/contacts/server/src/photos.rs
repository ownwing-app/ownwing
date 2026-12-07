//! Photos, on the service network: the person's people and their faces (`tools/agent/trees/contacts.md`).
//! Photos' gateway answers `/internal/<sub>/…` to the services holding the key to its internal routes
//! (`/run/service/photos`: this server only), a short allow-list of its own API read as that person.
//! No Photos configured, or not answering: "not available".
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

pub struct Photos {
    base: String,
    key: stack::ServiceKey,
}

impl Photos {
    pub fn new(base: &str, key: stack::ServiceKey) -> Self {
        Photos { base: base.trim_end_matches('/').to_string(), key }
    }

    /// A request to Photos' internal routes, with the key to them.
    fn keyed<B>(&self, r: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        match self.key.header() {
            Some((name, value)) => r.header(name, value),
            None => r,
        }
    }

    pub fn configured(&self) -> bool {
        !self.base.is_empty()
    }

    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(8))).http_status_as_error(false).build().into()
    }

    fn url(&self, sub: &str, path: &str) -> Result<String> {
        if !self.configured() {
            return Err(anyhow!("no Photos"));
        }
        Ok(format!("{}/internal/{}{}", self.base, sub, path))
    }

    /// `[{id, name, count, face}]`, named people first.
    pub fn people(&self, sub: &str) -> Result<Vec<Value>> {
        let mut r = self.keyed(Self::agent().get(&self.url(sub, "/api/people")?)).call()?;
        if r.status() != 200 {
            return Err(anyhow!("Photos answered {}", r.status()));
        }
        let v: Value = r.body_mut().read_json()?;
        let mut out: Vec<Value> = v.as_array().or_else(|| v["people"].as_array()).cloned().unwrap_or_default();
        out.retain(|p| !p["hidden"].as_bool().unwrap_or(false));
        out.sort_by(|a, b| a["name"].is_null().cmp(&b["name"].is_null()).then(b["count"].as_i64().cmp(&a["count"].as_i64())));
        Ok(out.into_iter().map(|p| json!({ "id": p["id"], "name": p["name"], "count": p["count"], "face": p["face"] })).collect())
    }

    pub fn person(&self, sub: &str, id: i64) -> Result<Option<Value>> {
        let mut r = self.keyed(Self::agent().get(&self.url(sub, &format!("/api/people/{id}"))?)).call()?;
        match r.status().as_u16() {
            200 => Ok(Some(r.body_mut().read_json()?)),
            404 => Ok(None),
            s => Err(anyhow!("Photos answered {s}")),
        }
    }

    /// A square JPEG of a face.
    pub fn face(&self, sub: &str, id: i64) -> Result<Vec<u8>> {
        let mut r = self.keyed(Self::agent().get(&self.url(sub, &format!("/api/face/{id}?format=jpeg"))?)).call()?;
        if r.status() != 200 {
            return Err(anyhow!("Photos answered {}", r.status()));
        }
        Ok(r.body_mut().with_config().limit(8 << 20).read_to_vec()?)
    }

    /// Names a Photos person that has none.
    pub fn name(&self, sub: &str, id: i64, name: &str) -> Result<()> {
        let r = self.keyed(Self::agent().patch(&self.url(sub, &format!("/api/people/{id}"))?)).header("content-type", "application/json").send(json!({ "name": name }).to_string())?;
        if r.status().is_success() { Ok(()) } else { Err(anyhow!("Photos answered {}", r.status())) }
    }
}
