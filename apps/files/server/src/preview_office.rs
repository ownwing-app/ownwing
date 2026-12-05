//! Light Office previews (P3, tools/agent/design/workspace.md § 7): `.docx`, `.xlsx`, `.pptx`, `.odt`,
//! `.ods` and `.odp` are zip archives of XML, read here in Rust into a simple JSON preview the web
//! and the iPhone draw natively (paragraphs with headings, lists, bold and italic; tables; sheets as
//! grids of their first rows; slides with their text and pictures). No office suite, no PDF
//! conversion, no scripts: only text and the archive's own pictures ever leave it. The same reader
//! gives the search index its words (`textindex.rs`).
//!
//! People's files are untrusted: every XML part is read with a size cap (a zip bomb stops there),
//! the tree has a depth cap, and a sheet's repeated rows and columns are clipped.
use std::io::Read;

use anyhow::{Result, bail};
use quick_xml::events::Event;
use serde::Serialize;

/// The biggest XML part read from an archive (uncompressed).
const MAX_PART: u64 = 48 << 20;
/// The biggest Office file previewed or indexed.
pub const MAX_FILE: i64 = 64 << 20;
const MAX_DEPTH: usize = 256;

/// The Office kinds Files reads, by extension.
pub fn format_of(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    Some(match ext.as_str() {
        "docx" => "docx",
        "xlsx" => "xlsx",
        "pptx" => "pptx",
        "odt" => "odt",
        "ods" => "ods",
        "odp" => "odp",
        _ => return None,
    })
}

/// How much to read: a preview shows the first rows and slides; the index reads further.
#[derive(Clone, Copy)]
pub struct Limits {
    pub rows: usize,
    pub cols: usize,
    pub slides: usize,
    pub blocks: usize,
}

impl Limits {
    pub const PREVIEW: Limits = Limits { rows: 200, cols: 40, slides: 200, blocks: 4000 };
    pub const INDEX: Limits = Limits { rows: 5000, cols: 60, slides: 1000, blocks: 50_000 };
}

// ---------- the preview (packages/contracts/files/preview-*.json) ----------

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Block {
    /// a title or heading, level 1 (the biggest) to 6
    Heading { level: u8, runs: Vec<Run> },
    Paragraph { runs: Vec<Run> },
    /// one item of a list; `level` 0 is the outermost
    Item { ordered: bool, level: u8, runs: Vec<Run> },
    /// rows of cells, each cell its text
    Table { rows: Vec<Vec<String>> },
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    /// the first rows, each as wide as the widest (empty cells "")
    pub rows: Vec<Vec<String>>,
    /// how many rows the sheet has with something in them (more than `rows` when clipped)
    #[serde(rename = "totalRows")]
    pub total_rows: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Slide {
    pub n: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub blocks: Vec<Block>,
    /// the slide's pictures: names inside the archive, fetched at
    /// `/api/nodes/{id}/preview/media?name=` (the server adds `url`)
    pub images: Vec<Picture>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Preview {
    /// doc | sheet | slides (as the node's `kind`)
    pub kind: &'static str,
    /// docx xlsx pptx odt ods odp
    pub format: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<Sheet>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slides: Vec<Slide>,
    /// something was left out (more rows, slides or paragraphs than a preview shows)
    pub truncated: bool,
}

impl Preview {
    /// All its words, for the search index.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let runs = |out: &mut String, r: &[Run]| {
            for x in r {
                out.push_str(&x.text);
            }
            out.push('\n');
        };
        let block = |out: &mut String, b: &Block| match b {
            Block::Heading { runs: r, .. } | Block::Paragraph { runs: r } | Block::Item { runs: r, .. } => runs(out, r),
            Block::Table { rows } => {
                for row in rows {
                    out.push_str(&row.join("\t"));
                    out.push('\n');
                }
            }
        };
        for b in &self.blocks {
            block(&mut out, b);
        }
        for s in &self.sheets {
            out.push_str(&s.name);
            out.push('\n');
            for row in &s.rows {
                out.push_str(row.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join("\t").as_str());
                out.push('\n');
            }
        }
        for s in &self.slides {
            if let Some(t) = &s.title {
                out.push_str(t);
                out.push('\n');
            }
            for b in &s.blocks {
                block(&mut out, b);
            }
        }
        out
    }
}

/// Reads an Office file (its bytes) into a preview.
pub fn read(bytes: &[u8], format: &'static str, lim: Limits) -> Result<Preview> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut p = match format {
        "docx" => docx(&mut z, lim)?,
        "xlsx" => xlsx(&mut z, lim)?,
        "pptx" => pptx(&mut z, lim)?,
        "odt" | "ods" | "odp" => odf(&mut z, format, lim)?,
        _ => bail!("not an Office file Files reads"),
    };
    p.format = format;
    Ok(p)
}

type Zip<'a> = zip::ZipArchive<std::io::Cursor<&'a [u8]>>;

fn part(z: &mut Zip, name: &str) -> Result<Option<Vec<u8>>> {
    let mut f = match z.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if f.size() > MAX_PART {
        bail!("{name} is too big to preview");
    }
    let mut out = Vec::with_capacity(f.size() as usize);
    (&mut f).take(MAX_PART).read_to_end(&mut out)?;
    Ok(Some(out))
}

/// A picture inside the archive, when it is one a preview may show: its bytes and type.
pub fn media(bytes: &[u8], name: &str) -> Result<Option<(Vec<u8>, &'static str)>> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        _ => return Ok(None),
    };
    let in_media = name.starts_with("ppt/media/") || name.starts_with("word/media/") || name.starts_with("Pictures/");
    if !in_media || name.contains("..") {
        return Ok(None);
    }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    Ok(part(&mut z, name)?.map(|b| (b, mime)))
}

