#![cfg(feature = "ui")]
//! The rich text helpers' Rust half: every case of packages/contracts/ui/richtext-vectors.json gives the exact
//! JSON the TypeScript helpers give, whatever comes out is accepted by the validator, and the hostile
//! input cases of packages/sdk/typescript/test/ui-richtext.test.ts hold here too.
use ownwing::ui::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(rel)
}

fn doc(content: &Value) -> Value {
    json!({"version": 1, "body": {"type": "richtext", "content": content}})
}

fn accepted(content: &Value) -> Validation {
    validate_document(&doc(content))
}

fn html(input: &str) -> Value {
    html_to_richtext(input, &RichTextOptions::default())
}
fn md(input: &str) -> Value {
    markdown_to_richtext(input, &RichTextOptions::default())
}

fn no_problems(out: &Value) {
    let r = accepted(out);
    assert_eq!(r.errors, vec![], "errors");
    assert_eq!(r.warnings, vec![], "warnings");
}

#[test]
fn the_vectors_give_the_same_json() {
    let v: Value = serde_json::from_str(&fs::read_to_string(repo("packages/contracts/ui/richtext-vectors.json")).unwrap()).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let proxy: HashMap<String, String> = c.get("proxy").and_then(Value::as_object).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect()).unwrap_or_default();
        let lookup = |u: &str| proxy.get(u).cloned();
        let opts = RichTextOptions { proxy_image: Some(&lookup), max_nodes: None };
        let input = c["input"].as_str().unwrap();
        let out = match c["from"].as_str().unwrap() {
            "html" => html_to_richtext(input, &opts),
            "markdown" => markdown_to_richtext(input, &opts),
            other => panic!("{name}: from {other}"),
        };
        assert_eq!(out, c["expect"], "{name}");
        // whatever comes out, the schema and the validator accept it
        no_problems(&out);
    }
}

fn timed(what: &str, f: impl FnOnce() -> Value) -> Value {
    let t = Instant::now();
    let out = f();
    assert!(t.elapsed() < Duration::from_secs(30), "{what}: {:?}", t.elapsed());
    out
}

fn has_dangerous(s: &str) -> bool {
    let low = s.to_lowercase();
    ["<script", "<iframe", "javascript:", "onerror", "onclick", "onload", "expression(", "url(", "data:text", "vbscript:", "<style"].iter().any(|d| low.contains(d))
}

#[test]
fn never_lets_a_script_a_handler_or_a_bad_scheme_into_the_result() {
    let input = [
        r#"<script>alert(1)</script><img src=x onerror=alert(1)><a href="javascript:alert(1)" onclick="x()">a</a>"#,
        r#"<svg><script>alert(1)</script></svg><iframe src="javascript:alert(1)"></iframe><a href="&#x6A;avascript:alert(1)">b</a>"#,
        r#"<p style="background:url(javascript:alert(1))">c</p><a href="data:text/html;base64,PHNjcmlwdD4=">d</a><style>*{x:expression(alert(1))}</style>"#,
    ]
    .join("");
    let out = html(&input).to_string();
    assert!(!has_dangerous(&out), "{out}");
    assert!(!out.contains("\"link\""), "{out}");
}

#[test]
fn shows_raw_html_in_markdown_as_text() {
    let out = md("<script>alert(1)</script> [x](javascript:alert(1)) ![y](javascript:alert(1)) <img src=x onerror=alert(1)>");
    let s = out.to_string();
    assert!(!s.contains("\"link\""));
    assert!(!s.contains("\"image\""));
    assert_eq!(accepted(&out).errors, vec![]);
}

#[test]
fn accepts_links_only_to_http_https_and_mailto_without_credentials() {
    for bad in ["javascript:x", "JAVASCRIPT:x", " java\tscript:x", "data:text/html,x", "file:///etc/passwd", "ftp://x.example", "//x.example", "/x", "https://u:p@x.example", "https://", "https:x", "mailto:", "https://a\\@b", ""] {
        assert_eq!(safe_href(bad), None, "{bad:?}");
    }
    for good in ["https://example.com", "http://example.com/a?b#c", "mailto:a@example.com", "HTTPS://Example.com/x"] {
        assert!(safe_href(good).is_some(), "{good:?}");
    }
    assert_eq!(safe_href("HTTPS://Example.com/x").as_deref(), Some("https://Example.com/x"));
    // whitespace and control characters inside the scheme are ignored by browsers: they are removed first
    assert_eq!(safe_href("ht\ttps://exa\nmple.com").as_deref(), Some("https://example.com"));
    assert_eq!(safe_href("java\u{0}script:alert(1)"), None);
}

#[test]
fn reads_only_hex_colours_and_not_the_near_black_and_near_white_ones() {
    assert_eq!(safe_color("#336699").as_deref(), Some("#336699"));
    assert_eq!(safe_color("#369").as_deref(), Some("#336699"));
    assert_eq!(safe_color(" #c00 !important").as_deref(), Some("#CC0000"));
    for bad in ["red", "rgb(1,2,3)", "url(x)", "expression(x)", "#12", "#GGGGGG", "#336699; background:red", "#000", "#FFFFFF", "#111111", "#F0F0F0", "", "!important"] {
        assert_eq!(safe_color(bad), None, "{bad:?}");
    }
}

#[test]
fn decodes_a_short_list_of_entities() {
    assert_eq!(decode_entities("&amp; &lt;&gt; &#65;&#x42; &unknown; &#0; &#xD800; &#1114112; &#12345678; &a;"), "& <> AB &unknown;    &#12345678; &a;");
    assert_eq!(decode_entities("no entity & here &"), "no entity & here &");
}

