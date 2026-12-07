#![cfg(feature = "ui")]
//! Revision 3 (packages/contracts/ui/README.md): the shortcut parser, pattern fills and their ink, the new helpers' syntax
//! (the Rust half only parses expressions), the validator's rules and the builders. The vectors are the TypeScript
//! SDK's: `shortcuts` and `fills.patterns` in packages/contracts/ui/vectors.json.
use ownwing::ui::*;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(rel)
}
fn vectors() -> Value {
    serde_json::from_str(&fs::read_to_string(repo("packages/contracts/ui/vectors.json")).unwrap()).unwrap()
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
fn errors(d: &Value) -> String {
    validate_document(d).errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n")
}
fn warnings(d: &Value) -> String {
    validate_document(d).warnings.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n")
}

#[test]
fn it_says_its_revision() {
    assert_eq!(SPEC_REVISION, 4);
}

#[test]
fn shortcuts_follow_the_vectors() {
    let v = vectors();
    let cases = v["shortcuts"]["cases"].as_array().unwrap();
    assert!(cases.len() > 100);
    let mut reasons = std::collections::HashSet::new();
    for c in cases {
        let input = c["input"].as_str().unwrap();
        match (c["canonical"].as_str(), c["refused"].as_str()) {
            (Some(canon), None) => {
                let s = parse_shortcut(input).unwrap_or_else(|e| panic!("{input:?}: {e:?}"));
                assert_eq!(s.canonical, canon, "{input:?}");
                assert_eq!(s.bare, c["bare"].as_bool().unwrap(), "{input:?}");
                assert_eq!(normalize_shortcut(canon).as_deref(), Some(canon), "{canon:?} is a fixed point");
            }
            (None, Some(why)) => {
                let (got, _) = parse_shortcut(input).expect_err(input);
                assert_eq!(got.as_str(), why, "{input:?}");
                assert_eq!(normalize_shortcut(input), None);
                reasons.insert(why.to_string());
            }
            _ => panic!("{input:?}: a case has a canonical form or a refusal"),
        }
    }
    assert_eq!(reasons.len(), 4);
    assert_eq!(REFUSED_SHORTCUTS.len(), 26);
}

#[test]
fn pattern_fills_follow_the_vectors() {
    let v = vectors();
    let p = &v["fills"]["patterns"];
    let valid = p["valid"].as_array().unwrap();
    assert!(valid.len() >= 40);
    for c in valid {
        let name = c["name"].as_str().unwrap();
        assert_eq!(check_fill(&c["fill"]).is_ok(), c["ok"].as_bool().unwrap(), "{name}");
        // the schema and the validator say the same of every fill that isn't an expression
        if !c["fill"].to_string().contains("\"=") {
            let r = validate_document(&doc(json!({ "type": "shape", "shape": "rect", "fill": c["fill"] })));
            assert_eq!(r.ok, c["ok"].as_bool().unwrap(), "{name}: {:?}", r.errors);
            let r = validate_document(&doc(json!({ "type": "vstack", "background": c["fill"] })));
            assert_eq!(r.ok, c["ok"].as_bool().unwrap(), "{name} as a background: {:?}", r.errors);
        }
    }
    for c in p["ink"].as_array().unwrap() {
        let scheme = c["scheme"].as_str().unwrap();
        let tokens = &v["fills"]["tokens"][scheme];
        let resolve = |s: &str| parse_hex(s).or_else(|| tokens[s].as_str().and_then(parse_hex));
        let surface = parse_hex(tokens["surface"].as_str().unwrap()).unwrap();
        let l = fill_luminance(&c["fill"], &resolve, surface).unwrap();
        assert!((l - c["luminance"].as_f64().unwrap()).abs() < 0.0001, "{} ({scheme}): {l}", c["name"]);
        assert_eq!(ink_on(&c["fill"], &resolve, surface), c["ink"].as_str(), "{}", c["name"]);
    }
}

#[test]
fn the_fills_of_revision_2_still_follow_theirs() {
    let v = vectors();
    for c in v["fills"]["valid"].as_array().unwrap() {
        assert_eq!(check_fill(&c["fill"]).is_ok(), c["ok"].as_bool().unwrap(), "{}", c["name"]);
    }
    for c in v["fills"]["ink"].as_array().unwrap() {
        let scheme = c["scheme"].as_str().unwrap();
        let tokens = &v["fills"]["tokens"][scheme];
        let resolve = |s: &str| parse_hex(s).or_else(|| tokens[s].as_str().and_then(parse_hex));
        let surface = parse_hex(tokens["surface"].as_str().unwrap()).unwrap();
        let l = fill_luminance(&c["fill"], &resolve, surface).unwrap();
        assert!((l - c["luminance"].as_f64().unwrap()).abs() < 0.0001, "{}: {l}", c["name"]);
        assert_eq!(ink_on(&c["fill"], &resolve, surface), c["ink"].as_str(), "{}", c["name"]);
    }
}

#[test]
fn the_new_helpers_parse_as_the_vectors_say() {
    // this crate only parses expressions: every vector parses (its helpers exist, with their arity), and the ones that must not, don't
    let v = vectors();
    let mut n = 0;
    for part in ["math", "parsing"] {
        for c in v[part]["cases"].as_array().unwrap() {
            let src = c["expr"].as_str().unwrap();
            let parsed = parse_expression(src);
            if c.get("error").and_then(Value::as_str) == Some("parse") {
                assert!(parsed.is_err(), "{src}: should not parse");
            } else {
                assert!(parsed.is_ok(), "{src}: {:?}", parsed.err());
            }
            n += 1;
        }
    }
    assert!(n > 300);
    for h in ["sqrt", "sin", "cos", "atan2", "pi", "parseNumber", "parseDuration", "urlEncode"] {
        assert!(helper_names().contains(&h), "{h}");
    }
}

#[test]
fn paths_with_arcs_parse() {
    for ok in ["M10 80 A 45 45, 0, 0, 0, 125 125 L 125 80 Z", "M0 0a1 1 0 01.5.5", "M0 0 a5 5 0 1 1 10 0 a5 5 0 1 1-10 0z", "M1,2L3,4H5V6C1 2 3 4 5 6Q1 2 3 4Z", "m1e1 2.5E-1l-1 -2"] {
        assert_eq!(path_problem(ok), None, "{ok}");
    }
    for (bad, why) in [("", "is empty"), ("M0 0 X1 1", "unknown command"), ("M0 0 A5 5 0 0 1 10", "bad number"), ("M0 0 A5 5 0 2 1 10 10", "bad arc flag"), ("L0 0", "must start with M"), ("M0", "bad number"), ("M0 0 L", "needs 2 numbers")] {
        assert!(path_problem(bad).is_some_and(|p| p.contains(why)), "{bad}: {:?}", path_problem(bad));
    }
}

#[test]
fn it_refuses_what_the_typescript_validator_refuses_in_revision_3() {
    let t = json!({ "type": "text", "text": "x" });
    let btn = |extra: Value| {
        let mut b = json!({ "type": "button", "label": "Go", "action": { "do": "back" } });
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        b
    };
    let bad: Vec<(&str, Value, &str)> = vec![
        ("a gauge without a value", doc(json!({ "type": "chart", "kind": "gauge", "a11y": { "label": "g" } })), "needs value"),
        ("a gauge whose min isn't below its max", doc(json!({ "type": "chart", "kind": "gauge", "value": "=1", "min": 5, "max": 5, "a11y": { "label": "g" } })), "min is below its max"),
        ("a gauge with a min above the default max", doc(json!({ "type": "chart", "kind": "gauge", "value": "=1", "min": 2, "a11y": { "label": "g" } })), "min is below its max"),
        ("a line chart without data", doc(json!({ "type": "chart", "kind": "line", "y": "=1", "a11y": { "label": "g" } })), "needs data"),
        ("a gauge with an arc of 200", doc(json!({ "type": "chart", "kind": "gauge", "value": "=1", "arc": 200 })), "must be one of 180, 270, 360"),
        ("a donut with a hole of 0.95", doc(json!({ "type": "chart", "kind": "donut", "data": "=[]", "y": "=1", "innerRadius": 0.95 })), "above 0.9"),
        ("a pattern gap of 1", doc(json!({ "type": "shape", "shape": "rect", "fill": pattern_fill("stripes", "accent") })).clone(), ""),
        ("a pattern gap below 2", doc(json!({ "type": "shape", "shape": "rect", "fill": with_pattern(pattern_fill("stripes", "accent"), "gap", 1) })), "below 2"),
        ("a pattern gap of 65", doc(json!({ "type": "shape", "shape": "rect", "fill": with_pattern(pattern_fill("stripes", "accent"), "gap", 65) })), "above 64"),
        ("a pattern width above its gap", doc(json!({ "type": "shape", "shape": "rect", "fill": with_pattern(with_pattern(pattern_fill("stripes", "accent"), "gap", 4), "width", 5) })), "at most its gap (4)"),
        ("a pattern width above the default gap", doc(json!({ "type": "vstack", "background": with_pattern(pattern_fill("grid", "accent"), "width", 7) })), "at most its gap (6)"),
        ("a pattern of an unknown kind", doc(json!({ "type": "shape", "shape": "rect", "fill": { "pattern": { "kind": "waves", "color": "red" } } })), "must be one of"),
        ("tabs with 13 entries", doc(json!({ "type": "tabs", "tabs": (0..13).map(|i| json!({ "id": format!("t{i}"), "label": "T", "icon": "home", "body": t })).collect::<Vec<_>>() })), "more than 12"),
        ("a tokens field with maxItems 0", doc_with(json!({ "type": "field", "kind": "tokens", "label": "To", "bind": "x", "maxItems": 0 }), json!({ "state": { "x": [] } })), "below 1"),
        ("a tokens field with maxItems 101", doc_with(json!({ "type": "field", "kind": "tokens", "label": "To", "bind": "x", "maxItems": 101 }), json!({ "state": { "x": [] } })), "above 100"),
        ("a picker with neither options nor optionsFrom", doc_with(json!({ "type": "field", "kind": "picker", "label": "P", "bind": "x" }), json!({ "state": { "x": "" } })), "needs options or optionsFrom"),
        ("a picker with both", doc_with(json!({ "type": "field", "kind": "picker", "label": "P", "bind": "x", "options": [], "optionsFrom": { "source": "s", "value": "=item.id", "label": "=item.n" } }), json!({ "state": { "x": "" }, "data": { "s": { "value": [] } } })), "not both"),
        ("an optionsFrom that names no source", doc_with(json!({ "type": "field", "kind": "picker", "label": "P", "bind": "x", "optionsFrom": { "source": "nope", "value": "=item.id", "label": "=item.n" } }), json!({ "state": { "x": "" } })), "no data source named nope"),
        ("a toast shorter than 2 s", doc(btn(json!({ "action": { "do": "toast", "message": "x", "duration": 1000 } }))), "below 2000"),
        ("a toast longer than 10 s", doc(btn(json!({ "action": { "do": "toast", "message": "x", "duration": 10001 } }))), "above 10000"),
        ("a toast action without a label", doc(btn(json!({ "action": { "do": "toast", "message": "x", "action": { "action": { "do": "back" } } } }))), "needs label"),
        ("a path with a bad command", doc(json!({ "type": "path", "d": "M0 0 X1 1", "viewBox": [10, 10] })), "unknown command"),
        ("a path arc missing numbers", doc(json!({ "type": "path", "d": "M0 0 A5 5 0 0 1 10", "viewBox": [10, 10] })), "bad number"),
        ("a path arc with a flag of 2", doc(json!({ "type": "path", "d": "M0 0 A5 5 0 2 1 10 10", "viewBox": [10, 10] })), "bad arc flag"),
        ("a path that doesn't start with M", doc(json!({ "type": "path", "d": "L0 0", "viewBox": [10, 10] })), "must start with M"),
        ("a refused shortcut", doc(btn(json!({ "shortcut": "mod+c" }))), "refused"),
        ("a shortcut that isn't one", doc(btn(json!({ "shortcut": "mod+" }))), "refused"),
        ("a shortcut twice", doc(json!({ "type": "vstack", "children": [btn(json!({ "shortcut": "mod+k" })), btn(json!({ "shortcut": "Mod+K" }))] })), "also at"),
        ("a shortcut twice between a button and the document", doc_with(btn(json!({ "shortcut": "mod+k" })), json!({ "shortcuts": [{ "keys": "mod+k", "action": { "do": "back" }, "label": "Back" }] })), "also at"),
        ("a refused document shortcut", doc_with(t.clone(), json!({ "shortcuts": [{ "keys": "escape", "action": { "do": "back" }, "label": "Close" }] })), "refused"),
        ("a toolbar item with a refused shortcut", doc_with(t.clone(), json!({ "toolbar": [{ "label": "Go", "action": { "do": "back" }, "shortcut": "f5" }] })), "refused"),
        ("a menu item with a bad shortcut", doc_with(t.clone(), json!({ "toolbar": [{ "label": "More", "menu": [{ "label": "Go", "action": { "do": "back" }, "shortcut": "cmd+k" }] }] })), "refused"),
        ("a persist key the state doesn't declare", doc_with(t.clone(), json!({ "persist": { "accent": "app" } })), "doesn't declare"),
        ("a persist scope that isn't one", doc_with(t.clone(), json!({ "state": { "a": 1 }, "persist": { "a": "device" } })), "must be one of"),
        ("a persisted key bound to a secret field", doc_with(json!({ "type": "field", "kind": "secret", "label": "Key", "bind": "key" }), json!({ "state": { "key": "" }, "persist": { "key": "screen" } })), "never persisted"),
        ("capture of a field that isn't there", doc(btn(json!({ "action": capture("receipt.photo").to_value() }))), "names no photo field"),
        ("capture of a field that isn't a photo", doc(form("receipt", [field("text", "N").name("photo"), button("Snap", capture("receipt.photo"))]).to_value()), "names no photo field"),
        ("a toolbar badge of four characters", doc_with(t.clone(), json!({ "toolbar": [{ "label": "Inbox", "action": { "do": "back" }, "badge": "1234" }] })), "isn't"),
        ("a count without a value", doc(json!({ "type": "text", "text": "0", "count": {} })), "needs value"),
        ("a count duration of 3000", doc(json!({ "type": "text", "text": "0", "count": { "value": "=1", "duration": 3000 } })), "above 2000"),
        ("a download without a path", doc(btn(json!({ "action": { "do": "download" } }))), "needs path"),
        ("a download with a bad mode", doc(btn(json!({ "action": { "do": "download", "path": "/api/x", "mode": "open" } }))), "must be one of"),
        ("a secret field with autocomplete email", doc_with(json!({ "type": "field", "kind": "secret", "label": "K", "bind": "k", "autocomplete": "email" }), json!({ "state": { "k": "" } })), "must be one of"),
        ("a photo field with source gallery", doc(json!({ "type": "field", "kind": "photo", "label": "P", "name": "p", "source": "gallery" })), "must be one of"),
        ("a document request without a path", doc(json!({ "type": "document", "src": { "method": "POST" }, "kind": "pdf", "title": "T" })), "isn't"),
        ("an accent that isn't a colour", doc_with(t.clone(), json!({ "accent": "fuchsia" })), "isn't"),
    ];
    for (what, d, message) in bad {
        if message.is_empty() {
            continue;
        }
        let v = validate_document(&d);
        assert!(!v.ok, "{what}: accepted");
        let all = errors(&d);
        assert!(all.contains(message), "{what}: {all:?} lacks {message:?}");
    }
}

#[test]
fn revision_3_documents_validate_without_warnings() {
    let t = json!({ "type": "text", "text": "x" });
    let good: Vec<(&str, Value)> = vec![
        ("a gauge", doc(json!({ "type": "chart", "kind": "gauge", "value": "=0.4", "arc": 270, "color": "accent", "lineWidth": 10, "label": "Used", "centerText": "40%", "a11y": { "label": "40% used" } }))),
        ("a donut", doc(json!({ "type": "chart", "kind": "donut", "data": "=[{v: 1}]", "y": "=item.v", "innerRadius": 0.5, "centerText": "1", "a11y": { "label": "d" } }))),
        ("a compact sparkline", doc(json!({ "type": "chart", "kind": "line", "data": "=[1]", "y": "=item", "compact": true, "a11y": { "label": "trend" } }))),
        ("a pattern with an expression colour", doc_with(json!({ "type": "shape", "shape": "rect", "fill": { "pattern": { "kind": "stripes", "color": "=state.c", "gap": 3, "width": 3 } } }), json!({ "state": { "c": "red" } }))),
        ("twelve tabs", doc(json!({ "type": "tabs", "tabs": (0..12).map(|i| json!({ "id": format!("t{i}"), "label": "T", "icon": "home", "body": t })).collect::<Vec<_>>() }))),
        ("a searchable picker over a source", doc_with(json!({ "type": "field", "kind": "picker", "label": "Client", "bind": "c", "search": "q", "searchable": true, "optionsFrom": { "source": "clients", "value": "=item.id", "label": "=item.name" } }), json!({ "state": { "c": "", "q": "" }, "data": { "clients": { "url": "=\"/api/clients?q=\" + urlEncode(state.q)" } } }))),
        ("a scanning photo field and its capture", doc(form("receipt", [field("photo", "Receipt").name("photo").with("source", "camera").with("scan", true), button("Snap", capture("receipt.photo"))]).to_value())),
        ("a toast with Undo and a download with progress", doc_with(json!({ "type": "vstack", "children": [button("Del", toast_with_action("Deleted", "Undo", http("/api/undo"))).to_value(), button("Get", download("/api/x").with("mode", "share").with("stepUp", true).with("progress", "p")).to_value()] }), json!({ "state": { "p": null } }))),
        ("text that counts", doc_with(json!({ "type": "text", "text": "=str(state.n)", "count": { "value": "=state.n", "duration": 800 } }), json!({ "state": { "n": 3 } }))),
        ("an accent persisted", doc_with(t.clone(), json!({ "state": { "accent": "blue" }, "accent": "=state.accent", "persist": { "accent": "app" } }))),
        ("shortcuts everywhere", doc_with(button("New", back()).shortcut("mod+j").to_value(), json!({ "toolbar": [{ "id": "i", "label": "Inbox", "icon": "mail", "badge": 3, "action": { "do": "back" }, "shortcut": "mod+shift+k" }], "shortcuts": [{ "keys": "mod+slash", "action": { "do": "back" }, "label": "Help" }, { "keys": "g i", "action": { "do": "back" }, "label": "Inbox" }] }))),
        ("a path with arcs", doc(json!({ "type": "path", "d": "M10 80 A 45 45, 0, 0, 0, 125 125 L 125 80 Z", "viewBox": [200, 200], "stroke": "accent" }))),
    ];
    for (what, d) in good {
        let v = validate_document(&d);
        assert!(v.errors.is_empty(), "{what}: {:?}", v.errors);
        assert!(v.warnings.is_empty(), "{what}: {:?}", v.warnings);
    }
}

#[test]
fn revision_3_warnings() {
    let warn: Vec<(&str, Value, &str)> = vec![
        ("a donut without a label", doc(json!({ "type": "chart", "kind": "donut", "data": "=[]", "y": "=1" })), "a11y.label"),
        ("a gauge without a label", doc(json!({ "type": "chart", "kind": "gauge", "value": "=1" })), "a11y.label"),
        ("a secret with a value", doc_with(json!({ "type": "field", "kind": "secret", "label": "K", "bind": "k", "value": "hunter2" }), json!({ "state": { "k": "" } })), "travel in the screen document"),
        ("a progress path the state doesn't declare", doc(button("Get", download("/api/x").with("progress", "pct")).to_value()), "doesn't declare"),
        ("an upload progress path the state doesn't declare", doc(button("Up", http("/api/x").with("progress", "pct")).to_value()), "doesn't declare"),
        ("a single-key shortcut beside a search", doc_with(button("Go", back()).shortcut("g").to_value(), json!({ "state": { "q": "" }, "search": { "bind": "q" } })), "single key"),
        ("a single-key shortcut beside a text field", doc_with(json!({ "type": "vstack", "children": [field("text", "N").bind("n").to_value(), button("Go", back()).shortcut("shift+k").to_value()] }), json!({ "state": { "n": "" } })), "single key"),
        ("a chord with a bare key beside a secret field", doc_with(field("secret", "N").bind("n").to_value(), json!({ "state": { "n": "" }, "shortcuts": [{ "keys": "g i", "action": { "do": "back" }, "label": "Inbox" }] })), "single key"),
        ("a picker's search state that isn't declared", doc_with(json!({ "type": "field", "kind": "picker", "label": "P", "bind": "p", "search": "q", "optionsFrom": { "source": "s", "value": "=item.i", "label": "=item.n" } }), json!({ "state": { "p": "" }, "data": { "s": { "value": [] } } })), "doesn't declare"),
    ];
    for (what, d, message) in warn {
        assert!(validate_document(&d).errors.is_empty(), "{what}: {}", errors(&d));
        let all = warnings(&d);
        assert!(all.contains(message), "{what}: {all:?} lacks {message:?}");
    }
    assert!(validate_document(&doc(button("Go", back()).shortcut("g").to_value())).warnings.is_empty());
}

#[test]
fn the_accessory_is_a_document_of_its_own_kind() {
    let body = if_then("data.t.running", vstack([text("Timer"), timer_since("=data.t.start").running(true).format("hms"), button("Stop", http("/api/timer/stop").with("refresh", true)).style("plain")]));
    let ok = AccessoryDocument::new(body).data("t", source("/api/timer").with_interval()).events("/api/ui/events");
    let v = ok.validate();
    assert!(v.ok && v.warnings.is_empty(), "{v:?}");
    assert_eq!(serde_json::from_str::<AccessoryDocument>(&ok.to_json()).unwrap(), ok);
    for (key, value) in [("title", json!("x")), ("subtitle", json!("x")), ("largeTitle", json!(true)), ("toolbar", json!([])), ("search", json!({ "bind": "q" })), ("persist", json!({})), ("shortcuts", json!([])), ("accent", json!("blue"))] {
        let mut d = ok.to_value();
        d[key] = value;
        let v = validate_accessory(&d);
        assert!(!v.ok, "{key}");
        assert!(v.errors.iter().any(|e| e.message.contains("isn't a property here")), "{key}: {:?}", v.errors);
    }
    assert!(validate_document(&ok.to_value()).ok, "an accessory is also a plain screen");
    assert!(!validate_accessory(&ScreenDocument::new(text("x")).title("T").to_value()).ok);
}

trait WithInterval {
    fn with_interval(self) -> Value;
}
impl WithInterval for Value {
    fn with_interval(self) -> Value {
        with_key(with_key(self, "on", vec!["timer"]), "interval", 30)
    }
}

#[test]
fn the_revision_3_builders_make_valid_documents() {
    let screen = ScreenDocument::new(vstack([
        gauge("0.4").arc(270).label("Used").a11y_label("40% used"),
        chart("bar", "data.rows", "item.v").colors(vec![pattern_fill("stripes", "accent")]).a11y_label("Bars"),
        field("picker", "Client").bind("c").search("q").options_from(json!({ "source": "clients", "value": "=item.id", "label": "=item.name" })),
        row("Ada").leading(zstack([shape("circle").fill("accentSoft"), text("A")])),
        text("=str(state.n)").count(json!({ "value": "=state.n", "duration": 600 })),
        button("Del", toast_with_action("Deleted", "Undo", http("/api/undo"))).shortcut("mod+d"),
    ]))
    .state("c", "")
    .state("q", "")
    .state("n", 0)
    .state("accent", "blue")
    .data("clients", source("=\"/api/clients?q=\" + urlEncode(state.q)"))
    .data("rows", source_value(json!([])))
    .accent("=state.accent")
    .persist("accent", "app")
    .shortcut(doc_shortcut("mod+slash", "Help", back()));
    let v = screen.validate();
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
    let back: ScreenDocument = serde_json::from_str(&screen.to_json()).unwrap();
    assert_eq!(back, screen);
}
