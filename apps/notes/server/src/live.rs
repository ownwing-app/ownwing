//! Open notes: one room per note being worked on, holding its Yjs document in memory, the people in
//! it, and a channel to them. Every change to a note goes through its room (a live update, the
//! phone's blocks, a version restored), so changes are applied one at a time, stored, and sent to
//! everyone else in the note (packages/contracts/notes § Live editing).
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::broadcast;
use yrs::Doc;

use crate::doc;
use crate::store::{Library, Role, now_ms};

/// Someone in a note.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Peer {
    pub id: String,
    pub sub: String,
    pub name: String,
    pub color: String,
}

/// A frame for the people in a room: `to` only that connection, else everyone but `from`.
#[derive(Clone, Debug)]
pub struct Frame {
    pub from: String,
    pub to: Option<String>,
    pub text: Arc<String>,
}

pub struct Room {
    pub note: String,
    pub doc: Mutex<Doc>,
    pub tx: broadcast::Sender<Frame>,
    pub peers: Mutex<Vec<Peer>>,
    pub touched: Mutex<Instant>,
    /// every note's changes, for the agents watching notes (`Rooms::watch`)
    bus: broadcast::Sender<String>,
}

/// The colours people get in a note, by the order they arrive (the editor's cursor colours).
const COLORS: [&str; 10] = ["#FF6152", "#FF9A3D", "#FFC83D", "#A3D43B", "#2DBE8D", "#17B8C4", "#36A9FF", "#9A7BFF", "#FF7FA8", "#8FA9CC"];

impl Room {
    fn new(note: &str, d: Doc, bus: broadcast::Sender<String>) -> Arc<Room> {
        Arc::new(Room { note: note.into(), doc: Mutex::new(d), tx: broadcast::channel(512).0, peers: Mutex::new(vec![]), touched: Mutex::new(Instant::now()), bus })
    }

    pub fn send(&self, from: &str, to: Option<&str>, v: Value) {
        let _ = self.tx.send(Frame { from: from.into(), to: to.map(str::to_string), text: Arc::new(v.to_string()) });
    }

    fn peers_frame(&self) -> Value {
        json!({"type": "peers", "peers": *self.peers.lock().unwrap()})
    }

    /// Changes the document with `f` (which answers the Yjs update it made), stores it in `lib`,
    /// and sends the update to everyone in the note but `from`. Answers the update.
    pub fn change(&self, lib: &Library, by: (&str, &str), from: &str, f: impl FnOnce(&Doc) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
        let d = self.doc.lock().unwrap();
        *self.touched.lock().unwrap() = Instant::now();
        let update = f(&d)?;
        if update.is_empty() {
            return Ok(update);
        }
        let state = doc::state(&d);
        let dg = doc::digest(&doc::blocks(&d));
        {
            let c = lib.db.lock().unwrap();
            lib.save(&c, &self.note, &state, &dg, by, VERSION_EVERY)?;
        }
        self.send(from, None, json!({"type": "update", "update": B64.encode(&update), "from": from}));
        let _ = self.bus.send(self.note.clone());
        Ok(update)
    }
}

impl Room {
    /// An agent at work in the note shows among the people ("Alice, through Claude Code") until
    /// [`Room::agent_leaves`]; there is no socket behind it.
    pub fn agent_arrives(&self, peer: Peer) {
        {
            let mut ps = self.peers.lock().unwrap();
            ps.retain(|p| p.id != peer.id);
            ps.push(peer);
        }
        self.send("", None, self.peers_frame());
    }

    pub fn agent_leaves(&self, id: &str) {
        leave(self, id);
    }
}

/// A version is kept at most every ten minutes of editing (and before every restore).
pub const VERSION_EVERY: i64 = 10 * 60 * 1000;

#[derive(Default)]
pub struct Rooms {
    rooms: Mutex<HashMap<String, Arc<Room>>>,
    bus: Bus,
}

/// The ids of the notes that changed, whoever changed them.
pub struct Bus(broadcast::Sender<String>);

impl Default for Bus {
    fn default() -> Self {
        Bus(broadcast::channel(1024).0)
    }
}

impl Rooms {
    /// The note's room, its document loaded from `lib` when nobody has it open.
    pub fn get(&self, lib: &Library, note: &str) -> Result<Arc<Room>> {
        if let Some(r) = self.rooms.lock().unwrap().get(note) {
            return Ok(r.clone());
        }
        let state = {
            let c = lib.db.lock().unwrap();
            lib.doc_state(&c, note)?.ok_or_else(|| anyhow::anyhow!("no note {note}"))?
        };
        let d = doc::load(&state)?;
        let mut m = self.rooms.lock().unwrap();
        Ok(m.entry(note.to_string()).or_insert_with(|| Room::new(note, d, self.bus.0.clone())).clone())
    }

