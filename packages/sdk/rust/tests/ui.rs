#![cfg(feature = "ui")]
//! The adaptive UI's Rust half: every example validates, the validator refuses what the TypeScript
//! one refuses (the cases of packages/sdk/typescript/test/ui-validate.test.ts), the builders make valid
//! documents, and the copies of the schema and the helper table are current.
use ownwing::ui::*;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(rel)
}

fn doc(body: Value) -> Value {
    json!({ "version": 1, "body": body })
}

fn doc_with(body: Value, extra: Value) -> Value {
    let mut d = doc(body);
    for (k, v) in extra.as_object().unwrap() {
        d[k] = v.clone();
    }
    d
}

#[test]
fn the_copies_are_current() {
    let same = |a: &str, b: &str| {
        assert_eq!(
            fs::read_to_string(repo(a)).unwrap(),
            fs::read_to_string(repo(b)).unwrap(),
            "{a} differs from {b}: cp {b} {a}"
        );
    };
    same("packages/sdk/rust/src/ui/schema.json", "packages/contracts/ui/schema.json");
    same("packages/sdk/rust/src/ui/helpers.json", "packages/contracts/ui/helpers.json");
}

#[test]
fn the_schemas_patterns_work_and_the_helpers_are_known() {
    // a string that fits each pattern is accepted and one that doesn't is refused (the matcher panics on a construct it doesn't know)
    let ok = validate_document(&json!({ "version": 1, "body": { "type": "text", "text": "x", "color": "#12ABef", "id": "a_1" } }));
    assert!(ok.ok, "{:?}", ok.errors);
    for (k, v) in [("color", "#12AB"), ("id", "A1")] {
        let bad = validate_document(&json!({ "version": 1, "body": { "type": "text", "text": "x", k: v } }));
        assert!(bad.errors.iter().any(|e| e.message.contains("match")), "{k}: {:?}", bad.errors);
    }
    assert!(helper_names().contains(&"formatDate"));
}

#[test]
fn the_examples_validate_without_errors_or_warnings() {
    let dir = repo("packages/contracts/ui/examples");
    let mut seen = 0;
    for e in fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let d: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        // the accessory example is a document of its own kind (README § 2.1)
        let v = if path.file_name().is_some_and(|n| n == "accessory.json") { validate_accessory(&d) } else { validate_document(&d) };
        assert!(v.errors.is_empty(), "{}: {:?}", path.display(), v.errors);
        assert!(v.warnings.is_empty(), "{}: {:?}", path.display(), v.warnings);
        seen += 1;
    }
    assert!(seen >= 20, "found {seen} examples");
}

