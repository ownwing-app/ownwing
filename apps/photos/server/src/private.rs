//! Private photos: ID documents, bank cards and the like, found from the text Photos reads in a
//! picture (OCR) and, for cards with little text, from what the image model sees. A private photo
//! stays in the library and its folder (with a lock), but never shows on Home, in Memories or in a
//! share link. The owner can mark or unmark any photo; their choice is never overridden.
use regex::Regex;
use std::sync::LazyLock;

/// Strong signs on their own: a machine-readable zone, a valid IBAN, a card number with a card word.
static MRZ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(P|I|ID|A|C|V)[A-Z0-9<]{1,2}[A-Z<]{3}[A-Z0-9<]{20,}$|<<<<").unwrap());
static IBAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]{4}){3,7}(?:[ ]?[A-Z0-9]{1,3})?)\b").unwrap());
static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:\d[ -]?){12,18}\d\b").unwrap());
static CARD_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(visa|mastercard|master card|maestro|amex|american express|interac|debit|débit|credit|crédit|valid thru|valid(e)? jusqu|expir|exp\.? ?date|cvv|cvc|desjardins|rbc|bmo|cibc|scotiabank|banque|bank|attijariwafa|cih|bmce|banque populaire|بطاقة بنكية)\b").unwrap()
});
/// Identity documents, in French, English and Arabic.
static ID_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(passport|passeport|carte d.identit|carte nationale|identity card|national id|cnie|permis de conduire|driver.?s? licen[cs]e|",
        r"assurance maladie|ramq|health insurance card|num[ée]ro d.assurance sociale|social insurance number|carte de s[ée]jour|residence permit|",
        r"permanent resident|r[ée]sident permanent|study permit|permis d.[ée]tudes|work permit|permis de travail|ircc|caq\b|",
        r"date of birth|date de naissance|lieu de naissance|place of birth|",
        r"جواز السفر|البطاقة الوطنية|بطاقة التعريف|رخصة السياقة|تاريخ الازدياد|مكان الازدياد)"
    ))
    .unwrap()
});

fn luhn(digits: &str) -> bool {
    let d: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&d.len()) {
        return false;
    }
    let sum: u32 = d.iter().rev().enumerate().map(|(i, &x)| if i % 2 == 1 { let y = x * 2; if y > 9 { y - 9 } else { y } } else { x }).sum();
    sum % 10 == 0
}

fn iban_ok(s: &str) -> bool {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if !(15..=34).contains(&s.len()) {
        return false;
    }
    let moved = format!("{}{}", &s[4..], &s[..4]);
    let mut rem: u64 = 0;
    for c in moved.chars() {
        let v = match c {
            '0'..='9' => c as u64 - '0' as u64,
            'A'..='Z' => c as u64 - 'A' as u64 + 10,
            _ => return false,
        };
        rem = if v >= 10 { (rem * 100 + v) % 97 } else { (rem * 10 + v) % 97 };
    }
    rem == 1
}

/// Why this text makes a photo private, if it does. `card_like`: the image model sees an ID card,
/// a passport or a bank card.
pub fn reason(text: &str, card_like: bool) -> Option<String> {
    if MRZ.is_match(text) {
        return Some("machine-readable zone of an ID document".into());
    }
    if IBAN.captures_iter(text).any(|c| iban_ok(&c[1])) {
        return Some("a bank account number (IBAN)".into());
    }
    let card_number = CARD.find_iter(text).any(|m| luhn(m.as_str()));
    if card_number && (CARD_WORD.is_match(text) || card_like) {
        return Some("a payment card number".into());
    }
    let ids = ID_WORD.find_iter(text).count();
    if ids >= 2 || (ids >= 1 && card_like) {
        let w = ID_WORD.find(text).map(|m| m.as_str().to_lowercase()).unwrap_or_default();
        return Some(format!("an identity document (“{w}”)"));
    }
    if card_like && CARD_WORD.is_match(text) {
        return Some("looks like a bank card".into());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signals() {
        assert!(reason("P<CANDOE<<JOHN<<<<<<<<<<<<<<<<<<<<<<<<<<<<<<", false).is_some());
        assert!(reason("IBAN FR76 3000 6000 0112 3456 7890 189", false).is_some());
        assert!(reason("VISA 4111 1111 1111 1111 VALID THRU 12/29", false).is_some());
        assert!(reason("4111 1111 1111 1111", false).is_none()); // a number alone could be anything
        assert!(reason("PASSEPORT\nDate de naissance 01 01 1990", false).is_some());
        assert!(reason("Order 12345 shipped, total 49.99", false).is_none());
        assert!(reason("Le passeport de la vaccination culturelle", false).is_none());
    }
}