// ---------- a small XML tree ----------

#[derive(Debug, Default)]
struct El {
    /// the qualified name, prefix and all (`w:p`)
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<Kid>,
}

#[derive(Debug)]
enum Kid {
    El(El),
    Text(String),
}

impl El {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| if let Kid::El(e) = k { Some(e) } else { None })
    }
    fn child(&self, name: &str) -> Option<&El> {
        self.els().find(|e| e.name == name)
    }
    /// The first element named `name` anywhere below.
    fn find(&self, name: &str) -> Option<&El> {
        for e in self.els() {
            if e.name == name {
                return Some(e);
            }
            if let Some(f) = e.find(name) {
                return Some(f);
            }
        }
        None
    }
    /// Every element named `name` below, not looking inside a match.
    fn all<'a>(&'a self, name: &str, out: &mut Vec<&'a El>) {
        for e in self.els() {
            if e.name == name {
                out.push(e);
            } else {
                e.all(name, out);
            }
        }
    }
    /// All the text below, in order.
    fn text(&self) -> String {
        let mut s = String::new();
        self.text_into(&mut s);
        s
    }
    fn text_into(&self, s: &mut String) {
        for k in &self.kids {
            match k {
                Kid::Text(t) => s.push_str(t),
                Kid::El(e) => e.text_into(s),
            }
        }
    }
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect()
}

