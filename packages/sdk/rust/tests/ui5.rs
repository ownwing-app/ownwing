#![cfg(feature = "ui")]
//! Revision 5 (packages/contracts/ui/README.md § 4.13): the live barcode scanner, the same rules as
//! packages/sdk/typescript/test/ui-scanner.test.ts.
use ownwing::ui::*;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(rel)
}
fn warns(v: &Validation) -> String {
    v.warnings.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n")
}
fn code_field() -> Block {
    field("text", "Code").bind("code")
}
fn doc(scanner: Block) -> Value {
    json!({ "version": 1, "title": "Scan", "state": { "code": null }, "body": scanner })
}

#[test]
fn says_revision_5() {
    assert_eq!(SPEC_REVISION, 5);
}

#[test]
fn a_scanner_validates_with_its_fallback() {
    let s = scanner()
        .bind("code")
        .formats(json!(["ean13", "qr"]))
        .on_scan(toast("=event.code"))
        .paused("=state.code != null")
        .torch(false)
        .hint("Point at a barcode")
        .fallback(code_field());
    let v = validate_document(&doc(s));
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
}

#[test]
fn it_refuses_unknown_repeated_or_no_formats() {
    for formats in [json!(["ean-13"]), json!(["qr", "qr"]), json!([])] {
        let v = validate_document(&doc(scanner().bind("code").formats(formats.clone()).fallback(code_field())));
        assert!(!v.ok, "{formats}");
    }
}

#[test]
fn it_warns_without_a_fallback_a_reader_or_with_two() {
    assert!(warns(&validate_document(&doc(scanner().bind("code")))).contains("scanner-fallback"));
    assert!(warns(&validate_document(&doc(scanner().fallback(code_field())))).contains("nobody gets"));
    let two = json!({ "version": 1, "state": { "a": null, "b": null }, "body": vstack([
        scanner().bind("a").fallback(vstack([])), scanner().bind("b").fallback(vstack([]))]) });
    assert!(warns(&validate_document(&two)).contains("one camera"));
    let undeclared = json!({ "version": 1, "body": scanner().bind("code").fallback(vstack([])) });
    assert!(warns(&validate_document(&undeclared)).contains("binds code"));
}

#[test]
fn it_checks_on_scan_expressions() {
    assert!(!validate_document(&doc(scanner().bind("code").on_scan(toast("=event.code +")).fallback(code_field()))).ok);
}

#[test]
fn the_scanner_example_validates() {
    let d: Value = serde_json::from_str(&fs::read_to_string(repo("packages/contracts/ui/examples/scanner.json")).unwrap()).unwrap();
    let v = validate_document(&d);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    assert!(v.warnings.is_empty(), "{:?}", v.warnings);
}
