//! The sorter's reasons ("looks like a screenshot (83%), learned from your folders") and the reasons a
//! photo is private, in the request's language. Both are stored as English text (the catalog's
//! `sorter_log.reason`, `asset.private_reason`) and some of it is matched as English (`exact copy of …`
//! is how the log finds the library copy a duplicate repeats), so the stored text stays English and
//! these functions translate it when it is sent: each known sentence becomes one catalog message with
//! its values (a percentage, a camera, a word), anything else goes out as it is. Call them on the
//! request's own task (after `blocking(..).await`), where `lang` knows the language.
use crate::lang::t;
use crate::i18n::Arg;

fn kind_of_short(w: &str) -> Option<&'static str> {
    Some(match w {
        "photo" => "photo",
        "meme" => "meme",
        "screenshot" => "screenshot",
        "document" => "document",
        _ => return None,
    })
}

fn kind_of_long(w: &str) -> Option<&'static str> {
    Some(match w {
        "a real photo" => "photo",
        "a meme or graphic" => "meme",
        "a screenshot" => "screenshot",
        "a document" => "document",
        _ => return None,
    })
}

/// `83%` → `"83"`.
fn pct(s: &str) -> Option<String> {
    let d = s.strip_suffix('%')?;
    (!d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).then(|| d.to_string())
}

fn clause(s: &str) -> Option<String> {
    let none: &[(&str, Arg)] = &[];
    match s {
        "name/EXIF says screenshot" => return Some(t("photos.reason.screenshot", "name/EXIF says screenshot", none)),
        "camera-style video name" => return Some(t("photos.reason.camera_video", "camera-style video name", none)),
        "WhatsApp name" => return Some(t("photos.reason.whatsapp", "WhatsApp name", none)),
        "no camera info" => return Some(t("photos.reason.no_camera", "no camera info", none)),
        "not analysed yet" => return Some(t("photos.reason.not_analysed", "not analysed yet", none)),
        _ => {}
    }
    if let Some(device) = s.strip_prefix("camera: ") {
        return Some(t("photos.reason.camera", "camera: {device}", &[("device", device.into())]));
    }
    // not sure (83% photo)  /  not sure (83% a real photo, learned from your folders)
    if let Some(inner) = s.strip_prefix("not sure (").and_then(|r| r.strip_suffix(')')) {
        let (p, rest) = inner.split_once(' ')?;
        let p = pct(p)?;
        return if let Some(what) = rest.strip_suffix(", learned from your folders") {
            let what = kind_of_long(what)?;
            Some(t(
                "photos.reason.unsure_learned",
                "not sure ({pct}% {what, select, photo {a real photo} meme {a meme or graphic} screenshot {a screenshot} document {a document} other {a real photo}}, learned from your folders)",
                &[("pct", p.into()), ("what", what.into())],
            ))
        } else {
            let what = kind_of_short(rest)?;
            Some(t(
                "photos.reason.unsure",
                "not sure ({pct}% {what, select, photo {photo} meme {meme} screenshot {screenshot} document {document} other {photo}})",
                &[("pct", p.into()), ("what", what.into())],
            ))
        };
    }
    let body = s.strip_prefix("looks like ")?;
    // looks like a real photo (83%) without camera info[, learned from your folders]
    if let Some(r) = body.strip_prefix("a real photo (") {
        if let Some((p, tail)) = r.split_once(") without camera info") {
            let p = pct(p)?;
            return match tail {
                "" => Some(t("photos.reason.nocam", "looks like a real photo ({pct}%) without camera info", &[("pct", p.into())])),
                ", learned from your folders" => Some(t(
                    "photos.reason.nocam_learned",
                    "looks like a real photo ({pct}%) without camera info, learned from your folders",
                    &[("pct", p.into())],
                )),
                _ => None,
            };
        }
    }
    // looks like a photo (83%)  /  looks like a real photo (83%), learned from your folders
    let (what, tail) = body.rsplit_once(" (")?;
    let (p, tail) = tail.split_once(')')?;
    let p = pct(p)?;
    match tail {
        "" => {
            let what = kind_of_short(what.strip_prefix("a ")?).or_else(|| (what == "a meme or graphic").then_some("meme"))?;
            Some(t(
                "photos.reason.looks_like",
                "looks like a {what, select, photo {photo} meme {meme or graphic} screenshot {screenshot} document {document} other {photo}} ({pct}%)",
                &[("pct", p.into()), ("what", what.into())],
            ))
        }
        ", learned from your folders" => {
            let what = kind_of_long(what)?;
            Some(t(
                "photos.reason.looks_like_learned",
                "looks like {what, select, photo {a real photo} meme {a meme or graphic} screenshot {a screenshot} document {a document} other {a real photo}} ({pct}%), learned from your folders",
                &[("pct", p.into()), ("what", what.into())],
            ))
        }
        _ => None,
    }
}

