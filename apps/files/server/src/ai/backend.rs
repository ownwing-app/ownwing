//! The models behind the AI features: `photos-ml` over the internal network (`FILES_ML_URL`), or a
//! deterministic stand-in (`fake`, `fake-gpu`) for dev servers, fixtures and tests. Every call is
//! blocking (run it on a blocking thread) and nothing leaves the server.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use base64::Engine;
use serde_json::{Value, json};

/// What the models can do right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Health {
    /// the service answers and its text embedder is there: meaning, OCR, similar files
    pub ml: bool,
    /// a local language model on a GPU: ask your files, summaries
    pub ask: bool,
}

/// A query in both vector spaces: documents' passages and pictures.
pub struct QueryVecs {
    pub doc: Vec<f32>,
    pub img: Option<Vec<f32>>,
}

/// A picture's vector and the text read in it.
pub struct Picture {
    pub vec: Option<Vec<f32>>,
    pub text: String,
}

pub trait Backend: Send + Sync {
    fn health(&self) -> Health;
    /// Names the vectors: a change re-embeds everything.
    fn model(&self) -> String;
    /// The lowest cosine that still means "about the same thing", per space (doc, img).
    fn floors(&self) -> (f32, f32);
    /// The cosine from which two files are near duplicates, per space (doc, img).
    fn near(&self) -> (f32, f32);
    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
    fn embed_query(&self, text: &str) -> Result<QueryVecs>;
    /// `embed`: its vector; `ocr`: the words in it.
    fn picture(&self, bytes: &[u8], embed: bool, ocr: bool) -> Result<Picture>;
    /// The local model's answer (GPU only).
    fn generate(&self, system: &str, prompt: &str, max_tokens: u32) -> Result<String>;
}

pub fn of(cfg: Option<&str>) -> Option<Box<dyn Backend>> {
    match cfg.map(str::trim).filter(|s| !s.is_empty())? {
        "fake" => Some(Box::new(Fake { gpu: false })),
        "fake-gpu" => Some(Box::new(Fake { gpu: true })),
        url => Some(Box::new(Http::new(url))),
    }
}

pub fn normalise(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter_mut().for_each(|x| *x /= n);
    v
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return -1.0;
    }
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// ---------- photos-ml ----------

pub struct Http {
    url: String,
    agent: ureq::Agent,
    slow: ureq::Agent,
    seen: Mutex<Option<(Instant, Health, String)>>,
}

impl Http {
    fn new(url: &str) -> Http {
        let agent = |secs| -> ureq::Agent {
            ureq::Agent::config_builder()
                .http_status_as_error(false)
                .max_redirects(0)
                .proxy(None)
                .timeout_connect(Some(Duration::from_secs(3)))
                .timeout_global(Some(Duration::from_secs(secs)))
                .build()
                .into()
        };
        Http { url: url.trim_end_matches('/').to_string(), agent: agent(20), slow: agent(300), seen: Mutex::new(None) }
    }

    fn post(&self, slow: bool, path: &str, body: &Value) -> Result<Value> {
        let url = format!("{}{path}", self.url);
        let a = if slow { &self.slow } else { &self.agent };
        let mut res = a.post(&url).header("content-type", "application/json").send(body.to_string()).with_context(|| format!("{url}"))?;
        let status = res.status().as_u16();
        let text = res.body_mut().with_config().limit(64 << 20).read_to_string().with_context(|| format!("{url}"))?;
        anyhow::ensure!(status == 200, "{url} answered {status}: {}", text.chars().take(200).collect::<String>());
        Ok(serde_json::from_str(&text)?)
    }

    fn look(&self) -> (Health, String) {
        let mut seen = self.seen.lock().unwrap();
        if let Some((at, h, m)) = seen.as_ref()
            && at.elapsed() < Duration::from_secs(30)
        {
            return (*h, m.clone());
        }
        let got = (|| -> Result<Value> {
            let mut res = self.agent.get(&format!("{}/health", self.url)).call()?;
            Ok(serde_json::from_str(&res.body_mut().with_config().limit(1 << 20).read_to_string()?)?)
        })();
        let (h, m) = match got {
            Ok(v) => (
                Health { ml: v["files"]["text"].as_bool() == Some(true), ask: v["files"]["llm"].as_bool() == Some(true) },
                v["files"]["model"].as_str().unwrap_or("").to_string(),
            ),
            Err(e) => {
                tracing::debug!("photos-ml: {e:#}");
                (Health::default(), String::new())
            }
        };
        *seen = Some((Instant::now(), h, m.clone()));
        (h, m)
    }
}

fn floats(v: &Value) -> Option<Vec<f32>> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).filter(|x: &Vec<f32>| !x.is_empty())
}

