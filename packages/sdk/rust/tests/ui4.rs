#![cfg(feature = "ui")]
//! Revision 4 (packages/contracts/ui/README.md § 2.2, § 2.3, § 4.5, § 4.7): the live document, ambient screens, the
//! `allowNotifications` action and the timer's `size` and `ring`: the same rules as
//! packages/sdk/typescript/test/ui-revision4.test.ts.
use ownwing::ui::*;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(rel)
}
fn doc(body: Value, extra: Value) -> Value {
    let mut d = json!({ "version": 1, "body": body });
    for (k, v) in extra.as_object().unwrap() {
        d[k] = v.clone();
    }
    d
}
fn msgs(v: &Validation) -> String {
    v.errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n")
}
fn warns(v: &Validation) -> String {
    v.warnings.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n")
}
fn t() -> Value {
    json!({ "type": "text", "text": "x" })
}

#[test]
fn says_revision_4() {
    assert_eq!(SPEC_REVISION, 4);
}

#[test]
fn the_live_example_validates() {
    let d: Value = serde_json::from_str(&fs::read_to_string(repo("packages/contracts/ui/examples/live/live.json")).unwrap()).unwrap();
    let v = validate_live(&d);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
}

#[test]
fn it_refuses_what_the_typescript_live_validator_refuses() {
    let act = |extra: Value| {
        let mut a = json!({ "id": "a", "title": "T" });
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        json!({ "version": 1, "activity": a })
    };
    let ctl = |i: usize| json!({ "id": format!("a{i}"), "label": "L", "path": "/x" });
    let bad: Vec<(&str, Value, &str)> = vec![
        ("not an object", json!([]), "is an object"),
        ("no version", json!({}), "version is 1"),
        ("a newer version", json!({ "version": 2 }), "newer version"),
        ("an unknown key", json!({ "version": 1, "extra": 1 }), "no property extra"),
        ("a string refreshAt", json!({ "version": 1, "refreshAt": "soon" }), "isn't a number"),
        ("an activity that is a string", json!({ "version": 1, "activity": "x" }), "an object, or null"),
        ("an activity without an id", json!({ "version": 1, "activity": { "title": "T" } }), "is required"),
        ("an id that is not a name", act(json!({ "id": "1a" })), "a name of letters"),
        ("no title", json!({ "version": 1, "activity": { "id": "a" } }), "is required"),
        ("a title of 81 characters", act(json!({ "title": "x".repeat(81) })), "longer than 80"),
        ("a subtitle of 121 characters", act(json!({ "subtitle": "x".repeat(121) })), "longer than 120"),
        ("an unknown icon", act(json!({ "icon": "nope" })), "isn't an icon"),
        ("a colour that isn't #RRGGBB", act(json!({ "color": "#FFF" })), "#RRGGBB"),
        ("a colour token", act(json!({ "color": "accent" })), "#RRGGBB"),
        ("a timer with since and until", act(json!({ "timer": { "since": 1, "until": 2 } })), "exactly one"),
        ("a timer with neither", act(json!({ "timer": { "running": true } })), "exactly one"),
        ("a timer with a string instant", act(json!({ "timer": { "until": "2026-01-01T00:00:00Z" } })), "isn't a number"),
        ("a timer with a string running", act(json!({ "timer": { "until": 1, "running": "yes" } })), "true or false"),
        ("four controls", act(json!({ "actions": [ctl(1), ctl(2), ctl(3), ctl(4)] })), "more than 3"),
        ("a control without a label", act(json!({ "actions": [{ "id": "a", "path": "/x" }] })), "label"),
        ("a control without a path", act(json!({ "actions": [{ "id": "a", "label": "L" }] })), "path"),
        ("a control path that isn't one", act(json!({ "actions": [{ "id": "a", "label": "L", "path": "api/x" }] })), "starting with /"),
        ("a control with a GET", act(json!({ "actions": [{ "id": "a", "label": "L", "path": "/x", "method": "GET" }] })), "POST, PUT, PATCH or DELETE"),
        ("a control with an unknown icon", act(json!({ "actions": [{ "id": "a", "label": "L", "path": "/x", "icon": "nope" }] })), "isn't an icon"),
        ("two controls with one id", act(json!({ "actions": [{ "id": "a", "label": "L", "path": "/x" }, { "id": "a", "label": "M", "path": "/y" }] })), "used twice"),
        ("an open that isn't a path", act(json!({ "open": "https://x.example.com" })), "starting with /"),
        ("an unknown sound", act(json!({ "sound": "rain" })), "white, pink, brown, tick or null"),
        ("a volume of 2", act(json!({ "volume": 2 })), "0 to 1"),
        (
            "an activity over 4096 bytes",
            act(json!({ "subtitle": "x".repeat(100), "actions": (0..3).map(|i| json!({ "id": format!("a{i}"), "label": "L", "path": "/x", "body": { "pad": "y".repeat(1500) } })).collect::<Vec<_>>() })),
            "4096 bytes",
        ),
        ("17 alerts", json!({ "version": 1, "alerts": (0..17).map(|i| json!({ "id": format!("a{i}"), "at": 1, "title": "T" })).collect::<Vec<_>>() }), "more than 16"),
        ("an alert without a time", json!({ "version": 1, "alerts": [{ "id": "a", "title": "T" }] }), "epoch milliseconds"),
        ("an alert without a title", json!({ "version": 1, "alerts": [{ "id": "a", "at": 1 }] }), "is required"),
        ("an alert without an id", json!({ "version": 1, "alerts": [{ "at": 1, "title": "T" }] }), "letters, digits"),
        ("two alerts with one id", json!({ "version": 1, "alerts": [{ "id": "a", "at": 1, "title": "T" }, { "id": "a", "at": 2, "title": "U" }] }), "used twice"),
        ("an alert sound that isn't true or false", json!({ "version": 1, "alerts": [{ "id": "a", "at": 1, "title": "T", "sound": "ding" }] }), "true or false"),
    ];
    for (name, d, why) in bad {
        let v = validate_live(&d);
        assert!(!v.ok, "{name} should be refused");
        assert!(msgs(&v).contains(why), "{name}: {:?}", v.errors);
    }
}

