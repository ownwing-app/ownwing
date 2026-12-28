//! A note's content: a Yjs document (yrs) whose XML fragment `default` holds the ProseMirror tree
//! the web's TipTap editor binds to (y-prosemirror: an element per node, named like TipTap's nodes;
//! marks as text formatting attributes). The same content as plain [`Block`]s is what the phone
//! edits and what imports, exports, search and titles read.
//!
//! Every change the server makes itself (the phone's blocks, a version restored, an import) is
//! written as Yjs operations on the live document, by top-level item: whatever someone else changed
//! elsewhere stays (`apply_blocks`, the three-way merge of packages/contracts/notes § Merging).
use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use yrs::types::Attrs;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Any, Doc, GetString, Number, OffsetKind, Options, Out, ReadTxn, Snapshot, StateVector, Text, Transact, TransactionMut, Update, Xml, XmlElementPrelim, XmlElementRef, XmlFragment, XmlFragmentRef, XmlOut, XmlTextPrelim};

/// The fragment y-prosemirror (TipTap's Collaboration) binds to.
pub const FRAGMENT: &str = "default";
/// Where an attachment is served; an image node's `src` is this plus its id.
pub const ATTACHMENTS: &str = "/api/attachments/";

fn no(b: &bool) -> bool {
    !*b
}

/// A stretch of text with one formatting.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Run {
    pub text: String,
    #[serde(default, skip_serializing_if = "no")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub strike: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub code: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

impl Run {
    pub fn plain(t: &str) -> Run {
        Run { text: t.into(), ..Default::default() }
    }
    fn same_look(&self, o: &Run) -> bool {
        (self.bold, self.italic, self.underline, self.strike, self.code, &self.color, &self.link) == (o.bold, o.italic, o.underline, o.strike, o.code, &o.color, &o.link)
    }
}

/// One block of a note (packages/contracts/notes § Block): `type` says which fields it has.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Block {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indent: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<Vec<Run>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Vec<String>>>,
}