#[test]
fn it_refuses_what_the_typescript_validator_refuses() {
    let bad: Vec<(&str, Value, &str)> = vec![
        ("no version", json!({ "body": { "type": "spacer" } }), "needs version"),
        ("an unknown block", doc(json!({ "type": "carousel" })), "must be one of"),
        ("a property a block doesn't have", doc(json!({ "type": "text", "text": "x", "colour": "red" })), "isn't a property here"),
        ("a missing required property", doc(json!({ "type": "text" })), "needs text"),
        ("a colour that isn't a token", doc(json!({ "type": "text", "text": "x", "color": "fuchsia" })), "isn't"),
        ("an unknown action", doc(json!({ "type": "button", "label": "Go", "action": { "do": "eval" } })), "must be one of"),
        ("an action's unknown property", doc(json!({ "type": "button", "label": "Go", "action": { "do": "back", "to": "/" } })), "isn't a property here"),
        ("an expression that doesn't parse", doc(json!({ "type": "text", "text": "=1 +" })), "doesn't parse"),
        ("an unknown helper", doc(json!({ "type": "text", "text": "=shout('x')" })), "no helper named shout"),
        ("a helper with too few values", doc(json!({ "type": "text", "text": "=len()" })), "takes"),
        ("a function where none goes", doc(json!({ "type": "text", "text": "=len(x => x)" })), "takes no function"),
        ("chained comparisons", doc(json!({ "type": "text", "text": "=1 < 2 < 3" })), "don't chain"),
        ("an image without alt", doc(json!({ "type": "image", "src": "/a.png" })), "needs alt"),
        ("a tappable shape without a label", doc(json!({ "type": "shape", "shape": "circle", "onTap": { "do": "back" } })), "a11y.label"),
        ("the same id twice", doc(json!({ "type": "vstack", "children": [{ "type": "spacer", "id": "a" }, { "type": "divider", "id": "a" }] })), "also at"),
        ("refreshing a source that isn't there", doc(json!({ "type": "button", "label": "Go", "action": { "do": "refresh", "sources": ["nope"] } })), "no data source named nope"),
        ("a repeat without a key", doc(json!({ "type": "repeat", "items": "=[1]", "template": { "type": "spacer" } })), "needs key"),
        ("a newer version", json!({ "version": 2, "body": { "type": "spacer" } }), "newer version"),
        ("a sheet nobody can close", doc(json!({ "type": "sheet", "presented": "=true", "body": { "type": "spacer" } })), "needs onDismiss"),
        ("an http path that isn't one", doc(json!({ "type": "button", "label": "Go", "action": { "do": "http", "path": "https://elsewhere.example.com/x" } })), "matching ^/"),
        ("an open that isn't https", doc(json!({ "type": "button", "label": "Go", "action": { "do": "open", "url": "javascript:alert(1)" } })), "isn't"),
        ("a source with neither url nor value", doc_with(json!({ "type": "spacer" }), json!({ "data": { "x": { "select": "a" } } })), "needs url or value"),
        // revision 2: timer, document, table, richtext and gradients
        ("a timer with since and until", doc(json!({ "type": "timer", "since": 1, "until": 2 })), "not both"),
        ("a timer with neither", doc(json!({ "type": "timer", "running": true })), "needs since or until"),
        ("a document without a title", doc(json!({ "type": "document", "src": "/a.pdf", "kind": "pdf" })), "needs title"),
        ("a document of an unknown kind", doc(json!({ "type": "document", "src": "/a.doc", "kind": "word", "title": "A" })), "must be one of"),
        ("a table with a column id twice", doc(json!({ "type": "table", "id": "t", "rows": "=[]", "key": "=item", "columns": [{ "id": "a", "title": "A", "value": "=1" }, { "id": "a", "title": "B", "value": "=2" }] })), "used twice"),
        ("a table with a selection and a row tap", doc_with(json!({ "type": "table", "id": "t", "rows": "=[]", "key": "=item", "columns": [{ "id": "a", "title": "A", "value": "=1" }], "selection": "multi", "selected": "s", "onRowTap": { "do": "back" } }), json!({ "state": { "s": [] } })), "uses a tap to select"),
        ("a selection without selected", doc(json!({ "type": "table", "id": "t", "rows": "=[]", "key": "=item", "columns": [{ "id": "a", "title": "A", "value": "=1" }], "selection": "single" })), "needs selected"),
        ("a footer for a column that isn't there", doc(json!({ "type": "table", "id": "t", "rows": "=[]", "key": "=item", "columns": [{ "id": "a", "title": "A", "value": "=1" }], "footer": { "cells": { "b": "=1" } } })), "no column with the id b"),
        ("a currency column without a currency", doc(json!({ "type": "table", "id": "t", "rows": "=[]", "key": "=item", "columns": [{ "id": "a", "title": "A", "value": "=1", "format": "currency" }] })), "needs currency"),
        ("a gradient whose stops go backwards", doc(json!({ "type": "spacer", "background": { "gradient": { "kind": "linear", "stops": [{ "color": "red", "at": 0.8 }, { "color": "blue", "at": 0.2 }] } } })), "in order of at"),
        ("a gradient of one stop", doc(json!({ "type": "spacer", "background": { "gradient": { "kind": "linear", "stops": [{ "color": "red", "at": 0 }] } } })), "fewer than 2"),
        ("a radial gradient with an angle", doc(json!({ "type": "spacer", "background": { "gradient": { "kind": "radial", "angle": 90, "stops": [{ "color": "red", "at": 0 }, { "color": "blue", "at": 1 }] } } })), "isn't a property here"),
        ("rich text with a javascript link", doc(json!({ "type": "richtext", "content": { "blocks": [{ "type": "paragraph", "inline": [{ "type": "link", "href": "javascript:alert(1)", "inline": ["x"] }] }] } })), "match"),
        ("rich text with an image without alt", doc(json!({ "type": "richtext", "content": { "blocks": [{ "type": "image", "src": "/a.png" }] } })), "needs alt"),
        ("rich text with a block nobody knows", doc(json!({ "type": "richtext", "content": { "blocks": [{ "type": "html", "html": "<b>x</b>" }] } })), "must be one of"),
    ];
    for (what, d, message) in bad {
        let v = validate_document(&d);
        assert!(!v.ok, "{what}: accepted");
        let all: Vec<&str> = v.errors.iter().map(|e| e.message.as_str()).collect();
        assert!(all.iter().any(|m| m.contains(message)), "{what}: {all:?} lacks {message:?}");
    }
}