#[test]
fn it_accepts_idle_minimal_and_equals_text() {
    assert!(validate_live(&json!({ "version": 1 })).ok);
    assert!(validate_live(&json!({ "version": 1, "activity": null })).ok);
    assert!(validate_live(&json!({ "version": 1, "activity": { "id": "a", "title": "=1 + 1", "subtitle": "=state.x" }, "alerts": [{ "id": "x", "at": 1, "title": "=hi" }] })).ok);
    let v = validate_live(&json!({ "version": 1, "alerts": [{ "id": "a", "at": 1, "title": "T", "actions": true }] }));
    assert!(v.ok);
    assert!(warns(&v).contains("controls"));
}

#[test]
fn the_live_builders_make_a_valid_document() {
    let d = LiveDocument::new(with_key(
        with_key(live_activity("round-1", "Focus"), "timer", live_timer_until(5.0, true, 1500000.0)),
        "actions",
        json!([live_control("pause", "Pause", "/api/timer/pause")]),
    ))
    .alert(with_key(live_alert("end-1", 5.0, "Done"), "actions", true))
    .refresh_at(5.0);
    let v = d.validate();
    assert!(v.ok, "{:?}", v.errors);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
    assert!(LiveDocument::idle().validate().ok);
    assert_eq!(LiveDocument::idle().to_value(), json!({ "version": 1, "activity": null }));
    assert!(!LiveDocument::new(live_activity("1", "")).validate().ok);
}

#[test]
fn ambient_documents() {
    let ok = |d: Value| {
        let v = validate_document(&d);
        assert!(v.ok, "{:?}", v.errors);
    };
    ok(doc(t(), json!({ "ambient": { "keepAwake": true, "dim": 60, "shift": false } })));
    ok(doc(t(), json!({ "ambient": {} })));
    ok(doc(t(), json!({ "ambient": { "dim": "=state.d" }, "state": { "d": 30 } })));
    ok(doc(t(), json!({ "ambient": { "dim": 10 } })));
    ok(doc(t(), json!({ "ambient": { "dim": 3600 } })));
    for dim in [1, 9, 3601, -5] {
        assert!(msgs(&validate_document(&doc(t(), json!({ "ambient": { "dim": dim } })))).contains("0 (never) or 10 to 3600"), "{dim}");
    }
    assert!(validate_document(&doc(t(), json!({ "ambient": { "dim": 0 } }))).ok);
    assert!(!validate_document(&doc(t(), json!({ "ambient": { "sleepy": true } }))).ok);
    assert!(!validate_document(&doc(t(), json!({ "ambient": true }))).ok);
    let built = ScreenDocument::new(text("x")).ambient(Some(true), Some(60.0), None);
    assert_eq!(built.to_value()["ambient"], json!({ "keepAwake": true, "dim": 60.0 }));
    assert!(built.validate().ok);
}

#[test]
fn the_allow_notifications_action() {
    let a = allow_notifications().with("then", toast("On")).with("catch", toast("Off"));
    let from_button = validate_document(&doc(button("Allow", a.clone()).to_value(), json!({})));
    assert!(from_button.ok, "{:?}", from_button.errors);
    assert!(from_button.warnings.is_empty());
    let on_appear = validate_document(&doc(t(), json!({ "onAppear": a.to_value() })));
    assert!(on_appear.ok);
    assert!(warns(&on_appear).contains("notifications-on-appear"));
    let nested = validate_document(&doc(t(), json!({ "onAppear": confirm("t", allow_notifications()).to_value() })));
    assert!(warns(&nested).contains("notifications-on-appear"));
    assert!(!validate_document(&doc(json!({ "type": "button", "label": "A", "action": { "do": "allowNotifications", "bogus": 1 } }), json!({}))).ok);
}

#[test]
fn the_timers_size_and_ring() {
    let ok = |b: Block| {
        let v = validate_document(&doc(b.to_value(), json!({})));
        assert!(v.ok, "{:?}", v.errors);
    };
    ok(timer_since(0).running(false).with("size", 120).ring(with_key(with_key(timer_ring(1500000), "width", 8), "show", "elapsed")));
    ok(timer_until(0).with("size", "=env.width * 0.2").ring(timer_ring("=state.t")));
    for size in [7, 401] {
        assert!(msgs(&validate_document(&doc(timer_since(0).with("size", size).to_value(), json!({})))).contains("8 to 400"));
    }
    for width in [0.0, 0.5, 41.0] {
        let b = timer_since(0).ring(with_key(timer_ring(1), "width", width));
        assert!(msgs(&validate_document(&doc(b.to_value(), json!({})))).contains("1 to 40"), "{width}");
    }
    assert!(!validate_document(&doc(json!({ "type": "timer", "since": 0, "ring": { "width": 8 } }), json!({}))).ok);
    assert!(!validate_document(&doc(json!({ "type": "timer", "since": 0, "ring": { "total": 1, "show": "all" } }), json!({}))).ok);
    assert!(!validate_document(&doc(json!({ "type": "timer", "since": 0, "ring": { "total": 1, "nope": 1 } }), json!({}))).ok);
}