impl Block {
    pub fn of(kind: &str, runs: Vec<Run>) -> Block {
        let mut b = Block { kind: kind.into(), runs: Some(runs), ..Default::default() };
        if matches!(kind, "bullet" | "ordered" | "check") {
            b.indent = Some(0);
        }
        if kind == "check" {
            b.checked = Some(false);
        }
        b
    }
    pub fn paragraph(t: &str) -> Block {
        Block::of("paragraph", vec![Run::plain(t)])
    }
    pub fn heading(level: u8, t: &str) -> Block {
        Block { level: Some(level.clamp(1, 3)), ..Block::of("heading", vec![Run::plain(t)]) }
    }
    pub fn check(t: &str, checked: bool) -> Block {
        Block { checked: Some(checked), ..Block::of("check", vec![Run::plain(t)]) }
    }
    pub fn code(t: &str, language: &str) -> Block {
        Block { kind: "code".into(), text: Some(t.into()), language: Some(language.into()), ..Default::default() }
    }
    pub fn divider() -> Block {
        Block { kind: "divider".into(), ..Default::default() }
    }
    pub fn image(id: &str, name: &str) -> Block {
        Block { kind: "image".into(), attachment: Some(id.into()), name: Some(name.into()), ..Default::default() }
    }
    pub fn file(id: &str, name: &str, size: u64, mime: &str) -> Block {
        Block { kind: "file".into(), attachment: Some(id.into()), name: Some(name.into()), size: Some(size), mime: Some(mime.into()), ..Default::default() }
    }
    pub fn table(rows: Vec<Vec<String>>) -> Block {
        Block { kind: "table".into(), rows: Some(rows), ..Default::default() }
    }
    pub fn indent(&self) -> u32 {
        self.indent.unwrap_or(0)
    }
    fn is_list(&self) -> bool {
        matches!(self.kind.as_str(), "bullet" | "ordered" | "check")
    }
    /// The block's words as plain text.
    pub fn plain(&self) -> String {
        match self.kind.as_str() {
            "code" => self.text.clone().unwrap_or_default(),
            "image" | "file" => self.name.clone().unwrap_or_default(),
            "table" => self.rows.as_ref().map(|r| r.iter().map(|c| c.join("\t")).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
            _ => self.runs.as_ref().map(|r| r.iter().map(|x| x.text.as_str()).collect::<String>()).unwrap_or_default(),
        }
    }
}

// ---------- the document ----------

/// A new, empty document: offsets in UTF-16 code units, like Yjs in a browser.
pub fn new_doc() -> Doc {
    Doc::with_options(Options { offset_kind: OffsetKind::Utf16, ..Options::default() })
}

/// A document from its stored state (a v1 update); empty when there is none.
pub fn load(state: &[u8]) -> anyhow::Result<Doc> {
    let d = new_doc();
    if !state.is_empty() {
        let u = Update::decode_v1(state).map_err(|e| anyhow::anyhow!("a note's document doesn't decode: {e}"))?;
        d.transact_mut().apply_update(u).map_err(|e| anyhow::anyhow!("a note's document doesn't apply: {e}"))?;
    }
    Ok(d)
}

/// The whole document as one v1 update (what is stored, and what `hello` sends).
pub fn state(d: &Doc) -> Vec<u8> {
    d.transact().encode_state_as_update_v1(&StateVector::default())
}

/// The document's state vector, encoded (a note's `version`).
pub fn version(d: &Doc) -> Vec<u8> {
    d.transact().state_vector().encode_v1()
}

/// What the document has that it hadn't at `before`, as an update; empty when nothing. A deletion moves no clock, so the state vector alone
/// doesn't show it: the snapshot holds what is deleted too.
fn added(t: &impl ReadTxn, before: &Snapshot) -> Vec<u8> {
    if t.snapshot() == *before { vec![] } else { t.encode_state_as_update_v1(&before.state_map) }
}

/// Applies a client's v1 update. Answers what the update added (empty when nothing was new).
pub fn apply_update(d: &Doc, update: &[u8]) -> anyhow::Result<Vec<u8>> {
    let u = Update::decode_v1(update).map_err(|e| anyhow::anyhow!("not a Yjs update: {e}"))?;
    let before = d.transact().snapshot();
    {
        let mut t = d.transact_mut();
        t.apply_update(u).map_err(|e| anyhow::anyhow!("the update doesn't apply: {e}"))?;
    }
    let t = d.transact();
    Ok(added(&t, &before))
}

fn fragment(d: &Doc) -> XmlFragmentRef {
    d.get_or_insert_xml_fragment(FRAGMENT)
}

// ---------- reading: Yjs → blocks ----------

/// The note as blocks.
pub fn blocks(d: &Doc) -> Vec<Block> {
    groups_of(d).into_iter().flatten().collect()
}

/// The note as blocks, one group per top-level item (a paragraph, a whole list, a table…).
pub fn groups_of(d: &Doc) -> Vec<Vec<Block>> {
    let f = fragment(d);
    let t = d.transact();
    f.children(&t)
        .map(|c| {
            let mut out = vec![];
            read_node(&t, &c, 0, &mut out);
            out
        })
        .collect()
}

fn attr_str<T: ReadTxn>(t: &T, el: &XmlElementRef, k: &str) -> Option<String> {
    match el.get_attribute(t, k)? {
        Out::Any(Any::String(s)) => Some(s.to_string()),
        Out::Any(Any::Number(Number::Int(n))) => Some(n.to_string()),
        Out::Any(Any::Number(Number::Float(n))) => Some(n.to_string()),
        _ => None,
    }
}

fn attr_num<T: ReadTxn>(t: &T, el: &XmlElementRef, k: &str) -> Option<f64> {
    match el.get_attribute(t, k)? {
        Out::Any(Any::Number(Number::Int(n))) => Some(n as f64),
        Out::Any(Any::Number(Number::Float(n))) => Some(n),
        Out::Any(Any::String(s)) => s.parse().ok(),
        _ => None,
    }
}

fn attr_bool<T: ReadTxn>(t: &T, el: &XmlElementRef, k: &str) -> bool {
    matches!(el.get_attribute(t, k), Some(Out::Any(Any::Bool(true)))) || attr_str(t, el, k).as_deref() == Some("true")
}

fn read_node<T: ReadTxn>(t: &T, node: &XmlOut, indent: u32, out: &mut Vec<Block>) {
    match node {
        XmlOut::Text(_) => out.push(Block::of("paragraph", runs_of_nodes(t, std::slice::from_ref(node)))),
        XmlOut::Fragment(f) => {
            for c in f.children(t) {
                read_node(t, &c, indent, out);
            }
        }
        XmlOut::Element(el) => {
            let kids: Vec<XmlOut> = el.children(t).collect();
            match el.tag().as_ref() {
                "paragraph" => out.push(Block::of("paragraph", runs_of_nodes(t, &kids))),
                "heading" => {
                    let level = attr_num(t, el, "level").unwrap_or(1.0).clamp(1.0, 3.0) as u8;
                    out.push(Block { level: Some(level), ..Block::of("heading", runs_of_nodes(t, &kids)) });
                }
                "blockquote" => {
                    for k in &kids {
                        match k {
                            XmlOut::Element(p) if p.tag().as_ref() == "paragraph" || p.tag().as_ref() == "heading" => {
                                out.push(Block::of("quote", runs_of_nodes(t, &p.children(t).collect::<Vec<_>>())))
                            }
                            other => read_node(t, other, indent, out),
                        }
                    }
                }
                "codeBlock" => {
                    let text = kids.iter().map(|k| plain_of(t, k)).collect::<String>();
                    out.push(Block::code(&text, &attr_str(t, el, "language").unwrap_or_default()));
                }
                "horizontalRule" => out.push(Block::divider()),
                "bulletList" | "orderedList" | "taskList" => {
                    let kind = match el.tag().as_ref() {
                        "bulletList" => "bullet",
                        "orderedList" => "ordered",
                        _ => "check",
                    };
                    for item in &kids {
                        let XmlOut::Element(li) = item else { continue };
                        let checked = attr_bool(t, li, "checked");
                        let mut first = true;
                        for c in li.children(t) {
                            match &c {
                                XmlOut::Element(p) if first && (p.tag().as_ref() == "paragraph" || p.tag().as_ref() == "heading") => {
                                    let mut b = Block::of(kind, runs_of_nodes(t, &p.children(t).collect::<Vec<_>>()));
                                    b.indent = Some(indent);
                                    if kind == "check" {
                                        b.checked = Some(checked);
                                    }
                                    out.push(b);
                                    first = false;
                                }
                                XmlOut::Element(sub) if matches!(sub.tag().as_ref(), "bulletList" | "orderedList" | "taskList") => read_node(t, &c, indent + 1, out),
                                other => read_node(t, other, indent, out),
                            }
                        }
                        if first {
                            let mut b = Block::of(kind, vec![]);
                            b.indent = Some(indent);
                            if kind == "check" {
                                b.checked = Some(checked);
                            }
                            out.push(b);
                        }
                    }
                }
                "table" => {
                    let mut rows = vec![];
                    for r in &kids {
                        let XmlOut::Element(row) = r else { continue };
                        rows.push(row.children(t).map(|cell| plain_of(t, &cell).trim_end_matches('\n').to_string()).collect::<Vec<_>>());
                    }
                    out.push(Block::table(rows));
                }
                "image" => {
                    let src = attr_str(t, el, "src").unwrap_or_default();
                    let id = src.strip_prefix(ATTACHMENTS).unwrap_or(&src).to_string();
                    out.push(Block::image(&id, &attr_str(t, el, "alt").unwrap_or_default()));
                }
                "fileAttachment" => out.push(Block::file(
                    &attr_str(t, el, "id").unwrap_or_default(),
                    &attr_str(t, el, "name").unwrap_or_default(),
                    attr_num(t, el, "size").unwrap_or(0.0) as u64,
                    &attr_str(t, el, "mime").unwrap_or_default(),
                )),
                "hardBreak" => out.push(Block::paragraph("")),
                _ => {
                    for k in &kids {
                        read_node(t, k, indent, out);
                    }
                }
            }
        }
    }
}

/// The text of a node and everything inside it, blocks on their own lines.
fn plain_of<T: ReadTxn>(t: &T, node: &XmlOut) -> String {
    match node {
        XmlOut::Text(x) => x.get_string(t),
        XmlOut::Fragment(f) => f.children(t).map(|c| plain_of(t, &c)).collect(),
        XmlOut::Element(el) => {
            if el.tag().as_ref() == "hardBreak" {
                return "\n".into();
            }
            let inner: String = el.children(t).map(|c| plain_of(t, &c)).collect();
            if matches!(el.tag().as_ref(), "paragraph" | "heading") { format!("{inner}\n") } else { inner }
        }
    }
}

/// A mark's attribute name without y-prosemirror's `--<hash>` (overlapping marks).
fn mark_name(k: &str) -> &str {
    k.split("--").next().unwrap_or(k)
}

fn map_get(v: &Any, k: &str) -> Option<String> {
    match v {
        Any::Map(m) => match m.get(k) {
            Some(Any::String(s)) if !s.is_empty() => Some(s.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn runs_of_nodes<T: ReadTxn>(t: &T, nodes: &[XmlOut]) -> Vec<Run> {
    let mut runs: Vec<Run> = vec![];
    let mut push = |r: Run| {
        if r.text.is_empty() {
            return;
        }
        match runs.last_mut() {
            Some(last) if last.same_look(&r) => last.text.push_str(&r.text),
            _ => runs.push(r),
        }
    };
    for n in nodes {
        match n {
            XmlOut::Text(x) => {
                for d in x.diff(t, yrs::types::text::YChange::identity) {
                    let Out::Any(Any::String(s)) = &d.insert else { continue };
                    let mut r = Run::plain(s);
                    if let Some(attrs) = &d.attributes {
                        for (k, v) in attrs.iter() {
                            if matches!(v, Any::Null) {
                                continue;
                            }
                            match mark_name(k) {
                                "bold" => r.bold = true,
                                "italic" => r.italic = true,
                                "underline" => r.underline = true,
                                "strike" => r.strike = true,
                                "code" => r.code = true,
                                "textStyle" => r.color = map_get(v, "color"),
                                "link" => r.link = map_get(v, "href"),
                                _ => {}
                            }
                        }
                    }
                    push(r);
                }
            }
            XmlOut::Element(el) if el.tag().as_ref() == "hardBreak" => push(Run::plain("\n")),
            XmlOut::Element(el) => {
                for r in runs_of_nodes(t, &el.children(t).collect::<Vec<_>>()) {
                    push(r);
                }
            }
            XmlOut::Fragment(_) => {}
        }
    }
    runs
}

// ---------- writing: blocks → Yjs ----------

/// Blocks in top-level groups, as the editor nests them: consecutive list items of one kind (and
/// the deeper items under them) make one list; consecutive quotes one quote; anything else alone.
pub fn groups(blocks: &[Block]) -> Vec<Vec<Block>> {
    let mut out: Vec<Vec<Block>> = vec![];
    for b in blocks {
        let joins = match out.last().and_then(|g| g.first()) {
            Some(first) if first.is_list() && b.is_list() => b.indent() > 0 || first.kind == b.kind,
            Some(first) if first.kind == "quote" => b.kind == "quote",
            _ => false,
        };
        if joins {
            out.last_mut().unwrap().push(b.clone());
        } else {
            out.push(vec![b.clone()]);
        }
    }
    out
}

fn el(txn: &mut TransactionMut, parent: &impl XmlFragment, index: u32, tag: &str) -> XmlElementRef {
    parent.insert(txn, index, XmlElementPrelim::empty(tag))
}

fn set(txn: &mut TransactionMut, e: &XmlElementRef, k: &str, v: Any) {
    e.insert_attribute(txn, k, v);
}

fn num(n: f64) -> Any {
    if n.fract() == 0.0 && n.abs() < 9e15 { Any::Number(Number::Int(n as i64)) } else { Any::Number(Number::Float(n)) }
}

fn attrs_of(r: &Run) -> Attrs {
    let mut a: Attrs = HashMap::new();
    let empty = || Any::Map(Arc::new(HashMap::new()));
    for (on, k) in [(r.bold, "bold"), (r.italic, "italic"), (r.underline, "underline"), (r.strike, "strike"), (r.code, "code")] {
        if on {
            a.insert(Arc::from(k), empty());
        }
    }
    if let Some(c) = &r.color {
        a.insert(Arc::from("textStyle"), Any::Map(Arc::new(HashMap::from([("color".to_string(), Any::from(c.as_str()))]))));
    }
    if let Some(h) = &r.link {
        a.insert(Arc::from("link"), Any::Map(Arc::new(HashMap::from([("href".to_string(), Any::from(h.as_str()))]))));
    }
    a
}

/// Runs into an element (a paragraph, a heading): text with its formatting, `\n` as hard breaks.
fn write_runs(txn: &mut TransactionMut, parent: &XmlElementRef, runs: &[Run]) {
    let mut text = parent.push_back(txn, XmlTextPrelim::new(""));
    let mut pos: u32 = 0;
    for r in runs {
        let mut first = true;
        for part in r.text.split('\n') {
            if !first {
                parent.push_back(txn, XmlElementPrelim::empty("hardBreak"));
                text = parent.push_back(txn, XmlTextPrelim::new(""));
                pos = 0;
            }
            first = false;
            if !part.is_empty() {
                text.insert_with_attributes(txn, pos, part, attrs_of(r));
                pos += part.encode_utf16().count() as u32;
            }
        }
    }
}

fn paragraph(txn: &mut TransactionMut, parent: &impl XmlFragment, index: u32, tag: &str, runs: &[Run]) -> XmlElementRef {
    let p = el(txn, parent, index, tag);
    write_runs(txn, &p, runs);
    p
}

fn runs(b: &Block) -> &[Run] {
    b.runs.as_deref().unwrap_or(&[])
}

/// One group (`groups`) as one top-level element at `index`.
fn write_group(txn: &mut TransactionMut, f: &impl XmlFragment, index: u32, g: &[Block]) {
    let Some(b) = g.first() else { return };
    match b.kind.as_str() {
        "bullet" | "ordered" | "check" => write_list(txn, f, index, g, b.indent()),
        "quote" => {
            let q = el(txn, f, index, "blockquote");
            for (i, x) in g.iter().enumerate() {
                paragraph(txn, &q, i as u32, "paragraph", runs(x));
            }
        }
        "heading" => {
            let h = paragraph(txn, f, index, "heading", runs(b));
            set(txn, &h, "level", num(b.level.unwrap_or(1).clamp(1, 3) as f64));
        }
        "code" => {
            let c = el(txn, f, index, "codeBlock");
            if let Some(l) = b.language.as_deref().filter(|l| !l.is_empty()) {
                set(txn, &c, "language", Any::from(l));
            }
            let x = c.push_back(txn, XmlTextPrelim::new(""));
            let code = b.text.clone().unwrap_or_default();
            if !code.is_empty() {
                x.insert(txn, 0, &code);
            }
        }
        "divider" => {
            el(txn, f, index, "horizontalRule");
        }
        "image" => {
            let i = el(txn, f, index, "image");
            set(txn, &i, "src", Any::from(format!("{ATTACHMENTS}{}", b.attachment.clone().unwrap_or_default())));
            set(txn, &i, "alt", Any::from(b.name.clone().unwrap_or_default()));
        }
        "file" => {
            let a = el(txn, f, index, "fileAttachment");
            set(txn, &a, "id", Any::from(b.attachment.clone().unwrap_or_default()));
            set(txn, &a, "name", Any::from(b.name.clone().unwrap_or_default()));
            set(txn, &a, "size", num(b.size.unwrap_or(0) as f64));
            set(txn, &a, "mime", Any::from(b.mime.clone().unwrap_or_default()));
        }
        "table" => {
            let tb = el(txn, f, index, "table");
            for (ri, row) in b.rows.clone().unwrap_or_default().iter().enumerate() {
                let tr = el(txn, &tb, ri as u32, "tableRow");
                for (ci, cell) in row.iter().enumerate() {
                    let td = el(txn, &tr, ci as u32, if ri == 0 { "tableHeader" } else { "tableCell" });
                    paragraph(txn, &td, 0, "paragraph", &[Run::plain(cell)]);
                }
            }
        }
        _ => {
            paragraph(txn, f, index, "paragraph", runs(b));
        }
    }
}

fn list_tags(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "ordered" => ("orderedList", "listItem"),
        "check" => ("taskList", "taskItem"),
        _ => ("bulletList", "listItem"),
    }
}

/// A list at `index` of `parent`, its items at `depth`, deeper items nested in the item above them.
fn write_list(txn: &mut TransactionMut, parent: &impl XmlFragment, index: u32, items: &[Block], depth: u32) {
    let (list_tag, item_tag) = list_tags(&items[0].kind);
    let list = el(txn, parent, index, list_tag);
    let mut i = 0;
    let mut n = 0u32;
    while i < items.len() {
        let b = &items[i];
        let li = el(txn, &list, n, item_tag);
        n += 1;
        if item_tag == "taskItem" {
            set(txn, &li, "checked", Any::Bool(b.checked.unwrap_or(false)));
        }
        paragraph(txn, &li, 0, "paragraph", runs(b));
        i += 1;
        let start = i;
        while i < items.len() && items[i].indent() > depth {
            i += 1;
        }
        let sub = &items[start..i];
        let (mut j, mut k) = (0, 1u32);
        while j < sub.len() {
            let s = j;
            j += 1;
            while j < sub.len() && (sub[j].indent() > depth + 1 || sub[j].kind == sub[s].kind) {
                j += 1;
            }
            write_list(txn, &li, k, &sub[s..j], depth + 1);
            k += 1;
        }
    }
}

/// The longest common subsequence of two key lists: the matched (a, b) index pairs, in order.
fn lcs(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if l[i + 1][j] >= l[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

fn keys(gs: &[Vec<Block>]) -> Vec<String> {
    gs.iter().map(|g| serde_json::to_string(g).unwrap_or_default()).collect()
}

/// Writes `mine` into the document as Yjs operations, a three-way merge by top-level item: the
/// changes from `base` (what the writer started from; `None` = the document as it is now) to
/// `mine` are applied where those items are in the document now. Items others changed meanwhile
/// stay; an item both changed takes `mine`. Answers the update the change made (for live peers).
pub fn apply_blocks(d: &Doc, base: Option<&[Block]>, mine: &[Block]) -> Vec<u8> {
    let cur = groups_of(d);
    let base = match base {
        Some(b) => groups(b),
        None => cur.clone(),
    };
    let mine = groups(mine);
    let (kc, kb, km) = (keys(&cur), keys(&base), keys(&mine));
    let b2m = lcs(&kb, &km);
    let b2c = lcs(&kb, &kc);
    let base_kept: Vec<bool> = (0..kb.len()).map(|i| b2m.iter().any(|(b, _)| *b == i)).collect();
    let base_in_cur: HashMap<usize, usize> = b2c.into_iter().collect();
    // a current item goes when the writer removed (or changed) the item it was in their base
    let mut keep = vec![true; kc.len()];
    for (b, c) in &base_in_cur {
        if !base_kept[*b] {
            keep[*c] = false;
        }
    }
    // the writer's new items go where the base items they stand between are now: after the last
    // of the base items in that gap still in the document (the ones they replace), else after the
    // nearest earlier base item still there
    let base_of_mine: HashMap<usize, usize> = b2m.iter().map(|(b, m)| (*m, *b)).collect();
    let mut after: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    for m in 0..km.len() {
        if base_of_mine.contains_key(&m) {
            continue;
        }
        let prev = (0..m).rev().find_map(|x| base_of_mine.get(&x).copied());
        let next = (m + 1..km.len()).find_map(|x| base_of_mine.get(&x).copied()).unwrap_or(kb.len());
        let from = prev.map_or(0, |p| p + 1);
        let in_gap = (from..next).filter_map(|b| base_in_cur.get(&b).copied()).max();
        let anchor = in_gap.or_else(|| prev.and_then(|p| (0..=p).rev().find_map(|b| base_in_cur.get(&b).copied())));
        after.entry(anchor).or_default().push(m);
    }
    let f = fragment(d);
    let before = d.transact().snapshot();
    {
        let mut txn = d.transact_mut();
        for c in (0..kc.len()).rev() {
            if !keep[c] {
                f.remove(&mut txn, c as u32);
            }
        }
        let mut pos = 0u32;
        for m in after.get(&None).into_iter().flatten() {
            write_group(&mut txn, &f, pos, &mine[*m]);
            pos += 1;
        }
        for c in 0..kc.len() {
            if keep[c] {
                pos += 1;
            }
            for m in after.get(&Some(c)).into_iter().flatten() {
                write_group(&mut txn, &f, pos, &mine[*m]);
                pos += 1;
            }
        }
    }
    let t = d.transact();
    added(&t, &before)
}

/// A new document holding `blocks`.
pub fn from_blocks(blocks: &[Block]) -> Doc {
    let d = new_doc();
    apply_blocks(&d, Some(&[]), blocks);
    d
}

// ---------- what the list and search read ----------

/// What a note's list row and search need, worked out from its blocks.
#[derive(Debug, Default, PartialEq)]
pub struct Digest {
    pub title: String,
    pub snippet: String,
    pub body: String,
    pub tags: Vec<String>,
    pub words: i64,
    /// the first image's attachment id
    pub thumb: Option<String>,
    pub attachments: Vec<String>,
}

pub fn digest(blocks: &[Block]) -> Digest {
    let lines: Vec<String> = blocks.iter().map(Block::plain).collect();
    let body = lines.join("\n");
    let mut nonempty = body.lines().map(str::trim).filter(|l| !l.is_empty());
    let cut = |s: &str, n: usize| -> String {
        let mut o: String = s.chars().take(n).collect();
        if s.chars().count() > n {
            o.push('…');
        }
        o
    };
    let title = nonempty.next().map(|l| cut(l, 120)).unwrap_or_default();
    let snippet = cut(&nonempty.collect::<Vec<_>>().join(" "), 160);
    Digest {
        tags: tags(&body),
        words: body.split_whitespace().count() as i64,
        thumb: blocks.iter().find(|b| b.kind == "image").and_then(|b| b.attachment.clone()),
        attachments: blocks.iter().filter_map(|b| b.attachment.clone()).collect(),
        title,
        snippet,
        body,
    }
}

/// The `#words` in a text: after a space or the start, letters, digits, `_` and `-`; lowercase.
pub fn tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '#' && (i == 0 || cs[i - 1].is_whitespace() || "([".contains(cs[i - 1])) {
            let mut j = i + 1;
            while j < cs.len() && (cs[j].is_alphanumeric() || cs[j] == '_' || cs[j] == '-') {
                j += 1;
            }
            let tag: String = cs[i + 1..j].iter().collect::<String>().trim_end_matches('-').to_lowercase();
            if !tag.is_empty() && tag.chars().any(|c| !c.is_ascii_digit()) && tag.chars().count() <= 64 && !out.contains(&tag) {
                out.push(tag);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out.sort();
    out
}