#[test]
fn it_puts_each_error_where_it_is() {
    let v = validate_document(&doc(json!({ "type": "vstack", "children": [{ "type": "text", "text": "ok" }, { "type": "text", "text": "x", "weight": "heavy" }] })));
    assert_eq!(v.errors[0].path, "/body/children/1/weight");
}

#[test]
fn it_enforces_the_limits() {
    let big = doc_with(json!({ "type": "text", "text": "x" }), json!({ "state": { "big": "y".repeat(600 * 1024) } }));
    assert!(validate_document(&big).errors[0].message.contains("larger than"));
    let mut n = json!({ "type": "spacer" });
    for _ in 0..50 {
        n = json!({ "type": "vstack", "children": [n] });
    }
    assert!(validate_document(&doc(n)).errors.iter().any(|e| e.message == "blocks nested deeper than 48"));
    let long = format!("={}", "1+".repeat(2100));
    assert!(validate_document(&doc(json!({ "type": "text", "text": long }))).errors.iter().any(|e| e.message.contains("longer than 4000")));
}

#[test]
fn it_warns_about_names_nothing_declares() {
    let v = validate_document(&doc(json!({ "type": "text", "text": "=nobody.name" })));
    assert!(v.ok);
    assert!(v.warnings[0].message.contains("reads nobody"));
    let w = validate_document(&doc(json!({ "type": "button", "label": "Go", "action": { "do": "set", "state": "x", "value": 1 } })));
    assert!(w.warnings[0].message.contains("doesn't declare"));
    let c = validate_document(&doc(json!({ "type": "chart", "kind": "line", "data": "=[]", "y": "=item" })));
    assert!(c.warnings[0].message.contains("a11y.label"));
}

#[test]
fn it_knows_a_repeats_names_inside_it_not_outside() {
    let inside = doc(json!({ "type": "repeat", "items": "=[1]", "as": "n", "key": "=n", "template": { "type": "text", "text": "=str(n)" } }));
    assert!(validate_document(&inside).warnings.is_empty());
    let outside = doc(json!({ "type": "vstack", "children": [inside["body"].clone(), { "type": "text", "text": "=str(n)" }] }));
    let paths: Vec<String> = validate_document(&outside).warnings.into_iter().map(|w| w.path).collect();
    assert_eq!(paths, ["/body/children/1/text"]);
}

#[test]
fn lambdas_and_maps_parse() {
    for src in ["=map(data.xs, x => x.n * 2)", "=groupBy(data.t, (t, i) => if(t.due == null, '', date(t.due)))", "={a: 1, 'b': [1, 2,]}", "=state.x ?? 'none'", "=not state.a and state.b || state.c"] {
        let v = validate_document(&doc_with(json!({ "type": "text", "text": src }), json!({ "state": { "x": 1, "a": 1, "b": 1, "c": 1 }, "data": { "xs": { "value": [] }, "t": { "value": [] } } })));
        assert!(v.ok && v.warnings.is_empty(), "{src}: {v:?}");
    }
}

