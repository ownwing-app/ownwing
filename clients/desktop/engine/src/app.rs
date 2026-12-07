//! What both apps hold: the configuration, the account, a sign-in under way and the engine once
//! signed in (Files' address found in OwnWing's launcher, then kept).
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::auth::{self, Account, SecretStore, SignIn};
use crate::db::Db;
use crate::engine::Engine;
use crate::files::Files;
use crate::http::Transport;
use crate::{Error, Result};

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// OwnWing's address, `https://ownwing.<domain>`
    pub id_url: String,
    /// the state database (the app's own support folder)
    pub db_path: PathBuf,
    /// how OwnWing lists this computer, and the name in conflicting copies
    pub device_name: String,
    /// `windows` (how OwnWing lists the device)
    pub device_kind: String,
    /// the conflicting copy's name in the person's language: `{name}` and `{device}`
    #[serde(default = "default_template")]
    pub conflict_template: String,
    /// Files' address; None: from OwnWing's launcher
    #[serde(default)]
    pub files_url: Option<String>,
    /// Files' client id at OwnWing
    #[serde(default = "default_audience")]
    pub files_audience: String,
}

fn default_template() -> String {
    "{name} ({device})".into()
}

fn default_audience() -> String {
    "files".into()
}

pub struct Client {
    pub cfg: Config,
    http: Arc<dyn Transport>,
    pub account: Arc<Account>,
    pending: Mutex<Option<SignIn>>,
    engine: Mutex<Option<Arc<Engine>>>,
}

impl Client {
    pub fn new(cfg: Config, http: Arc<dyn Transport>, store: Arc<dyn SecretStore>) -> Self {
        let mut lock = cfg.db_path.clone().into_os_string();
        lock.push(".lock");
        let account = Arc::new(Account::new(&cfg.id_url, http.clone(), store).with_lock(lock.into()));
        Client { cfg, http, account, pending: Mutex::new(None), engine: Mutex::new(None) }
    }

    /// Starts a sign-in; the address to open in the system browser.
    pub fn begin(&self, redirect_uri: &str) -> String {
        let s = auth::begin(&self.cfg.id_url, redirect_uri);
        let url = s.url.clone();
        *self.pending.lock().unwrap() = Some(s);
        url
    }

    /// The browser came back: the tokens, then the engine.
    pub fn finish(&self, callback: &str) -> Result<Arc<Engine>> {
        let s = self.pending.lock().unwrap().take().ok_or_else(|| Error::SignIn("no sign-in under way".into()))?;
        self.account.finish(&s, callback, &self.cfg.device_name, &self.cfg.device_kind)?;
        self.engine()
    }

    pub fn signed_in(&self) -> bool {
        self.account.signed_in()
    }

    /// The engine (made once signed in). `SignedOut` before.
    pub fn engine(&self) -> Result<Arc<Engine>> {
        let mut g = self.engine.lock().unwrap();
        if let Some(e) = g.as_ref() {
            return Ok(e.clone());
        }
        if !self.account.signed_in() {
            return Err(Error::SignedOut);
        }
        if let Some(dir) = self.cfg.db_path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let db = Db::open(&self.cfg.db_path)?;
        let url = match db.get("files_url")?.or_else(|| self.cfg.files_url.clone()) {
            Some(u) => u,
            None => {
                let apps = self.account.apps()?;
                let files = apps.into_iter().find(|a| a.id == self.cfg.files_audience).ok_or_else(|| Error::Http { status: 403, message: "Files isn't one of your apps".into() })?;
                db.set("files_url", &files.url)?;
                files.url
            }
        };
        let files = Files::new(&url, &self.cfg.files_audience, self.account.clone(), self.http.clone(), &self.cfg.device_name);
        let e = Arc::new(Engine::new(files, db, &self.cfg.device_name, &self.cfg.conflict_template));
        *g = Some(e.clone());
        Ok(e)
    }

    /// Signs this computer out and forgets the local state (the app removes its sync root).
    pub fn sign_out(&self) -> Result<()> {
        self.account.sign_out()?;
        *self.engine.lock().unwrap() = None;
        for suffix in ["", "-wal", "-shm"] {
            let mut p = self.cfg.db_path.clone().into_os_string();
            p.push(suffix);
            let _ = std::fs::remove_file(p);
        }
        Ok(())
    }
}