#[test]
fn survives_huge_nesting_without_recursion_or_a_blow_up() {
    let htmls = [
        "<div>".repeat(200_000) + "x",
        "<blockquote>".repeat(100_000) + "x",
        "<ul><li>".repeat(100_000) + "x",
        "<table><tr><td>".repeat(100_000) + "x",
        "<b>".repeat(300_000) + "x",
        "<a href='https://e.example'>".repeat(100_000) + "x",
        "<span ".repeat(100_000),
        "<p>".repeat(100_000),
        "<!--".repeat(10_000),
    ];
    for h in &htmls {
        let out = timed("html", || html(h));
        assert_eq!(accepted(&out).errors, vec![]);
    }
    let mds = [
        ">".repeat(100_000),
        "- ".repeat(50_000),
        "*a ".repeat(100_000),
        "[".repeat(100_000),
        "[a](".repeat(50_000),
        "`".repeat(100_000),
        "_".repeat(100_001) + "x",
        "**".repeat(100_000),
        "![](/a.png)".repeat(5000),
        "[a](<".repeat(50_000),
        "- a\n".to_string() + &"\n".repeat(200_000) + "  b",
    ];
    for m in &mds {
        let out = timed("markdown", || md(m));
        assert_eq!(accepted(&out).errors, vec![]);
    }
}

#[test]
fn caps_the_nodes_a_huge_input_and_each_text() {
    let many = html(&"<p>x</p>".repeat(5000));
    assert_eq!(many["blocks"].as_array().unwrap().len(), 1000);
    assert_eq!(accepted(&many).errors, vec![]);
    let big = timed("big", || html(&format!("<p>{}</p>", "word ".repeat(2_000_000))));
    assert_eq!(accepted(&big).errors, vec![]);
    let long = html(&format!("<p>{}</p>", "a".repeat(300_000)));
    assert_eq!(accepted(&long).errors, vec![]);
    let two = html_to_richtext("<p>a</p><p>b</p>", &RichTextOptions { proxy_image: None, max_nodes: Some(2) });
    assert_eq!(two["blocks"].as_array().unwrap().len(), 1);
    let big_md = timed("big markdown", || md(&"word ".repeat(2_000_000)));
    assert_eq!(accepted(&big_md).errors, vec![]);
}

#[test]
fn drops_what_it_cant_parse_and_a_tag_cut_off_by_the_end() {
    assert_eq!(html("<p>a</p><img src='/a.png' alt="), json!({"blocks": [{"type": "paragraph", "inline": ["a"]}]}));
    assert_eq!(html(""), json!({"blocks": []}));
    assert_eq!(md(""), json!({"blocks": []}));
    // odd bytes never panic
    for s in ["<", "</", "<a", "<a href", "<a href=\"", "&", "&#", "&#x;", "<!--", "<!", "<?", "<p>\u{1F600}</p>", "\u{0}\u{1}\u{2}"] {
        let _ = html(s);
        let _ = md(s);
    }
}

#[test]
fn refuses_a_result_the_validator_would_refuse_in_a_document() {
    let bad = |c: Value| assert!(!accepted(&c).errors.is_empty(), "{c}");
    bad(json!({"blocks": [{"type": "paragraph", "inline": [{"type": "link", "href": "javascript:alert(1)", "inline": ["x"]}]}]}));
    bad(json!({"blocks": [{"type": "image", "src": "https://x.example/a.png", "alt": "a"}]}));
    bad(json!({"blocks": [{"type": "image", "src": "/a.png"}]}));
    bad(json!({"blocks": [{"type": "paragraph", "inline": [{"type": "text", "text": "x", "color": "url(x)"}]}]}));
    bad(json!({"blocks": [{"type": "script"}]}));
    // text that starts with = is text, not an expression
    assert_eq!(accepted(&json!({"blocks": [{"type": "paragraph", "inline": ["=1 +"]}]})).errors, vec![]);
}

fn quotes(depth: usize) -> Value {
    let mut b = json!({"type": "paragraph", "inline": ["x"]});
    for _ in 0..depth {
        b = json!({"type": "quote", "blocks": [b]});
    }
    json!({"blocks": [b]})
}

#[test]
fn the_limits_the_schema_cant_say() {
    assert_eq!(accepted(&quotes(6)).errors, vec![]);
    let r = accepted(&quotes(12));
    assert!(r.errors.iter().any(|p| p.message.contains("nested deeper than 8")), "{:?}", r.errors);
    let images: Vec<Value> = (0..51).map(|i| json!({"type": "image", "src": format!("/a/{i}.png"), "decorative": true})).collect();
    let r = accepted(&json!({"blocks": images}));
    assert!(r.errors.iter().any(|p| p.message.contains("more than 50 images")), "{:?}", r.errors);
    let many: Vec<Value> = (0..2001).map(|_| json!({"type": "divider"})).collect();
    let r = accepted(&json!({"blocks": many}));
    assert!(r.errors.iter().any(|p| p.message.contains("more than 2000 rich text nodes")), "{:?}", r.errors);
    let big = "a".repeat(210 * 1024);
    let r = accepted(&json!({"blocks": [{"type": "paragraph", "inline": [big]}]}));
    assert!(r.errors.iter().any(|p| p.message.contains("larger than")), "{:?}", r.errors);
    let r = accepted(&json!({"blocks": [{"type": "image", "src": "data:image/png;base64,@@@", "alt": "x"}]}));
    assert!(!r.errors.is_empty());
}