#[test]
fn the_builders_make_a_valid_document() {
    let screen = ScreenDocument::new(list([section([
        repeat(
            "data.links",
            "link.id",
            row("=link.title")
                .with("subtitle", "=link.url")
                .on_tap(navigate("='/api/ui/links/' + link.id"))
                .with("swipe", vec![with_key(swipe_action("Delete", confirm("Delete?", vec![http("='/api/links/' + link.id").with("method", "DELETE").with("refresh", vec!["links"])])), "role", "destructive")]),
        )
        .with("as", "link"),
        form("f", [field("text", "Title").name("title").required(true), field("url", "Address").name("url")]).submit(submit("Save", http("/api/links").with("body", json!({ "title": "=form.title" })))),
        tabs([tab("a", "A", "home", empty("Nothing")), tab("b", "B", "settings", progress())]),
        chart("line", "data.links", "item.n").a11y_label("Bookmarks per day"),
        text("Hi").style("title").grow(1).padding("lg").id("hi"),
        image("/a.png", "A picture"),
        switch("state.mode", [("a", spacer())]).default(divider()),
        button("Go", vec![haptic("success"), toast("Done"), back()]),
        menu_button("More", [menu_item("Copy", copy("x")), menu_item("Open", open("https://example.com"))]),
        sheet("state.open", vstack([text("In")]), set_state("open", false)),
        alert("state.alert", "Sure?", set_state("alert", false)),
        segmented("mode", [option("a", "A"), option("b", "B")]),
        if_then("state.open", media("video", "/v.mp4")),
        scroll([map().pins("=data.links").lat("=item.lat").lon("=item.lon"), shape("circle"), icon("add"), path("M0 0L10 10", 10.0, 10.0), grid([zstack([overlay([spacer()]), absolute([])])]), hstack([detail().with("fields", vec![field_row("A", "b")])])]),
        button("More", more("links")),
    ])]))
    .title("Bookmarks")
    .large_title(true)
    .state("mode", "a")
    .state("open", false)
    .state("alert", false)
    .data("links", source("/api/links"))
    .search("q", "Search")
    .state("q", "")
    .toolbar_item(toolbar_item("add", "Add", "add", navigate("/api/ui/links/new").with("present", "sheet")))
    .events("/api/ui/events")
    .on_appear(refresh(["links"]))
    .cache(true);
    let v = screen.validate();
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    let back: ScreenDocument = serde_json::from_str(&screen.to_json()).unwrap();
    assert_eq!(back, screen);
    assert_eq!(screen.to_value()["body"]["type"], "list");
}

#[test]
fn the_builders_keep_the_validator_honest() {
    let v = ScreenDocument::new(vstack([image("/a.png", "x").with("colour", "red")])).validate();
    assert!(v.errors.iter().any(|e| e.message.contains("isn't a property here")));
    assert_eq!(expr("state.a"), "=state.a");
    assert_eq!(expr("=state.a"), "=state.a");
}

#[test]
fn the_schema_agrees_with_the_fill_vectors() {
    // packages/contracts/ui/vectors.json `fills.valid`: every fill that isn't an expression is accepted or refused as the vectors say
    let v: Value = serde_json::from_str(&fs::read_to_string(repo("packages/contracts/ui/vectors.json")).unwrap()).unwrap();
    let cases = v["fills"]["valid"].as_array().unwrap();
    assert!(cases.len() >= 40);
    for c in cases {
        if c["fill"].to_string().contains("\"=") {
            continue;
        }
        let r = validate_document(&doc(json!({ "type": "shape", "shape": "rect", "fill": c["fill"] })));
        assert_eq!(r.ok, c["ok"].as_bool().unwrap(), "{}: {:?}", c["name"], r.errors);
    }
}

#[test]
fn the_revision_2_builders_make_valid_documents() {
    let screen = ScreenDocument::new(vstack([
        timer_since("=data.t.start").running("=data.t.running").format("hms").a11y_label("Work"),
        timer_until("=data.t.end").format("ms").a11y_label("Break"),
        document("/api/invoice.pdf", "pdf", "Invoice").height("fit").page("page"),
        table("data.rows", "item.id", [with_key(column("a", "A", "item.a"), "sortable", true)]).id("t").sort("sort"),
        richtext(html_to_richtext("<p>Hi <b>there</b></p>", &RichTextOptions::default())),
        shape("rect").fill(linear_gradient(90.0, [gradient_stop("accent", 0.0), gradient_stop("indigo", 1.0)])),
        vstack([]).background(with_gradient(radial_gradient([gradient_stop("red", 0.0), gradient_stop("blue", 1.0)]), "radius", 1)),
    ]))
    .state("sort", json!({ "by": null }))
    .state("page", json!(1));
    let v = screen.validate();
    assert!(v.ok, "{:?}", v.errors);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
}
