//! The rules (no model, in Rust): a document's type, the sensitive-file guard, and the folder a
//! type belongs in. They read the file's name and its words (the words index, or the text OCR found).
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

/// The document types, in the order the clients show them.
pub const TYPES: [&str; 11] = ["invoice", "receipt", "contract", "id", "payslip", "tax", "statement", "letter", "manual", "screenshot", "photo"];

/// Lower case, accents off ("Reçu" → "recu"), so a rule matches however it's written.
pub fn plain(s: &str) -> String {
    s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase()
}

/// Words that point to each type, in French, English and Arabic: (type, words in the name, words in the text).
const RULES: [(&str, &[&str], &[&str]); 9] = [
    ("invoice", &["invoice", "facture", "bill", "فاتورة"], &["invoice", "facture", "amount due", "montant du", "total due", "net a payer", "invoice number", "numero de facture", "bill to", "facture n", "فاتورة"]),
    ("receipt", &["receipt", "recu", "ticket", "إيصال"], &["receipt", "recu", "thank you for your purchase", "merci de votre achat", "change due", "subtotal", "sous-total", "إيصال"]),
    ("contract", &["contract", "contrat", "lease", "bail", "agreement", "عقد"], &["agreement", "contrat", "lease", "bail", "the parties", "les parties", "hereinafter", "ci-apres", "signature of", "term of", "duree du", "عقد"]),
    ("id", &["passport", "passeport", "id card", "carte d'identite", "permis", "licence", "license", "cnie", "جواز"], &[]),
    ("payslip", &["payslip", "pay slip", "paystub", "bulletin de paie", "fiche de paie", "talon de paie", "bulletin de salaire", "كشف الراتب"], &["gross pay", "net pay", "salaire brut", "salaire net", "pay period", "periode de paie", "deductions", "retenues", "year to date", "cumul annuel"]),
    ("tax", &["tax", "impot", "t4", "t1", "releve 1", "avis de cotisation", "notice of assessment", "ضريبة"], &["notice of assessment", "avis de cotisation", "revenu imposable", "taxable income", "canada revenue", "revenu quebec", "impot sur le revenu", "income tax", "ضريبة"]),
    ("statement", &["statement", "releve", "estado de cuenta", "كشف حساب"], &["statement period", "periode du releve", "opening balance", "solde d'ouverture", "closing balance", "solde de fermeture", "account summary", "sommaire du compte"]),
    ("letter", &["letter", "lettre", "courrier", "رسالة"], &["dear ", "cher ", "chere ", "madame, monsieur", "sincerely", "veuillez agreer", "cordialement", "best regards", "objet :", "subject:"]),
    ("manual", &["manual", "manuel", "guide", "user guide", "mode d'emploi", "instructions", "دليل"], &["table of contents", "table des matieres", "safety instructions", "consignes de securite", "warranty", "garantie", "troubleshooting", "depannage"]),
];

/// A file's type, if the rules recognise one. `kind` is the node's (image, pdf, doc…).
pub fn doctype(name: &str, kind: &str, text: &str, sensitive: Option<&str>) -> Option<&'static str> {
    let n = plain(name);
    let t = plain(&text.chars().take(6000).collect::<String>());
    if sensitive.is_some_and(|s| s.starts_with("id")) {
        return Some("id");
    }
    // the name speaks first: "Facture 2026-03.pdf"
    for (ty, in_name, _) in RULES {
        if in_name.iter().any(|w| has_word(&n, w)) {
            return Some(ty);
        }
    }
    // then the words inside: two different signs of one type, the type with most wins
    let mut best: Option<(&str, usize)> = None;
    for (ty, _, in_text) in RULES {
        let hits = in_text.iter().filter(|w| t.contains(*w)).count();
        if hits >= 2 && best.is_none_or(|(_, b)| hits > b) {
            best = Some((ty, hits));
        }
    }
    if let Some((ty, _)) = best {
        return Some(ty);
    }
    if kind == "image" {
        if n.starts_with("screenshot") || n.starts_with("capture d") || n.starts_with("screen shot") || n.starts_with("img_") && n.ends_with(".png") {
            return Some("screenshot");
        }
        if n.ends_with(".jpg") || n.ends_with(".jpeg") || n.ends_with(".heic") {
            return Some("photo");
        }
    }
    None
}

/// `w` as a whole word (or the start of one) in `s`.
fn has_word(s: &str, w: &str) -> bool {
    let mut from = 0;
    while let Some(i) = s[from..].find(w) {
        let at = from + i;
        let before = s[..at].chars().next_back();
        if before.is_none_or(|c| !c.is_alphanumeric()) {
            return true;
        }
        from = at + w.len();
    }
    false
}

// ---------- the sensitive-file guard (Photos' private.rs, for documents) ----------