/// A sorter reason (or a review's "why") in the request's language. `exact copy of …` and anything
/// not recognised stays as stored.
pub fn sorter(stored: &str) -> String {
    let (core, live) = match stored.strip_suffix(')').and_then(|s| s.rsplit_once(" (Live Photo ")) {
        Some((c, id)) => (c, Some(id)),
        None => (stored, None),
    };
    let mut parts = core.split("; ").map(|c| clause(c));
    // a clause we do not know leaves the whole reason as it was stored
    let Some(mut out) = parts.next().flatten() else { return stored.to_string() };
    for p in parts {
        let Some(p) = p else { return stored.to_string() };
        out = t("photos.reason.join", "{first}; {second}", &[("first", out.into()), ("second", p.into())]);
    }
    match live {
        Some(id) => t("photos.reason.live", "{reason} (Live Photo {id})", &[("reason", out.into()), ("id", id.into())]),
        None => out,
    }
}

/// Why a photo is private, in the request's language.
pub fn private(stored: &str) -> String {
    let none: &[(&str, Arg)] = &[];
    match stored {
        "machine-readable zone of an ID document" => t("photos.private.mrz", "machine-readable zone of an ID document", none),
        "a bank account number (IBAN)" => t("photos.private.iban", "a bank account number (IBAN)", none),
        "a payment card number" => t("photos.private.card_number", "a payment card number", none),
        "looks like a bank card" => t("photos.private.bank_card", "looks like a bank card", none),
        "marked private by you" => t("photos.private.by_you", "marked private by you", none),
        _ => match stored.strip_prefix("an identity document (“").and_then(|r| r.strip_suffix("”)")) {
            Some(w) => t("photos.private.id_document", "an identity document (“{word}”)", &[("word", w.into())]),
            None => stored.to_string(),
        },
    }
}

/// Translate the `reason` (a log or a plan) or `why` (a review) of every object in `v`, in place.
pub fn localize_json(v: &mut serde_json::Value, key: &str) {
    match v {
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| localize_json(x, key)),
        serde_json::Value::Object(o) => {
            if let Some(serde_json::Value::String(s)) = o.get_mut(key) {
                if !s.starts_with("exact copy of ") {
                    *s = sorter(s);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// English comes back exactly as stored: the web and the phone show the same words as before.
    #[test]
    fn english_is_unchanged() {
        for s in [
            "name/EXIF says screenshot",
            "camera: Apple iPhone 15",
            "camera: Canon",
            "camera-style video name",
            "WhatsApp name; looks like a meme or graphic (91%)",
            "no camera info; not analysed yet",
            "no camera info; not sure (31% screenshot)",
            "no camera info; looks like a real photo (88%) without camera info",
            "no camera info; looks like a document (72%)",
            "WhatsApp name; not sure (35% a real photo, learned from your folders)",
            "no camera info; looks like a screenshot (80%), learned from your folders",
            "no camera info; looks like a real photo (88%) without camera info, learned from your folders",
            "name/EXIF says screenshot (Live Photo 1a2b3c4d)",
            "exact copy of Camera/2024/a.jpg",
            "something else entirely",
            "no camera info; something else",
        ] {
            assert_eq!(sorter(s), s);
        }
        for s in ["machine-readable zone of an ID document", "a bank account number (IBAN)", "a payment card number", "an identity document (“passport”)", "looks like a bank card", "marked private by you", "other"] {
            assert_eq!(private(s), s);
        }
    }

    #[test]
    fn json_keys_are_translated_in_place() {
        let mut v = serde_json::json!([{ "reason": "no camera info", "x": 1 }, { "reason": "exact copy of a.jpg" }]);
        localize_json(&mut v, "reason");
        assert_eq!(v[0]["reason"], "no camera info");
        assert_eq!(v[1]["reason"], "exact copy of a.jpg");
    }
}
