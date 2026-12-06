//! Small name rules: usernames from OwnWing ID, percent-encoding, ids, and file names in exports.

/// An OwnWing username: 2–24 lowercase letters, digits and `-`, starting with a letter.
pub fn valid_username(u: &str) -> bool {
    (2..=24).contains(&u.len()) && u.as_bytes()[0].is_ascii_lowercase() && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Percent-encodes a query value or an RFC 6266 file name: RFC 3986's unreserved characters pass,
/// every other byte is `%XX`.
pub fn pct_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `%XX` back to bytes (a header's file name); anything malformed stays as it is.
pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A new id: the prefix (`n`, `f`, `a`, `v`), `_`, and ten base32 characters.
pub fn new_id(prefix: &str) -> String {
    const A: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut b = [0u8; 10];
    getrandom::fill(&mut b).expect("random bytes");
    format!("{prefix}_{}", b.iter().map(|x| A[(*x as usize) % 32] as char).collect::<String>())
}

/// An id as the API takes it: a known prefix and 1–40 safe characters (nothing that reaches a path).
pub fn valid_id(prefix: char, s: &str) -> bool {
    let mut c = s.chars();
    c.next() == Some(prefix) && c.next() == Some('_') && (3..=42).contains(&s.len()) && s[2..].bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A title as a file name: no separators or control characters, at most 80 characters.
pub fn file_name(title: &str, fallback: &str) -> String {
    let s: String = title.chars().filter(|c| !c.is_control() && !"/\\:*?\"<>|".contains(*c)).take(80).collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { fallback.to_string() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_names() {
        let id = new_id("n");
        assert!(valid_id('n', &id), "{id}");
        assert!(!valid_id('n', "n_../x") && !valid_id('f', &id) && !valid_id('n', "n_"));
        assert_eq!(pct_decode(&pct_encode("été 1/2.md")), "été 1/2.md");
        assert_eq!(file_name("a/b: c", "x"), "ab c");
        assert_eq!(file_name("..", "Note"), "Note");
    }
}