static MRZ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(P|I|ID|A|C|V)[A-Z0-9<]{1,2}[A-Z<]{3}[A-Z0-9<]{20,}$|<<<<").unwrap());
static IBAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]{4}){3,7}(?:[ ]?[A-Z0-9]{1,3})?)\b").unwrap());
static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:\d[ -]?){12,18}\d\b").unwrap());
static CARD_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(visa|mastercard|master card|maestro|amex|american express|interac|debit|débit|credit|crédit|valid thru|valid(e)? jusqu|expir|exp\.? ?date|cvv|cvc|card number|numéro de carte|بطاقة بنكية)\b").unwrap()
});
static ID_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(passport|passeport|carte d.identit|carte nationale|identity card|national id|cnie|permis de conduire|driver.?s? licen[cs]e|",
        r"assurance maladie|health insurance card|num[ée]ro d.assurance sociale|social insurance number|social security number|carte de s[ée]jour|residence permit|",
        r"permanent resident|r[ée]sident permanent|date of birth|date de naissance|lieu de naissance|place of birth|",
        r"جواز السفر|البطاقة الوطنية|بطاقة التعريف|رخصة السياقة|تاريخ الازدياد|مكان الازدياد)"
    ))
    .unwrap()
});

fn luhn(digits: &str) -> bool {
    let d: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&d.len()) {
        return false;
    }
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| {
            if i % 2 == 1 {
                let y = x * 2;
                if y > 9 { y - 9 } else { y }
            } else {
                x
            }
        })
        .sum();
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

/// Why a file is sensitive, as codes the clients word: `id` (an identity document), `iban` (a
/// bank account number), `card` (a payment card number). Checked on the server only: the text never
/// goes anywhere for this.
pub fn sensitive(name: &str, text: &str) -> Vec<&'static str> {
    let mut out = vec![];
    let ids = ID_WORD.find_iter(text).count() + ID_WORD.find_iter(name).count();
    if MRZ.is_match(text) || ids >= 2 {
        out.push("id");
    }
    if IBAN.captures_iter(text).any(|c| iban_ok(&c[1])) {
        out.push("iban");
    }
    if CARD.find_iter(text).any(|m| luhn(m.as_str())) && CARD_WORD.is_match(text) {
        out.push("card");
    }
    out
}

// ---------- where a type goes ----------

/// The folder names that hold a type (any of them, in any case), and the name of a new one.
pub fn folder_words(ty: &str) -> (&'static [&'static str], &'static str) {
    match ty {
        "invoice" => (&["invoices", "factures", "bills", "facturation"], "Invoices"),
        "receipt" => (&["receipts", "recus", "tickets"], "Receipts"),
        "contract" => (&["contracts", "contrats", "leases", "baux"], "Contracts"),
        "id" => (&["ids", "identity", "identite", "papiers", "documents d'identite", "passports"], "IDs"),
        "payslip" => (&["payslips", "paie", "fiches de paie", "bulletins de paie", "salaire", "pay"], "Payslips"),
        "tax" => (&["taxes", "tax", "impots", "impot"], "Taxes"),
        "statement" => (&["statements", "releves", "bank", "banque"], "Statements"),
        "letter" => (&["letters", "lettres", "courrier", "mail"], "Letters"),
        "manual" => (&["manuals", "manuels", "guides", "notices"], "Manuals"),
        "screenshot" => (&["screenshots", "captures d'ecran", "captures"], "Screenshots"),
        _ => (&[], ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn types_and_the_guard() {
        assert_eq!(doctype("Facture 2026-03.pdf", "pdf", "", None), Some("invoice"));
        assert_eq!(doctype("scan.pdf", "pdf", "Bulletin\nSalaire brut 4 000\nSalaire net 3 100\nRetenues", None), Some("payslip"));
        assert_eq!(doctype("Lease.docx", "doc", "", None), Some("contract"));
        assert_eq!(doctype("notes.txt", "text", "shopping list: milk", None), None);
        assert_eq!(doctype("Screenshot 2026-12-01.png", "image", "", None), Some("screenshot"));
        assert_eq!(sensitive("x.txt", "IBAN FR76 3000 6000 0112 3456 7890 189"), vec!["iban"]);
        assert_eq!(sensitive("x.txt", "VISA 4111 1111 1111 1111 VALID THRU 12/29"), vec!["card"]);
        assert_eq!(sensitive("x.txt", "4111 1111 1111 1111"), Vec::<&str>::new());
        assert_eq!(sensitive("x.txt", "PASSEPORT\nDate de naissance 01 01 1990"), vec!["id"]);
        assert_eq!(sensitive("x.txt", "Order 12345 shipped, total 49.99"), Vec::<&str>::new());
        assert_eq!(doctype("scan.png", "image", "", Some("id")), Some("id"));
    }
}
