//! Markdown in and out: a note's blocks as CommonMark (with GitHub's task lists, tables and
//! strikethrough), and Markdown read back into blocks (pulldown-cmark).
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::doc::{Block, Run};

fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\`*_[]#<>|~".contains(c) {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

fn inline(runs: &[Run]) -> String {
    let mut o = String::new();
    for r in runs {
        if r.text.is_empty() {
            continue;
        }
        let mut s = if r.code { format!("`{}`", r.text.replace('`', "")) } else { escape(&r.text).replace('\n', "  \n") };
        if r.bold {
            s = format!("**{s}**");
        }
        if r.italic {
            s = format!("*{s}*");
        }
        if r.strike {
            s = format!("~~{s}~~");
        }
        if r.underline {
            s = format!("<u>{s}</u>");
        }
        if let Some(h) = &r.link {
            s = format!("[{s}]({})", h.replace(' ', "%20").replace(')', "%29"));
        }
        o.push_str(&s);
    }
    o
}

/// The note as Markdown. `attachment` names where an attachment's file is (a path beside the
/// Markdown in an export).
pub fn to_markdown(blocks: &[Block], attachment: &mut dyn FnMut(&str, &str) -> String) -> String {
    let mut o = String::new();
    let mut prev_list = false;
    let mut number = vec![0u32; 16];
    for b in blocks {
        let runs = b.runs.as_deref().unwrap_or(&[]);
        let list = matches!(b.kind.as_str(), "bullet" | "ordered" | "check");
        if !o.is_empty() && !(list && prev_list) {
            o.push('\n');
        }
        let pad = "  ".repeat(b.indent() as usize);
        match b.kind.as_str() {
            "heading" => o.push_str(&format!("{} {}\n", "#".repeat(b.level.unwrap_or(1) as usize), inline(runs))),
            "bullet" => o.push_str(&format!("{pad}- {}\n", inline(runs))),
            "ordered" => {
                let d = (b.indent() as usize).min(15);
                if !prev_list {
                    number.iter_mut().for_each(|n| *n = 0);
                }
                number[d] += 1;
                number[d + 1..].iter_mut().for_each(|n| *n = 0);
                o.push_str(&format!("{pad}{}. {}\n", number[d], inline(runs)));
            }
            "check" => o.push_str(&format!("{pad}- [{}] {}\n", if b.checked == Some(true) { "x" } else { " " }, inline(runs))),
            "quote" => o.push_str(&format!("> {}\n", inline(runs))),
            "code" => o.push_str(&format!("```{}\n{}\n```\n", b.language.clone().unwrap_or_default(), b.text.clone().unwrap_or_default())),
            "divider" => o.push_str("---\n"),
            "image" => {
                let name = b.name.clone().unwrap_or_default();
                o.push_str(&format!("![{}]({})\n", escape(&name), attachment(b.attachment.as_deref().unwrap_or(""), &name)));
            }
            "file" => {
                let name = b.name.clone().unwrap_or_default();
                o.push_str(&format!("[{}]({})\n", escape(&name), attachment(b.attachment.as_deref().unwrap_or(""), &name)));
            }
            "table" => {
                let rows = b.rows.clone().unwrap_or_default();
                let width = rows.iter().map(Vec::len).max().unwrap_or(0);
                for (i, r) in rows.iter().enumerate() {
                    let cells: Vec<String> = (0..width).map(|c| escape(r.get(c).map(String::as_str).unwrap_or("")).replace('\n', " ")).collect();
                    o.push_str(&format!("| {} |\n", cells.join(" | ")));
                    if i == 0 {
                        o.push_str(&format!("|{}\n", " --- |".repeat(width)));
                    }
                }
            }
            _ => o.push_str(&format!("{}\n", inline(runs))),
        }
        prev_list = list;
    }
    o
}

