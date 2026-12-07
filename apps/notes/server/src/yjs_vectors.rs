//! `packages/contracts/notes/yjs-vectors.json`: documents and typing as yrs writes them, for the phones'
//! own Yjs (the Kotlin one in `clients/android/.../notes/yjs`, tested against this file on the JVM).
//! The test fails when the file is out of date: `OWNWING_WRITE_VECTORS=1 cargo test yjs_vectors`
//! rewrites it (in Docker: delete the file, the test writes a missing one).
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};
use yrs::updates::decoder::Decode;
use yrs::{Doc, OffsetKind, Options, ReadTxn, Text, Transact, Update, XmlFragment, XmlOut};

use crate::doc::{self, Block, Run};

/// The client id the phones use when they replay a typing vector.
const CLIENT: u64 = 4242;

fn run(t: &str) -> Run {
    Run::plain(t)
}

fn bold(t: &str) -> Run {
    Run { bold: true, ..Run::plain(t) }
}

fn item(kind: &str, indent: u32, t: &str) -> Block {
    Block { indent: Some(indent), ..Block::of(kind, vec![run(t)]) }
}

fn documents() -> Vec<(&'static str, Vec<Block>)> {
    vec![
        ("an empty note", vec![]),
        ("paragraphs, a heading and an empty line", vec![Block::heading(1, "Groceries"), Block::paragraph("Milk and eggs"), Block::paragraph(""), Block::paragraph("Emoji 😀 and accents é")]),
        (
            "marks, a colour and a link",
            vec![Block::of(
                "paragraph",
                vec![run("plain "), bold("bold"), run(" "), Run { italic: true, ..Run::plain("slanted") }, run(" "), Run { color: Some("#E5484D".into()), ..Run::plain("red") }, run(" "), Run { link: Some("https://example.com/a".into()), ..Run::plain("a link") }],
            )],
        ),
        ("lists, a checklist and a quote", vec![item("bullet", 0, "one"), item("bullet", 1, "nested"), item("bullet", 0, "two"), Block { checked: Some(true), ..item("check", 0, "done") }, Block::of("quote", vec![run("wise words")])]),
        ("code, a divider, a table, a picture and a file", vec![Block::code("let a = 1;\nlet b = 2;", "rust"), Block::divider(), Block::table(vec![vec!["a".into(), "b".into()], vec!["1".into(), "2".into()]]), Block::image("a_pic1", "Photo"), Block::file("a_doc1", "Notes.pdf", 1234, "application/pdf")]),
    ]
}

/// A document from blocks, written by a fixed client so the file doesn't change between runs.
fn from_blocks(blocks: &[Block]) -> Doc {
    let d = Doc::with_options(Options { client_id: yrs::block::ClientID::new(1_000_001), offset_kind: OffsetKind::Utf16, ..Options::default() });
    doc::apply_blocks(&d, Some(&[]), blocks);
    d
}

fn client_doc(state: &[u8]) -> Doc {
    let d = Doc::with_options(Options { client_id: yrs::block::ClientID::new(CLIENT), offset_kind: OffsetKind::Utf16, ..Options::default() });
    d.transact_mut().apply_update(Update::decode_v1(state).unwrap()).unwrap();
    d
}

/// The text node at `path` (child indexes from the fragment: a paragraph's 0 is its text).
fn text_at(d: &Doc, path: &[u32]) -> yrs::XmlTextRef {
    let f = d.get_or_insert_xml_fragment("default");
    let t = d.transact();
    let mut node = f.get(&t, path[0]).unwrap();
    for i in &path[1..] {
        node = match &node {
            XmlOut::Element(e) => e.get(&t, *i).unwrap(),
            _ => panic!("path through a text"),
        };
    }
    match node {
        XmlOut::Text(x) => x,
        _ => panic!("not a text"),
    }
}

fn typing() -> Vec<Value> {
    let bold_doc = vec![Block::of("paragraph", vec![run("plain "), bold("bold"), run(" tail")])];
    let cases: Vec<(&str, Vec<Block>, usize, Vec<u32>, Value)> = vec![
        ("typing in the middle of plain text", vec![Block::paragraph("Hello world")], 0, vec![0, 0], json!({"insert": {"at": 5, "text": "XY"}})),
        ("typing at the end", vec![Block::paragraph("Hello")], 0, vec![0, 0], json!({"insert": {"at": 5, "text": "!"}})),
        ("typing at the start of plain text", vec![Block::paragraph("world")], 0, vec![0, 0], json!({"insert": {"at": 0, "text": "Hello "}})),
        ("deleting a word", vec![Block::paragraph("Hello world")], 0, vec![0, 0], json!({"delete": {"at": 6, "len": 3}})),
        ("typing inside bold text", bold_doc.clone(), 0, vec![0, 0], json!({"insert": {"at": 8, "text": "X"}})),
        ("typing in a heading after an emoji", vec![Block::heading(2, "Hi 😀")], 0, vec![0, 0], json!({"insert": {"at": 5, "text": "!"}})),
        ("typing in a list item", vec![item("bullet", 0, "one"), item("bullet", 0, "two")], 1, vec![0, 1, 0, 0], json!({"insert": {"at": 3, "text": "!"}})),
    ];
    cases
        .into_iter()
        .map(|(name, blocks, block, path, op)| {
            let state = doc::state(&from_blocks(&blocks));
            let d = client_doc(&state);
            let x = text_at(&d, &path);
            let before = d.transact().state_vector();
            {
                let mut t = d.transact_mut();
                if let Some(i) = op.get("insert") {
                    x.insert(&mut t, i["at"].as_u64().unwrap() as u32, i["text"].as_str().unwrap());
                } else {
                    let r = &op["delete"];
                    x.remove_range(&mut t, r["at"].as_u64().unwrap() as u32, r["len"].as_u64().unwrap() as u32);
                }
            }
            let update = d.transact().encode_state_as_update_v1(&before);
            json!({"name": name, "state": B64.encode(&state), "block": block, "client": CLIENT, "op": op, "update": B64.encode(&update), "blocksBefore": blocks, "blocksAfter": doc::blocks(&d)})
        })
        .collect()
}

fn vectors() -> Value {
    let docs: Vec<Value> = documents()
        .into_iter()
        .map(|(name, blocks)| {
            let d = from_blocks(&blocks);
            json!({"name": name, "state": B64.encode(doc::state(&d)), "blocks": doc::blocks(&d)})
        })
        .collect();
    json!({
        "about": "Yjs v1 documents and typing as the Rust server (yrs) writes them. `state`: base64 of a whole document; `blocks`: what Notes reads from it. `typing`: replay `op` (chosen so the phone, which finds an edit by comparing texts, finds the same one) on `state` as client `client` in block `block`: the update must be exactly `update`, and the blocks `blocksAfter`. Regenerate: delete this file, then tools/scripts/agent/cargo.sh apps/notes/server test yjs_vectors",
        "documents": docs,
        "typing": typing(),
    })
}

#[test]
fn yjs_vectors_are_current() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/contracts/notes/yjs-vectors.json");
    let want = serde_json::to_string_pretty(&vectors()).unwrap() + "\n";
    if std::env::var("OWNWING_WRITE_VECTORS").is_ok() || !std::path::Path::new(path).exists() {
        std::fs::write(path, &want).unwrap();
    }
    let have = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(have, want, "packages/contracts/notes/yjs-vectors.json is out of date: OWNWING_WRITE_VECTORS=1 cargo test yjs_vectors");
}