/// Parses XML into a tree (text kept only where it is not just layout whitespace between tags).
fn parse(xml: &[u8]) -> Result<El> {
    let mut r = quick_xml::Reader::from_reader(xml);
    r.config_mut().expand_empty_elements = true;
    let mut stack: Vec<El> = vec![El::default()];
    let mut buf = Vec::new();
    let text = |stack: &mut Vec<El>, t: String| {
        if let Some(top) = stack.last_mut() {
            if let Some(Kid::Text(prev)) = top.kids.last_mut() {
                prev.push_str(&t);
            } else {
                top.kids.push(Kid::Text(t));
            }
        }
    };
    loop {
        match r.read_event_into(&mut buf)? {
            Event::Start(e) => {
                if stack.len() > MAX_DEPTH {
                    bail!("XML nests too deep");
                }
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let attrs = e
                    .attributes()
                    .filter_map(Result::ok)
                    .map(|a| (String::from_utf8_lossy(a.key.as_ref()).into_owned(), a.unescape_value().map(|v| v.into_owned()).unwrap_or_default()))
                    .collect();
                stack.push(El { name, attrs, kids: vec![] });
            }
            Event::End(_) => {
                if stack.len() > 1 {
                    let el = stack.pop().unwrap_or_default();
                    if let Some(top) = stack.last_mut() {
                        top.kids.push(Kid::El(el));
                    }
                }
            }
            Event::Text(t) => {
                let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                text(&mut stack, s);
            }
            Event::CData(t) => {
                let s = String::from_utf8_lossy(t.as_ref()).into_owned();
                text(&mut stack, s);
            }
            Event::GeneralRef(g) => {
                let s = if let Ok(Some(c)) = g.resolve_char_ref() {
                    c.to_string()
                } else {
                    let name = g.decode().map(|c| c.into_owned()).unwrap_or_default();
                    quick_xml::escape::resolve_predefined_entity(&name).unwrap_or("").to_string()
                };
                text(&mut stack, s);
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    while stack.len() > 1 {
        let el = stack.pop().unwrap_or_default();
        if let Some(top) = stack.last_mut() {
            top.kids.push(Kid::El(el));
        }
    }
    Ok(stack.pop().unwrap_or_default())
}

fn xml(z: &mut Zip, name: &str) -> Result<Option<El>> {
    match part(z, name)? {
        Some(b) => Ok(Some(parse(&b)?)),
        None => Ok(None),
    }
}

/// A package's relationships (`_rels/*.rels`): id → target, resolved against `dir`.
fn rels(z: &mut Zip, path: &str, dir: &str) -> Result<Vec<(String, String)>> {
    let Some(r) = xml(z, path)? else { return Ok(vec![]) };
    let mut out = vec![];
    let mut all = vec![];
    r.all("Relationship", &mut all);
    for e in all {
        if let (Some(id), Some(t)) = (e.attr("Id"), e.attr("Target")) {
            if e.attr("TargetMode") == Some("External") {
                continue;
            }
            out.push((id.to_string(), join(dir, t)));
        }
    }
    Ok(out)
}

/// `dir` + a relative target (`../media/a.png`), as a name inside the archive.
fn join(dir: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn push_run(runs: &mut Vec<Run>, text: String, bold: bool, italic: bool) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut()
        && last.bold == bold
        && last.italic == italic
    {
        last.text.push_str(&text);
        return;
    }
    runs.push(Run { text, bold, italic });
}

fn blank(runs: &[Run]) -> bool {
    runs.iter().all(|r| r.text.trim().is_empty())
}

// ---------- Word (.docx) ----------

/// Whether an OOXML on/off property is on (`<w:b/>`, `<w:b w:val="1"/>`; `false`/`0` is off).
fn on(e: Option<&El>, val: &str) -> bool {
    e.is_some_and(|e| !matches!(e.attr(val), Some("0" | "false" | "off")))
}

fn docx(z: &mut Zip, lim: Limits) -> Result<Preview> {
    let doc = xml(z, "word/document.xml")?.ok_or_else(|| anyhow::anyhow!("no word/document.xml"))?;
    // numbering: numId → abstractNumId, and each (abstract, level) → ordered?
    let mut ordered: std::collections::HashMap<(String, String), bool> = Default::default();
    let mut num_abs: std::collections::HashMap<String, String> = Default::default();
    if let Some(n) = xml(z, "word/numbering.xml")?
        && let Some(root) = n.child("w:numbering")
    {
        for a in root.els().filter(|e| e.name == "w:abstractNum") {
            let aid = a.attr("w:abstractNumId").unwrap_or("").to_string();
            for l in a.els().filter(|e| e.name == "w:lvl") {
                let fmt = l.child("w:numFmt").and_then(|f| f.attr("w:val")).unwrap_or("bullet");
                ordered.insert((aid.clone(), l.attr("w:ilvl").unwrap_or("0").to_string()), !matches!(fmt, "bullet" | "none"));
            }
        }
        for nm in root.els().filter(|e| e.name == "w:num") {
            if let (Some(id), Some(a)) = (nm.attr("w:numId"), nm.child("w:abstractNumId").and_then(|a| a.attr("w:val"))) {
                num_abs.insert(id.to_string(), a.to_string());
            }
        }
    }
    let body = doc.find("w:body").ok_or_else(|| anyhow::anyhow!("no body"))?;
    let mut blocks = vec![];
    let mut truncated = false;
    for e in body.els() {
        if blocks.len() >= lim.blocks {
            truncated = true;
            break;
        }
        match e.name.as_str() {
            "w:p" => {
                if let Some(b) = docx_para(e, &num_abs, &ordered) {
                    blocks.push(b);
                }
            }
            "w:tbl" => {
                let mut rows = vec![];
                for tr in e.els().filter(|x| x.name == "w:tr").take(lim.rows) {
                    let cells: Vec<String> = tr.els().filter(|x| x.name == "w:tc").take(lim.cols).map(docx_cell).collect();
                    rows.push(cells);
                }
                if !rows.is_empty() {
                    blocks.push(Block::Table { rows });
                }
            }
            "w:sdt" => {
                // a content control (a table of contents, a cover page): its paragraphs
                if let Some(c) = e.child("w:sdtContent") {
                    for p in c.els().filter(|x| x.name == "w:p") {
                        if let Some(b) = docx_para(p, &num_abs, &ordered) {
                            blocks.push(b);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(Preview { kind: "doc", format: "docx", blocks, sheets: vec![], slides: vec![], truncated })
}

fn docx_runs(p: &El) -> Vec<Run> {
    let mut runs = vec![];
    let mut rs = vec![];
    p.all("w:r", &mut rs);
    for r in rs {
        let pr = r.child("w:rPr");
        let bold = on(pr.and_then(|x| x.child("w:b")), "w:val");
        let italic = on(pr.and_then(|x| x.child("w:i")), "w:val");
        let mut text = String::new();
        for k in r.els() {
            match k.name.as_str() {
                "w:t" => text.push_str(&k.text()),
                "w:tab" => text.push('\t'),
                "w:br" | "w:cr" => text.push('\n'),
                _ => {}
            }
        }
        push_run(&mut runs, clean(&text), bold, italic);
    }
    runs
}

fn docx_cell(tc: &El) -> String {
    let mut ps = vec![];
    tc.all("w:p", &mut ps);
    ps.iter().map(|p| docx_runs(p).into_iter().map(|r| r.text).collect::<String>()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

fn docx_para(p: &El, num_abs: &std::collections::HashMap<String, String>, ordered: &std::collections::HashMap<(String, String), bool>) -> Option<Block> {
    let runs = docx_runs(p);
    if blank(&runs) {
        return None;
    }
    let pr = p.child("w:pPr");
    let style = pr.and_then(|x| x.child("w:pStyle")).and_then(|s| s.attr("w:val")).unwrap_or("");
    let s = style.to_ascii_lowercase();
    if s == "title" {
        return Some(Block::Heading { level: 1, runs });
    }
    if let Some(n) = s.strip_prefix("heading").and_then(|n| n.trim().parse::<u8>().ok()) {
        return Some(Block::Heading { level: n.clamp(1, 6), runs });
    }
    if let Some(num) = pr.and_then(|x| x.child("w:numPr")) {
        let level = num.child("w:ilvl").and_then(|l| l.attr("w:val")).unwrap_or("0").to_string();
        let id = num.child("w:numId").and_then(|l| l.attr("w:val")).unwrap_or("0");
        if id != "0" {
            let is_ordered = num_abs.get(id).and_then(|a| ordered.get(&(a.clone(), level.clone()))).copied().unwrap_or(false);
            return Some(Block::Item { ordered: is_ordered, level: level.parse().unwrap_or(0).min(8), runs });
        }
    }
    if s.starts_with("listbullet") || s.starts_with("listnumber") {
        return Some(Block::Item { ordered: s.starts_with("listnumber"), level: 0, runs });
    }
    Some(Block::Paragraph { runs })
}

// ---------- Excel (.xlsx) ----------

/// "BC12" → its column (0-based): 54.
fn column_of(r: &str) -> Option<usize> {
    let letters: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    Some(letters.chars().fold(0usize, |n, c| n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)) - 1)
}

fn xlsx(z: &mut Zip, lim: Limits) -> Result<Preview> {
    let wb = xml(z, "xl/workbook.xml")?.ok_or_else(|| anyhow::anyhow!("no xl/workbook.xml"))?;
    let rel = rels(z, "xl/_rels/workbook.xml.rels", "xl")?;
    let shared: Vec<String> = match xml(z, "xl/sharedStrings.xml")? {
        Some(s) => {
            let mut si = vec![];
            s.all("si", &mut si);
            si.iter()
                .map(|e| {
                    // the plain text of each run, leaving out phonetic hints
                    let mut ts = vec![];
                    e.all("t", &mut ts);
                    clean(&ts.iter().map(|t| t.text()).collect::<String>())
                })
                .collect()
        }
        None => vec![],
    };
    let mut sheets = vec![];
    let mut list = vec![];
    wb.all("sheet", &mut list);
    let mut truncated = false;
    for s in list {
        let name = s.attr("name").unwrap_or("Sheet").to_string();
        let Some(target) = s.attr("r:id").and_then(|id| rel.iter().find(|(i, _)| i == id)).map(|(_, t)| t.clone()) else { continue };
        let Some(x) = xml(z, &target)? else { continue };
        let Some(data) = x.find("sheetData") else { continue };
        let mut rows: Vec<Vec<String>> = vec![];
        let mut total = 0;
        let mut width = 0;
        for row in data.els().filter(|e| e.name == "row") {
            let cells: Vec<&El> = row.els().filter(|e| e.name == "c").collect();
            let mut out: Vec<String> = vec![];
            for (i, c) in cells.iter().enumerate() {
                let col = c.attr("r").and_then(column_of).unwrap_or(i);
                if col >= lim.cols {
                    continue;
                }
                let v = c.child("v").map(|v| v.text()).unwrap_or_default();
                let text = match c.attr("t") {
                    Some("s") => v.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                    Some("inlineStr") => c.child("is").map(|e| e.text()).unwrap_or_default(),
                    Some("b") => if v.trim() == "1" { "TRUE".into() } else { "FALSE".into() },
                    _ => v,
                };
                if out.len() <= col {
                    out.resize(col + 1, String::new());
                }
                out[col] = clean(&text);
            }
            if out.iter().all(|c| c.is_empty()) {
                continue;
            }
            total += 1;
            // where the row sits: keep empty rows between filled ones short of the cap
            let at = row.attr("r").and_then(|r| r.parse::<usize>().ok()).map(|r| r.saturating_sub(1)).unwrap_or(rows.len());
            if at >= lim.rows || rows.len() >= lim.rows {
                truncated = true;
                continue;
            }
            while rows.len() < at && rows.len() < lim.rows {
                rows.push(vec![]);
            }
            width = width.max(out.len());
            rows.push(out);
        }
        for r in rows.iter_mut() {
            r.resize(width, String::new());
        }
        sheets.push(Sheet { name: clean(&name), rows, total_rows: total });
    }
    Ok(Preview { kind: "sheet", format: "xlsx", blocks: vec![], sheets, slides: vec![], truncated })
}

// ---------- PowerPoint (.pptx) ----------

fn drawing_runs(p: &El) -> Vec<Run> {
    let mut runs = vec![];
    for r in p.els() {
        match r.name.as_str() {
            "a:r" | "a:fld" => {
                let pr = r.child("a:rPr");
                let flag = |k: &str| pr.and_then(|x| x.attr(k)).is_some_and(|v| v == "1" || v == "true");
                push_run(&mut runs, clean(&r.child("a:t").map(|t| t.text()).unwrap_or_default()), flag("b"), flag("i"));
            }
            "a:br" => push_run(&mut runs, "\n".into(), false, false),
            _ => {}
        }
    }
    runs
}

fn pptx(z: &mut Zip, lim: Limits) -> Result<Preview> {
    let pres = xml(z, "ppt/presentation.xml")?.ok_or_else(|| anyhow::anyhow!("no ppt/presentation.xml"))?;
    let rel = rels(z, "ppt/_rels/presentation.xml.rels", "ppt")?;
    let mut ids = vec![];
    pres.all("p:sldId", &mut ids);
    let targets: Vec<String> = ids.iter().filter_map(|s| s.attr("r:id")).filter_map(|id| rel.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone())).collect();
    let mut slides = vec![];
    let truncated = targets.len() > lim.slides;
    for (i, target) in targets.into_iter().take(lim.slides).enumerate() {
        let Some(x) = xml(z, &target)? else { continue };
        let (dir, file) = target.rsplit_once('/').unwrap_or(("", &target));
        let srels = rels(z, &format!("{dir}/_rels/{file}.rels"), dir)?;
        let mut title = None;
        let mut blocks = vec![];
        let mut shapes = vec![];
        x.all("p:sp", &mut shapes);
        for sp in shapes {
            let ph = sp.find("p:ph").and_then(|p| p.attr("type")).unwrap_or("");
            let Some(body) = sp.child("p:txBody") else { continue };
            let paras: Vec<Vec<Run>> = body.els().filter(|e| e.name == "a:p").map(drawing_runs).filter(|r| !blank(r)).collect();
            if paras.is_empty() {
                continue;
            }
            if (ph == "title" || ph == "ctrTitle") && title.is_none() {
                title = Some(paras.iter().map(|r| r.iter().map(|x| x.text.as_str()).collect::<String>()).collect::<Vec<_>>().join(" "));
                continue;
            }
            for (p, runs) in body.els().filter(|e| e.name == "a:p").zip(paras.clone()) {
                let lvl = p.child("a:pPr").and_then(|x| x.attr("lvl")).and_then(|l| l.parse::<u8>().ok()).unwrap_or(0);
                let numbered = p.child("a:pPr").and_then(|x| x.child("a:buAutoNum")).is_some();
                let none = p.child("a:pPr").and_then(|x| x.child("a:buNone")).is_some();
                if ph == "body" || ph.is_empty() && !none && lvl > 0 || numbered {
                    blocks.push(Block::Item { ordered: numbered, level: lvl.min(8), runs });
                } else {
                    blocks.push(Block::Paragraph { runs });
                }
            }
        }
        // tables on the slide
        let mut tbls = vec![];
        x.all("a:tbl", &mut tbls);
        for t in tbls {
            let rows: Vec<Vec<String>> = t.els().filter(|e| e.name == "a:tr").take(lim.rows).map(|tr| tr.els().filter(|e| e.name == "a:tc").take(lim.cols).map(|c| clean(&c.text())).collect()).collect();
            if !rows.is_empty() {
                blocks.push(Block::Table { rows });
            }
        }
        let mut blips = vec![];
        x.all("a:blip", &mut blips);
        let images = blips
            .iter()
            .filter_map(|b| b.attr("r:embed"))
            .filter_map(|id| srels.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone()))
            .filter(|n| media_ok(n))
            .map(|name| Picture { name, url: None })
            .collect();
        slides.push(Slide { n: i + 1, title, blocks, images });
    }
    Ok(Preview { kind: "slides", format: "pptx", blocks: vec![], sheets: vec![], slides, truncated })
}

fn media_ok(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    (l.ends_with(".png") || l.ends_with(".jpg") || l.ends_with(".jpeg") || l.ends_with(".gif")) && !l.contains("..")
}

// ---------- OpenDocument (.odt, .ods, .odp) ----------

/// Bold and italic of the document's automatic styles, by name.
fn odf_styles(doc: &El) -> std::collections::HashMap<String, (bool, bool)> {
    let mut out = std::collections::HashMap::new();
    let mut st = vec![];
    doc.all("style:style", &mut st);
    for s in st {
        if let (Some(name), Some(tp)) = (s.attr("style:name"), s.child("style:text-properties")) {
            out.insert(name.to_string(), (tp.attr("fo:font-weight") == Some("bold"), tp.attr("fo:font-style") == Some("italic")));
        }
    }
    out
}

fn odf_runs(p: &El, styles: &std::collections::HashMap<String, (bool, bool)>, bold: bool, italic: bool, runs: &mut Vec<Run>) {
    let (b0, i0) = p.attr("text:style-name").and_then(|n| styles.get(n)).copied().unwrap_or((false, false));
    let (bold, italic) = (bold || b0, italic || i0);
    for k in &p.kids {
        match k {
            Kid::Text(t) => push_run(runs, clean(t), bold, italic),
            Kid::El(e) => match e.name.as_str() {
                "text:s" => push_run(runs, " ".repeat(e.attr("text:c").and_then(|c| c.parse().ok()).unwrap_or(1usize).min(16)), bold, italic),
                "text:tab" => push_run(runs, "\t".into(), bold, italic),
                "text:line-break" => push_run(runs, "\n".into(), bold, italic),
                "text:note" | "office:annotation" => {}
                _ => odf_runs(e, styles, bold, italic, runs),
            },
        }
    }
}

fn odf_para(p: &El, styles: &std::collections::HashMap<String, (bool, bool)>) -> Vec<Run> {
    let mut runs = vec![];
    // the paragraph's own style is not a run style: start from its bold/italic, then its spans
    odf_runs(p, styles, false, false, &mut runs);
    runs
}

fn odf_blocks(parent: &El, styles: &std::collections::HashMap<String, (bool, bool)>, lim: Limits, level: u8, ordered: bool, out: &mut Vec<Block>) {
    for e in parent.els() {
        if out.len() >= lim.blocks {
            return;
        }
        match e.name.as_str() {
            "text:h" => {
                let runs = odf_para(e, styles);
                if !blank(&runs) {
                    out.push(Block::Heading { level: e.attr("text:outline-level").and_then(|l| l.parse().ok()).unwrap_or(1u8).clamp(1, 6), runs });
                }
            }
            "text:p" => {
                let runs = odf_para(e, styles);
                if !blank(&runs) {
                    out.push(Block::Paragraph { runs });
                }
            }
            "text:list" => {
                let numbered = e.attr("text:style-name").is_some_and(|s| s.to_ascii_lowercase().contains("num")) || ordered;
                odf_list(e, styles, lim, level, numbered, out);
            }
            "table:table" => {
                let rows = odf_rows(e, lim);
                if !rows.0.is_empty() {
                    out.push(Block::Table { rows: rows.0 });
                }
            }
            "text:section" | "text:soft-page-break" => odf_blocks(e, styles, lim, level, ordered, out),
            _ => {}
        }
    }
}

fn odf_list(list: &El, styles: &std::collections::HashMap<String, (bool, bool)>, lim: Limits, level: u8, ordered: bool, out: &mut Vec<Block>) {
    for item in list.els().filter(|x| x.name == "text:list-item" || x.name == "text:list-header") {
        for k in item.els() {
            match k.name.as_str() {
                "text:p" | "text:h" => {
                    let runs = odf_para(k, styles);
                    if !blank(&runs) && out.len() < lim.blocks {
                        out.push(Block::Item { ordered, level: level.min(8), runs });
                    }
                }
                "text:list" => odf_list(k, styles, lim, level + 1, ordered, out),
                _ => {}
            }
        }
    }
}

/// A table's rows (repeats clipped), and how many rows have something in them.
fn odf_rows(t: &El, lim: Limits) -> (Vec<Vec<String>>, usize, bool) {
    let mut rows: Vec<Vec<String>> = vec![];
    let mut total = 0;
    let mut truncated = false;
    let mut row_els = vec![];
    t.all("table:table-row", &mut row_els);
    let mut pending_blank = 0usize;
    for r in row_els {
        let repeat: usize = r.attr("table:number-rows-repeated").and_then(|n| n.parse().ok()).unwrap_or(1);
        let mut cells: Vec<String> = vec![];
        for c in r.els().filter(|e| e.name == "table:table-cell" || e.name == "table:covered-table-cell") {
            let n: usize = c.attr("table:number-columns-repeated").and_then(|n| n.parse().ok()).unwrap_or(1);
            let text = c.els().filter(|e| e.name == "text:p").map(|p| clean(&p.text())).collect::<Vec<_>>().join("\n");
            for _ in 0..n.min(lim.cols.saturating_sub(cells.len())) {
                cells.push(text.clone());
            }
            if cells.len() >= lim.cols {
                break;
            }
        }
        while cells.last().is_some_and(String::is_empty) {
            cells.pop();
        }
        if cells.is_empty() {
            pending_blank = pending_blank.saturating_add(repeat);
            continue;
        }
        for _ in 0..pending_blank.min(lim.rows) {
            if rows.len() < lim.rows {
                rows.push(vec![]);
            }
        }
        pending_blank = 0;
        for _ in 0..repeat.min(lim.rows) {
            total += 1;
            if rows.len() < lim.rows {
                rows.push(cells.clone());
            } else {
                truncated = true;
            }
        }
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    for r in rows.iter_mut() {
        r.resize(width, String::new());
    }
    (rows, total, truncated)
}

fn odf(z: &mut Zip, format: &'static str, lim: Limits) -> Result<Preview> {
    let doc = xml(z, "content.xml")?.ok_or_else(|| anyhow::anyhow!("no content.xml"))?;
    let styles = odf_styles(&doc);
    let body = doc.find("office:body").ok_or_else(|| anyhow::anyhow!("no body"))?;
    match format {
        "odt" => {
            let text = body.child("office:text").ok_or_else(|| anyhow::anyhow!("no text"))?;
            let mut blocks = vec![];
            odf_blocks(text, &styles, lim, 0, false, &mut blocks);
            let truncated = blocks.len() >= lim.blocks;
            Ok(Preview { kind: "doc", format, blocks, sheets: vec![], slides: vec![], truncated })
        }
        "ods" => {
            let sheet = body.child("office:spreadsheet").ok_or_else(|| anyhow::anyhow!("no spreadsheet"))?;
            let mut sheets = vec![];
            let mut truncated = false;
            for t in sheet.els().filter(|e| e.name == "table:table") {
                let (rows, total, cut) = odf_rows(t, lim);
                truncated |= cut;
                sheets.push(Sheet { name: clean(t.attr("table:name").unwrap_or("Sheet")), rows, total_rows: total });
            }
            Ok(Preview { kind: "sheet", format, blocks: vec![], sheets, slides: vec![], truncated })
        }
        _ => {
            let pres = body.child("office:presentation").ok_or_else(|| anyhow::anyhow!("no presentation"))?;
            let pages: Vec<&El> = pres.els().filter(|e| e.name == "draw:page").collect();
            let truncated = pages.len() > lim.slides;
            let mut slides = vec![];
            for (i, page) in pages.into_iter().take(lim.slides).enumerate() {
                let mut title = None;
                let mut blocks = vec![];
                let mut images = vec![];
                let mut frames = vec![];
                page.all("draw:frame", &mut frames);
                // shapes with text outside frames (custom shapes)
                let mut shapes = vec![];
                page.all("draw:custom-shape", &mut shapes);
                for f in frames {
                    if let Some(img) = f.child("draw:image").and_then(|i| i.attr("xlink:href")) {
                        if media_ok(img) && img.starts_with("Pictures/") {
                            images.push(Picture { name: img.to_string(), url: None });
                        }
                        continue;
                    }
                    let class = f.attr("presentation:class").unwrap_or("");
                    let Some(tb) = f.child("draw:text-box") else { continue };
                    let mut bs = vec![];
                    odf_blocks(tb, &styles, lim, 0, false, &mut bs);
                    if (class == "title") && title.is_none() {
                        let t: Vec<String> = bs
                            .iter()
                            .map(|b| match b {
                                Block::Heading { runs, .. } | Block::Paragraph { runs } | Block::Item { runs, .. } => runs.iter().map(|r| r.text.as_str()).collect(),
                                Block::Table { .. } => String::new(),
                            })
                            .filter(|s: &String| !s.is_empty())
                            .collect();
                        if !t.is_empty() {
                            title = Some(t.join(" "));
                            continue;
                        }
                    }
                    if class == "outline" {
                        for b in bs {
                            blocks.push(match b {
                                Block::Paragraph { runs } => Block::Item { ordered: false, level: 0, runs },
                                other => other,
                            });
                        }
                    } else {
                        blocks.extend(bs);
                    }
                }
                for s in shapes {
                    odf_blocks(s, &styles, lim, 0, false, &mut blocks);
                }
                slides.push(Slide { n: i + 1, title, blocks, images });
            }
            Ok(Preview { kind: "slides", format, blocks: vec![], sheets: vec![], slides, truncated })
        }
    }
}

// ---------- the API (packages/contracts/files/README.md § Office previews) ----------

use crate::api::{App, Me, R, blocking};
use crate::lang::t;
use crate::space::refuse;

pub fn routes() -> axum::Router<std::sync::Arc<App>> {
    axum::Router::new().route("/api/nodes/{id}/preview", axum::routing::get(preview)).route("/api/nodes/{id}/preview/media", axum::routing::get(preview_media))
}

/// The file's bytes, when it is an Office file a preview reads.
fn office_bytes(s: &crate::space::Space, id: i64) -> Result<(crate::space::Node, &'static str, Vec<u8>)> {
    let c = s.db.lock().unwrap();
    let n = s.node(&c, id)?;
    let Some(fmt) = format_of(&n.name) else {
        return Err(refuse(415, t("files.err.no_office_preview", "There's no preview for this kind of file.", &[])));
    };
    if n.size > MAX_FILE {
        return Err(refuse(413, t("files.err.office_too_big", "This file is too big to preview; download it.", &[])));
    }
    let mut f = s.open_file(&c, id)?;
    drop(c);
    let mut b = vec![];
    f.read_to_end(&mut b)?;
    Ok((n, fmt, b))
}

/// GET /api/nodes/{id}/preview: the light preview of a .docx .xlsx .pptx .odt .ods .odp.
async fn preview(me: Me, axum::extract::Path(id): axum::extract::Path<i64>, headers: axum::http::HeaderMap) -> R<axum::response::Response> {
    use axum::response::IntoResponse;
    let s = me.space;
    blocking(move || {
        let (n, fmt, b) = office_bytes(&s, id)?;
        let etag = format!("\"p{}\"", n.ver);
        if headers.get(axum::http::header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
            return Ok(axum::http::StatusCode::NOT_MODIFIED.into_response());
        }
        let mut p = std::panic::catch_unwind(|| read(&b, fmt, Limits::PREVIEW))
            .map_err(|_| anyhow::anyhow!("the Office reader gave up"))?
            .map_err(|e| {
                tracing::debug!("preview of {}: {e:#}", n.name);
                refuse(422, t("files.err.office_unreadable", "Files couldn't read this document. Download it to open it.", &[]))
            })?;
        for sl in p.slides.iter_mut() {
            for im in sl.images.iter_mut() {
                im.url = Some(format!("/api/nodes/{id}/preview/media?name={}&v={}", crate::names::pct_encode(&im.name), n.ver));
            }
        }
        let mut r = axum::Json(serde_json::json!({ "node": n, "preview": p })).into_response();
        if let Ok(v) = axum::http::HeaderValue::from_str(&etag) {
            r.headers_mut().insert(axum::http::header::ETAG, v);
        }
        r.headers_mut().insert(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("private, no-cache"));
        Ok(r)
    })
    .await
}

#[derive(serde::Deserialize)]
struct MediaQ {
    name: String,
}

/// GET /api/nodes/{id}/preview/media?name=: one picture from inside the archive (PNG, JPEG, GIF only).
async fn preview_media(me: Me, axum::extract::Path(id): axum::extract::Path<i64>, axum::extract::Query(q): axum::extract::Query<MediaQ>) -> R<axum::response::Response> {
    let s = me.space;
    blocking(move || {
        let (_, _, b) = office_bytes(&s, id)?;
        let Some((bytes, mime)) = media(&b, &q.name)? else {
            return Err(refuse(404, t("files.err.no_thumbnail", "No thumbnail.", &[])));
        };
        let mut r = axum::response::Response::new(axum::body::Body::from(bytes));
        let h = r.headers_mut();
        h.insert(axum::http::header::CONTENT_TYPE, axum::http::HeaderValue::from_static(mime));
        h.insert("x-content-type-options", axum::http::HeaderValue::from_static("nosniff"));
        h.insert("content-security-policy", axum::http::HeaderValue::from_static("sandbox; default-src 'none'"));
        h.insert(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("private, max-age=86400"));
        Ok(r)
    })
    .await
}

// ---------- making small Office files (tests, fixtures) ----------

#[cfg(test)]
pub mod make {
    use std::io::Write;

    fn zip_of(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for (name, body) in parts {
                z.start_file(*name, o).unwrap();
                z.write_all(body.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

    /// A Word file: a title, a heading, a paragraph with bold and italic words, a bulleted and a
    /// numbered list, and a table.
    pub fn docx(words: &str) -> Vec<u8> {
        let doc = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document {W}><w:body>
<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>Garden plan</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>Spring</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Plant the </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>tomatoes</w:t></w:r><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>{words}</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; water.</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Seeds</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>Dig</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Bed</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Crop</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>North</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Beans</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#
        );
        let numbering = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><w:numbering {W}>
<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum>
<w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum>
<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#
        );
        zip_of(&[
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#),
            ("word/document.xml", &doc),
            ("word/numbering.xml", &numbering),
        ])
    }

    /// A workbook: one sheet with a header row, numbers, a shared and an inline string.
    pub fn xlsx() -> Vec<u8> {
        zip_of(&[
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Budget" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/sharedStrings.xml", r#"<?xml version="1.0"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><t>Item</t></si><si><t>Cost</t></si><si><t>Compost</t></si></sst>"#),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>
<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>
<row r="2"><c r="A2" t="s"><v>2</v></c><c r="B2"><v>12.5</v></c></row>
<row r="4"><c r="A4" t="inlineStr"><is><t>Total</t></is></c><c r="C4"><v>12.5</v></c></row>
</sheetData></worksheet>"#,
            ),
        ])
    }

    /// A deck: a title slide and a slide with bullets and a picture.
    pub fn pptx() -> Vec<u8> {
        const P: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
        let s1 = format!(r#"<?xml version="1.0"?><p:sld {P}><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="ctrTitle"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Harvest</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#);
        let s2 = format!(
            r#"<?xml version="1.0"?><p:sld {P}><p:cSld><p:spTree>
<p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>What grew</a:t></a:r></a:p></p:txBody></p:sp>
<p:sp><p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:rPr b="1"/><a:t>Pumpkins</a:t></a:r></a:p><a:p><a:pPr lvl="1"/><a:r><a:t>three of them</a:t></a:r></a:p></p:txBody></p:sp>
<p:pic><p:blipFill><a:blip r:embed="rId2"/></p:blipFill></p:pic>
</p:spTree></p:cSld></p:sld>"#
        );
        zip_of(&[
            ("[Content_Types].xml", r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#),
            ("ppt/presentation.xml", &format!(r#"<?xml version="1.0"?><p:presentation {P}><p:sldIdLst><p:sldId id="256" r:id="rId7"/><p:sldId id="257" r:id="rId8"/></p:sldIdLst></p:presentation>"#)),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId7" Type="slide" Target="slides/slide1.xml"/><Relationship Id="rId8" Type="slide" Target="slides/slide2.xml"/></Relationships>"#,
            ),
            ("ppt/slides/slide1.xml", &s1),
            ("ppt/slides/slide2.xml", &s2),
            (
                "ppt/slides/_rels/slide2.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="image" Target="../media/image1.png"/></Relationships>"#,
            ),
            ("ppt/media/image1.png", "\u{89}PNG not really"),
        ])
    }

    /// An OpenDocument text with a heading, a bold span and a list.
    pub fn odt() -> Vec<u8> {
        zip_of(&[
            ("mimetype", "application/vnd.oasis.opendocument.text"),
            (
                "content.xml",
                r#"<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0">
<office:automatic-styles><style:style style:name="T1" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style></office:automatic-styles>
<office:body><office:text><text:h text:outline-level="1">Notes</text:h><text:p>Water the <text:span text:style-name="T1">roses</text:span>.</text:p>
<text:list><text:list-item><text:p>Mulch</text:p></text:list-item></text:list></office:text></office:body></office:document-content>"#,
            ),
        ])
    }

    /// A minimal PDF with one page that says `words` (Helvetica, an uncompressed content stream).
    pub fn pdf(words: &str) -> Vec<u8> {
        let stream = format!("BT /F1 18 Tf 72 720 Td ({words}) Tj ET");
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = vec![];
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_docx() {
        let p = read(&make::docx("basil"), "docx", Limits::PREVIEW).unwrap();
        assert_eq!(p.kind, "doc");
        assert_eq!(p.blocks[0], Block::Heading { level: 1, runs: vec![Run { text: "Garden plan".into(), ..Default::default() }] });
        assert!(matches!(&p.blocks[1], Block::Heading { level: 2, .. }));
        let Block::Paragraph { runs } = &p.blocks[2] else { panic!("{:?}", p.blocks[2]) };
        assert!(runs.iter().any(|r| r.bold && r.text == "tomatoes"));
        assert!(runs.iter().any(|r| r.italic && r.text == "basil"));
        assert!(runs.last().unwrap().text.ends_with("& water."));
        assert!(matches!(&p.blocks[3], Block::Item { ordered: false, .. }));
        assert!(matches!(&p.blocks[4], Block::Item { ordered: true, .. }));
        assert_eq!(p.blocks[5], Block::Table { rows: vec![vec!["Bed".into(), "Crop".into()], vec!["North".into(), "Beans".into()]] });
        assert!(p.text().contains("basil"));
    }

    #[test]
    fn reads_an_xlsx_pptx_and_odt() {
        let p = read(&make::xlsx(), "xlsx", Limits::PREVIEW).unwrap();
        assert_eq!(p.sheets[0].name, "Budget");
        assert_eq!(p.sheets[0].rows[0], vec!["Item", "Cost", ""]);
        assert_eq!(p.sheets[0].rows[1], vec!["Compost", "12.5", ""]);
        assert_eq!(p.sheets[0].rows[2], vec!["", "", ""], "an empty row between keeps its place");
        assert_eq!(p.sheets[0].rows[3], vec!["Total", "", "12.5"]);
        assert_eq!(p.sheets[0].total_rows, 3);
        let s = read(&make::pptx(), "pptx", Limits::PREVIEW).unwrap();
        assert_eq!(s.slides.len(), 2);
        assert_eq!(s.slides[0].title.as_deref(), Some("Harvest"));
        assert_eq!(s.slides[1].title.as_deref(), Some("What grew"));
        assert!(matches!(&s.slides[1].blocks[0], Block::Item { level: 0, runs, .. } if runs[0].bold && runs[0].text == "Pumpkins"));
        assert!(matches!(&s.slides[1].blocks[1], Block::Item { level: 1, .. }));
        assert_eq!(s.slides[1].images, vec![Picture { name: "ppt/media/image1.png".into(), url: None }]);
        assert!(media(&make::pptx(), "ppt/media/image1.png").unwrap().is_some());
        assert!(media(&make::pptx(), "ppt/slides/slide1.xml").unwrap().is_none(), "only pictures leave the archive");
        let o = read(&make::odt(), "odt", Limits::PREVIEW).unwrap();
        assert!(matches!(&o.blocks[0], Block::Heading { level: 1, .. }));
        let Block::Paragraph { runs } = &o.blocks[1] else { panic!() };
        assert!(runs.iter().any(|r| r.bold && r.text == "roses"));
        assert!(matches!(&o.blocks[2], Block::Item { .. }));
    }

    #[test]
    fn a_broken_file_is_an_error_not_a_panic() {
        assert!(read(b"not a zip", "docx", Limits::PREVIEW).is_err());
        assert!(read(&make::xlsx(), "docx", Limits::PREVIEW).is_err());
    }
}