    /// The ids of the notes as they change (a note's text, and its place or trash by `notify`).
    pub fn watch(&self) -> broadcast::Receiver<String> {
        self.bus.0.subscribe()
    }

    /// A note changed in a way its room doesn't see (moved, pinned, trashed, restored).
    pub fn notify(&self, note: &str) {
        let _ = self.bus.0.send(note.to_string());
    }

    /// The room, only if it is open.
    pub fn open(&self, note: &str) -> Option<Arc<Room>> {
        self.rooms.lock().unwrap().get(note).cloned()
    }

    /// A note deleted for good: its room goes.
    pub fn drop_note(&self, note: &str) {
        self.rooms.lock().unwrap().remove(note);
    }

    /// Rooms nobody is in and nothing changed for five minutes leave memory.
    pub fn sweep(&self) {
        self.rooms.lock().unwrap().retain(|_, r| !r.peers.lock().unwrap().is_empty() || r.touched.lock().unwrap().elapsed().as_secs() < 300);
    }
}

/// One person's WebSocket in a note, until it closes. `save` stores an update (on a blocking
/// thread; the room sends it on).
pub async fn serve(socket: WebSocket, room: Arc<Room>, peer: Peer, role: Role, save: Arc<dyn Fn(Vec<u8>) -> Result<Vec<u8>> + Send + Sync>) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = room.tx.subscribe();
    let me = peer.id.clone();
    {
        let mut ps = room.peers.lock().unwrap();
        let used: Vec<String> = ps.iter().map(|p| p.color.clone()).collect();
        let mut p = peer.clone();
        p.color = COLORS.iter().find(|c| !used.contains(&c.to_string())).unwrap_or(&COLORS[ps.len() % COLORS.len()]).to_string();
        ps.push(p);
    }
    let hello = {
        let d = room.doc.lock().unwrap();
        json!({"type": "hello", "doc": B64.encode(doc::state(&d)), "you": me, "role": role.name(), "peers": *room.peers.lock().unwrap()})
    };
    if sink.send(Message::Text(hello.to_string().into())).await.is_err() {
        leave(&room, &me);
        return;
    }
    room.send(&me, None, room.peers_frame());
    let out_me = me.clone();
    let writer = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(f) => {
                    let mine = match &f.to {
                        Some(to) => *to == out_me,
                        None => f.from != out_me || f.text.contains("\"type\":\"peers\""),
                    };
                    if mine && sink.send(Message::Text(f.text.as_str().into())).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    while let Some(Ok(msg)) = stream.next().await {
        let text = match msg {
            Message::Text(t) => t.to_string(),
            Message::Close(_) => break,
            _ => continue,
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        match v["type"].as_str() {
            Some("update") => {
                if !role.can_write() {
                    room.send("", Some(&me), json!({"type": "error", "error": crate::lang::t("notes.err.view_only", "You can only read this note.", &[])}));
                    continue;
                }
                let Some(bytes) = v["update"].as_str().and_then(|u| B64.decode(u).ok()) else { continue };
                let save = save.clone();
                match tokio::task::spawn_blocking(crate::lang::carry(move || save(bytes))).await {
                    Ok(Ok(_)) => {
                        let version = B64.encode(doc::version(&room.doc.lock().unwrap()));
                        room.send("", Some(&me), json!({"type": "saved", "at": now_ms(), "version": version}));
                    }
                    Ok(Err(e)) => {
                        tracing::warn!("live update to {}: {e:#}", room.note);
                        room.send("", Some(&me), json!({"type": "error", "error": crate::lang::t("notes.err.update_refused", "That change couldn't be saved.", &[])}));
                    }
                    Err(_) => break,
                }
            }
            Some("awareness") => {
                if let Some(u) = v["update"].as_str() {
                    room.send(&me, None, json!({"type": "awareness", "update": u, "from": me}));
                }
            }
            _ => {}
        }
    }
    writer.abort();
    leave(&room, &me);
}

fn leave(room: &Room, me: &str) {
    room.peers.lock().unwrap().retain(|p| p.id != me);
    *room.touched.lock().unwrap() = Instant::now();
    room.send(me, None, room.peers_frame());
}