impl Backend for Http {
    fn health(&self) -> Health {
        self.look().0
    }
    fn model(&self) -> String {
        self.look().1
    }
    fn floors(&self) -> (f32, f32) {
        // e5's cosines sit high (unrelated passages ~0.70); SigLIP2's text-to-picture ones low (Photos' search floor)
        (0.80, 0.08)
    }
    fn near(&self) -> (f32, f32) {
        (0.985, 0.95)
    }
    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let v = self.post(true, "/files/embed", &json!({ "texts": texts, "kind": "passage" }))?;
        let out: Vec<Vec<f32>> = v["vectors"].as_array().ok_or_else(|| anyhow!("no vectors"))?.iter().map(|x| floats(x).unwrap_or_default()).collect();
        anyhow::ensure!(out.len() == texts.len(), "photos-ml answered {} vectors for {} passages", out.len(), texts.len());
        Ok(out)
    }
    fn embed_query(&self, text: &str) -> Result<QueryVecs> {
        let v = self.post(false, "/files/query", &json!({ "text": text }))?;
        Ok(QueryVecs { doc: floats(&v["doc"]).ok_or_else(|| anyhow!("no vector"))?, img: floats(&v["img"]) })
    }
    fn picture(&self, bytes: &[u8], embed: bool, ocr: bool) -> Result<Picture> {
        let mut stages = vec![];
        if embed {
            stages.push("embed");
        }
        if ocr {
            stages.push("ocr");
        }
        let v = self.post(true, "/files/picture", &json!({ "image": base64::engine::general_purpose::STANDARD.encode(bytes), "stages": stages }))?;
        Ok(Picture { vec: floats(&v["img"]), text: v["text"].as_str().unwrap_or("").to_string() })
    }
    fn generate(&self, system: &str, prompt: &str, max_tokens: u32) -> Result<String> {
        let v = self.post(true, "/files/generate", &json!({ "system": system, "prompt": prompt, "max_tokens": max_tokens }))?;
        Ok(v["text"].as_str().unwrap_or("").trim().to_string())
    }
}

// ---------- the stand-in ----------

/// Deterministic vectors: each word (folded, with a few words of the same meaning sharing one) lands
/// in one of 64 buckets, so passages that share meaning share buckets. A "picture" is any file whose
/// bytes hold `FAKEIMG:<words>` (what it shows) and `OCR:<words>` (the text in it).
pub struct Fake {
    pub gpu: bool,
}

const SAME: [(&str, &str); 10] = [
    ("apartment", "flat"),
    ("rental", "lease"),
    ("bail", "lease"),
    ("logement", "flat"),
    ("boiler", "heater"),
    ("chaudiere", "heater"),
    ("facture", "invoice"),
    ("bill", "invoice"),
    ("kitten", "cat"),
    ("chat", "cat"),
];

fn fake_vec(text: &str) -> Vec<f32> {
    let mut v = vec![0f32; 64];
    for w in text.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 3) {
        let w = crate::names::fold(w);
        let w = SAME.iter().find(|(a, _)| *a == w).map(|(_, b)| b.to_string()).unwrap_or(w);
        let w = w.trim_end_matches('s');
        let h = blake3::hash(w.as_bytes());
        v[(h.as_bytes()[0] % 64) as usize] += 1.0;
    }
    normalise(v)
}

fn after<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let i = s.find(tag)?;
    Some(s[i + tag.len()..].lines().next().unwrap_or(""))
}

impl Backend for Fake {
    fn health(&self) -> Health {
        Health { ml: true, ask: self.gpu }
    }
    fn model(&self) -> String {
        "fake-1".into()
    }
    fn floors(&self) -> (f32, f32) {
        (0.30, 0.30)
    }
    fn near(&self) -> (f32, f32) {
        (0.99, 0.99)
    }
    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| fake_vec(t)).collect())
    }
    fn embed_query(&self, text: &str) -> Result<QueryVecs> {
        Ok(QueryVecs { doc: fake_vec(text), img: Some(fake_vec(text)) })
    }
    fn picture(&self, bytes: &[u8], embed: bool, ocr: bool) -> Result<Picture> {
        let s = String::from_utf8_lossy(bytes);
        Ok(Picture {
            vec: if embed { after(&s, "FAKEIMG:").map(fake_vec) } else { None },
            text: if ocr { after(&s, "OCR:").unwrap_or("").trim().to_string() } else { String::new() },
        })
    }
    fn generate(&self, _system: &str, prompt: &str, _max: u32) -> Result<String> {
        anyhow::ensure!(self.gpu, "no GPU");
        // the first passage's opening words, cited: enough to check what reached the model
        let first = prompt.split("[1]").nth(1).unwrap_or("").trim();
        let words: Vec<&str> = first.split_whitespace().take(12).collect();
        Ok(if words.is_empty() { "I couldn't find that in your files.".into() } else { format!("{} [1]", words.join(" ")) })
    }
}
