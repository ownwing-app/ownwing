//! Every string the person sees: `t("drive.<area>.<what>", "English")`, with `{name}` placeholders.
//! The catalogs (`locales/<code>.json`, `{"drive.menu.quit": "…"}`) are embedded in the executable
//! (build.rs); one is picked from the Windows display language (BCP 47 `pt-BR` → file `pt_BR`, then
//! the base language); English when there is none.
use std::collections::HashMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();

fn language() -> String {
    std::env::var("OWNWING_LANG").ok().or_else(sys_language).unwrap_or_else(|| "en".into())
}

#[cfg(windows)]
fn sys_language() -> Option<String> {
    let mut buf = [0u16; 85];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut buf) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

#[cfg(not(windows))]
fn sys_language() -> Option<String> {
    std::env::var("LANG").ok().map(|l| l.split('.').next().unwrap_or("en").replace('_', "-"))
}

/// The catalog file code (`pt_BR`) for a BCP 47 tag (`pt-BR`, `zh-Hant-TW`, `de-AT`): the tag with
/// `_` and without its script, else the base language, else the one regional catalog of that
/// language (`et` → `et_EE`). `None`: English.
fn catalog_code(tag: &str, has: &dyn Fn(&str) -> bool, all: &[&str]) -> Option<String> {
    let tag = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let mut parts = tag.split('-').filter(|p| !p.is_empty());
    let base = parts.next()?.to_ascii_lowercase();
    let region = parts.find(|p| p.len() == 2 || (p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit())));
    if let Some(r) = region {
        let full = format!("{base}_{}", r.to_ascii_uppercase());
        if has(&full) {
            return Some(full);
        }
    }
    if has(&base) {
        return Some(base);
    }
    let prefix = format!("{base}_");
    all.iter().find(|c| c.starts_with(&prefix) && has(c)).map(|c| c.to_string())
}

fn load(tag: &str) -> HashMap<String, String> {
    let has = |c: &str| CATALOGS.iter().any(|(k, _)| *k == c);
    let all: Vec<&str> = CATALOGS.iter().map(|(c, _)| *c).collect();
    catalog_code(tag, &has, &all)
        .and_then(|c| CATALOGS.iter().find(|(k, _)| *k == c))
        .and_then(|(_, json)| serde_json::from_str(json).ok())
        .unwrap_or_default()
}

fn table() -> &'static HashMap<String, String> {
    TABLE.get_or_init(|| load(&language()))
}

/// The language the words are in, for a page: its BCP 47 tag (`pt-BR`) and whether it reads right to left.
pub fn page_lang() -> (String, bool) {
    let has = |c: &str| CATALOGS.iter().any(|(k, _)| *k == c);
    let all: Vec<&str> = CATALOGS.iter().map(|(c, _)| *c).collect();
    let code = catalog_code(&language(), &has, &all).unwrap_or_else(|| "en".into());
    let rtl = matches!(code.split('_').next(), Some("ar" | "fa" | "ug"));
    (code.replace('_', "-"), rtl)
}

/// The string `id` in the person's language, else `en`.
pub fn t(id: &str, en: &str) -> String {
    table().get(id).cloned().unwrap_or_else(|| en.to_string())
}

/// `t` with `{name}` placeholders filled.
pub fn tf(id: &str, en: &str, args: &[(&str, &str)]) -> String {
    args.iter().fold(t(id, en), |s, (k, v)| s.replace(&format!("{{{k}}}"), v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes() {
        let have = ["pt_BR", "de", "fr", "zh_TW", "et_EE"];
        let pick = |tag: &str| catalog_code(tag, &|c| have.contains(&c), &have);
        assert_eq!(pick("pt-BR").as_deref(), Some("pt_BR"));
        assert_eq!(pick("de-AT").as_deref(), Some("de"));
        assert_eq!(pick("fr-CA").as_deref(), Some("fr"));
        assert_eq!(pick("zh-Hant-TW").as_deref(), Some("zh_TW"));
        assert_eq!(pick("et").as_deref(), Some("et_EE"));
        assert_eq!(pick("fr_FR.UTF-8").as_deref(), Some("fr"));
        assert_eq!(pick("xx-YY"), None);
        assert_eq!(pick(""), None);
    }

    #[test]
    fn english_without_a_catalog() {
        assert!(load("xx").is_empty());
        assert_eq!(tf("drive.x", "Hello {name}", &[("name", "alice")]), "Hello alice");
    }
}
