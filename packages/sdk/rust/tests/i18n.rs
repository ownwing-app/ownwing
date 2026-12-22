//! The Rust loader against the cases every runtime shares (tools/i18n/tests/icu.json), CLDR's plural
//! categories from Node (tools/i18n/plurals.test.json) and the language list (tools/i18n/locales.json).
use ownwing::i18n::{Messages, accept_language, format, is_valid, locales, match_locale, plural};
use serde_json::Value;

fn repo(path: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn icu_cases() {
    let cases = repo("tools/i18n/tests/icu.json");
    for c in cases["format"].as_array().unwrap() {
        if c["intl"].as_bool() == Some(true) {
            continue; // grouping and ordinals need Intl: the Rust loader writes plain digits
        }
        let args: Vec<(&str, ownwing::i18n::Arg)> = c["vars"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_f64().map_or_else(|| v.as_str().unwrap().into(), Into::into)))
            .collect();
        let code = match_locale(c["locale"].as_str().unwrap()).unwrap();
        assert_eq!(format(c["msg"].as_str().unwrap(), &args, code, false).unwrap(), c["out"].as_str().unwrap(), "{}", c["msg"]);
    }
    for bad in cases["bad"].as_array().unwrap() {
        assert!(!is_valid(bad.as_str().unwrap()), "{bad}");
    }
}

#[test]
fn plural_categories_match_cldr() {
    let tests = repo("tools/i18n/plurals.test.json");
    for (code, samples) in tests["locales"].as_object().unwrap() {
        for (n, want) in samples.as_object().unwrap() {
            assert_eq!(plural(code, n.parse().unwrap()), want.as_str().unwrap(), "{code} {n}");
        }
    }
}

#[test]
fn languages_and_negotiation() {
    let list = repo("tools/i18n/locales.json");
    let want: Vec<&str> = list["locales"].as_array().unwrap().iter().map(|l| l["code"].as_str().unwrap()).collect();
    assert_eq!(locales().map(|l| l.code).collect::<Vec<_>>(), want);
    let m = |t: &str| match_locale(t);
    assert_eq!([m("fr-CA"), m("de-DE"), m("zh-Hant"), m("zh-Hans-SG"), m("pt"), m("es-419"), m("tlh"), m("x-klingon")], [Some("fr"), Some("de_DE"), Some("zh_TW"), Some("zh_CN"), Some("pt_BR"), Some("es_MX"), None, None]);
    assert_eq!(accept_language("de-CH, fr;q=0.9, en;q=0.8, *;q=0.5"), ["de-CH", "fr", "en"]);
    let mut m = Messages::default();
    for code in ["ar", "de", "fr"] {
        m.add(code, "{}").unwrap();
    }
    assert_eq!(m.negotiate(Some("ar"), &accept_language("fr")), "ar");
    assert_eq!(m.negotiate(Some("de-DE"), &[]), "de", "the one it falls back to");
    assert_eq!(m.negotiate(Some("ja"), &accept_language("fr")), "en", "chosen but not spoken: English, never a third");
    assert_eq!(m.negotiate(None, &accept_language("tlh, ja, fr;q=0.5")), "fr", "automatic: the first it speaks");
    assert_eq!(m.negotiate(None, &accept_language("en-CA, fr;q=0.5")), "en");
    assert_eq!(m.negotiate(None, &[]), "en");
    assert_eq!(Messages::default().negotiate(Some("fr"), &[]), "en");
}

#[test]
fn catalogs_from_a_folder() {
    let dir = std::env::temp_dir().join(format!("ownwing-i18n-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ar.json"), r#"{"pomodoro.signout": "تسجيل خروج {name}", "pomodoro.broken": "{oops"}"#).unwrap();
    std::fs::write(dir.join("en.json"), r#"{"pomodoro.signout": "Sign out {name}"}"#).unwrap();
    let m = Messages::load(&dir).unwrap();
    let ar = m.translator("ar");
    assert_eq!((ar.lang, ar.dir), ("ar", "rtl"));
    assert_eq!(ar.t("pomodoro.signout", "Sign out {name}", &[("name", "Sam".into())]), "تسجيل خروج \u{2068}Sam\u{2069}");
    assert_eq!(ar.t("pomodoro.broken", "Fine", &[]), "Fine", "a broken translation falls back to English");
    assert_eq!(m.translator("fr").t("pomodoro.signout", "Sign out {name}", &[("name", "Sam".into())]), "Sign out Sam");
    std::fs::remove_dir_all(dir).unwrap();
}