/// Markdown read into blocks. Images and links to local files keep their text; pictures become
/// their alt text (an import adds attachments itself).
pub fn from_markdown(src: &str) -> Vec<Block> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    let mut out: Vec<Block> = vec![];
    // the block being read, its runs, the formatting in force
    let mut cur: Option<Block> = None;
    let mut runs: Vec<Run> = vec![];
    let (mut bold, mut italic, mut strike) = (0, 0, 0);
    let mut link: Vec<String> = vec![];
    // lists: (ordered) for each open list; the kind the next item takes
    let mut lists: Vec<bool> = vec![];
    let mut quote = 0;
    let mut code: Option<(String, String)> = None;
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut cell: Option<String> = None;
    let flush = |cur: &mut Option<Block>, runs: &mut Vec<Run>, out: &mut Vec<Block>| {
        if let Some(mut b) = cur.take() {
            b.runs = Some(std::mem::take(runs));
            out.push(b);
        }
        runs.clear();
    };
    let start_item = |lists: &Vec<bool>, task: Option<bool>| -> Block {
        let kind = if task.is_some() { "check" } else if *lists.last().unwrap_or(&false) { "ordered" } else { "bullet" };
        let mut b = Block::of(kind, vec![]);
        b.indent = Some(lists.len().saturating_sub(1) as u32);
        if let Some(c) = task {
            b.checked = Some(c);
        }
        b
    };
    for ev in Parser::new_ext(src, opts) {
        let span = matches!(ev, Event::Code(_));
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                flush(&mut cur, &mut runs, &mut out);
                cur = Some(Block { level: Some((level as u8).min(3)), ..Block::of("heading", vec![]) });
            }
            Event::Start(Tag::Paragraph) => {
                if cur.as_ref().is_some_and(|b| matches!(b.kind.as_str(), "bullet" | "ordered" | "check")) && runs.is_empty() {
                    continue; // a list item's first paragraph
                }
                flush(&mut cur, &mut runs, &mut out);
                cur = Some(Block::of(if quote > 0 { "quote" } else { "paragraph" }, vec![]));
            }
            Event::End(TagEnd::Paragraph) | Event::End(TagEnd::Heading(_)) | Event::End(TagEnd::Item) => flush(&mut cur, &mut runs, &mut out),
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => quote -= 1,
            Event::Start(Tag::List(first)) => {
                flush(&mut cur, &mut runs, &mut out);
                lists.push(first.is_some());
            }
            Event::End(TagEnd::List(_)) => {
                flush(&mut cur, &mut runs, &mut out);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush(&mut cur, &mut runs, &mut out);
                cur = Some(start_item(&lists, None));
            }
            Event::TaskListMarker(c) => {
                if let Some(b) = cur.as_mut() {
                    let indent = b.indent;
                    *b = start_item(&lists, Some(c));
                    b.indent = indent;
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush(&mut cur, &mut runs, &mut out);
                let lang = match kind {
                    pulldown_cmark::CodeBlockKind::Fenced(l) => l.to_string(),
                    _ => String::new(),
                };
                code = Some((lang, String::new()));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((l, t)) = code.take() {
                    out.push(Block::code(t.trim_end_matches('\n'), &l));
                }
            }
            Event::Rule => {
                flush(&mut cur, &mut runs, &mut out);
                out.push(Block::divider());
            }
            Event::Start(Tag::Table(_)) => {
                flush(&mut cur, &mut runs, &mut out);
                table = Some(vec![]);
            }
            Event::End(TagEnd::Table) => {
                if let Some(t) = table.take() {
                    out.push(Block::table(t));
                }
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => {
                if let Some(t) = table.as_mut() {
                    t.push(vec![]);
                }
            }
            Event::Start(Tag::TableCell) => cell = Some(String::new()),
            Event::End(TagEnd::TableCell) => {
                if let (Some(t), Some(c)) = (table.as_mut(), cell.take())
                    && let Some(r) = t.last_mut()
                {
                    r.push(c);
                }
            }
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold -= 1,
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic -= 1,
            Event::Start(Tag::Strikethrough) => strike += 1,
            Event::End(TagEnd::Strikethrough) => strike -= 1,
            Event::Start(Tag::Link { dest_url, .. }) => link.push(dest_url.to_string()),
            Event::End(TagEnd::Link) => {
                link.pop();
            }
            Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) | Event::Html(t) => {
                if let Some((_, c)) = code.as_mut() {
                    c.push_str(&t);
                } else if let Some(c) = cell.as_mut() {
                    c.push_str(&t);
                } else {
                    if cur.is_none() {
                        cur = Some(Block::of(if quote > 0 { "quote" } else { "paragraph" }, vec![]));
                    }
                    let l = link.last().filter(|u| u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:")).cloned();
                    runs.push(Run { text: t.to_string(), bold: bold > 0, italic: italic > 0, strike: strike > 0, code: span, link: l, ..Default::default() });
                }
            }
            Event::SoftBreak if code.is_none() && cell.is_none() => runs.push(Run::plain(" ")),
            Event::HardBreak => runs.push(Run::plain("\n")),
            _ => {}
        }
    }
    flush(&mut cur, &mut runs, &mut out);
    out.into_iter().map(merge_runs).collect()
}

fn merge_runs(mut b: Block) -> Block {
    if let Some(rs) = b.runs.take() {
        let mut out: Vec<Run> = vec![];
        for r in rs {
            match out.last_mut() {
                Some(l) if (l.bold, l.italic, l.strike, l.code, &l.link) == (r.bold, r.italic, r.strike, r.code, &r.link) => l.text.push_str(&r.text),
                _ => out.push(r),
            }
        }
        b.runs = Some(out);
    }
    b
}
