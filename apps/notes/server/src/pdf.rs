//! A note as a PDF, written by hand: A4 pages of text in the PDF's built-in Helvetica (no fonts
//! to ship, nothing to run). The built-in fonts cover Latin-1 only, so other scripts print as `?`:
//! the web's Print and the iPhone's own PDF keep every script; this is the server's plain copy.
use crate::doc::Block;

const W: f64 = 595.0;
const H: f64 = 842.0;
const MARGIN: f64 = 56.0;

struct Line {
    size: f64,
    bold: bool,
    indent: f64,
    text: String,
    gap: f64,
}

/// Latin-1 bytes for a PDF string, escaped; anything else is `?`.
fn pdf_text(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        let c = match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            '\u{2026}' => '.',
            '\u{2022}' => '\u{B7}',
            c => c,
        };
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c if (c as u32) < 32 => o.push(' '),
            c if (c as u32) < 128 => o.push(c),
            c if (c as u32) < 256 => o.push_str(&format!("\\{:03o}", c as u32)),
            _ => o.push('?'),
        }
    }
    o
}

/// Words wrapped to `width` points at `size` (Helvetica averages about half its size a glyph).
fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let max = ((width / (size * 0.5)) as usize).max(10);
    let mut out = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for w in para.split(' ') {
            if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > max {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
            while line.chars().count() > max {
                let head: String = line.chars().take(max).collect();
                line = line.chars().skip(max).collect();
                out.push(head);
            }
        }
        out.push(line);
    }
    out
}

fn lines_of(title: &str, blocks: &[Block]) -> Vec<Line> {
    let mut out = vec![];
    let width = W - 2.0 * MARGIN;
    let mut push = |text: &str, size: f64, bold: bool, indent: f64, gap: f64| {
        for (i, l) in wrap(text, size, width - indent).into_iter().enumerate() {
            out.push(Line { size, bold, indent, text: l, gap: if i == 0 { gap } else { 0.0 } });
        }
    };
    if blocks.first().is_none_or(|b| b.kind != "heading") && !title.is_empty() {
        push(title, 20.0, true, 0.0, 0.0);
    }
    let mut n = 0;
    for b in blocks {
        let text = b.plain();
        let ind = 16.0 * b.indent() as f64;
        match b.kind.as_str() {
            "heading" => push(&text, [20.0, 16.0, 13.5][(b.level.unwrap_or(1).clamp(1, 3) - 1) as usize], true, 0.0, 10.0),
            "bullet" => push(&format!("\u{B7}  {text}"), 11.0, false, ind, 2.0),
            "ordered" => {
                n += 1;
                push(&format!("{n}.  {text}"), 11.0, false, ind, 2.0)
            }
            "check" => push(&format!("[{}]  {text}", if b.checked == Some(true) { "x" } else { " " }), 11.0, false, ind, 2.0),
            "quote" => push(&format!("|  {text}"), 11.0, false, 12.0, 6.0),
            "code" => push(&text, 10.0, false, 12.0, 6.0),
            "divider" => push(&"-".repeat(60), 11.0, false, 0.0, 6.0),
            "image" | "file" => push(&format!("[{text}]"), 11.0, false, 0.0, 6.0),
            "table" => {
                for r in b.rows.clone().unwrap_or_default() {
                    push(&r.join("   |   "), 10.5, false, 0.0, 2.0);
                }
            }
            _ => push(&text, 11.0, false, 0.0, 6.0),
        }
        if b.kind != "ordered" {
            n = 0;
        }
    }
    out
}

/// The PDF's bytes.
pub fn render(title: &str, blocks: &[Block]) -> Vec<u8> {
    let lines = lines_of(title, blocks);
    // pages: each a content stream
    let mut pages: Vec<String> = vec![];
    let mut cur = String::new();
    let mut y = H - MARGIN;
    for l in &lines {
        let step = l.size * 1.35 + l.gap;
        if y - step < MARGIN && !cur.is_empty() {
            pages.push(std::mem::take(&mut cur));
            y = H - MARGIN;
        }
        y -= step;
        cur.push_str(&format!("BT /{} {} Tf {:.1} {:.1} Td ({}) Tj ET\n", if l.bold { "F2" } else { "F1" }, l.size, MARGIN + l.indent, y, pdf_text(&l.text)));
    }
    pages.push(cur);
    // objects: 1 catalog, 2 pages, 3 F1, 4 F2, then a page and its content for each page
    let mut objs: Vec<String> = vec![];
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 5 + i * 2)).collect();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".into());
    for (i, p) in pages.iter().enumerate() {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>", 6 + i * 2));
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", p.len(), p));
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}
