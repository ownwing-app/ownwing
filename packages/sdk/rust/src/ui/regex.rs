//! The small regular-expression subset `schema.json` uses for `pattern` (anchors, literals, escapes
//! `\s \d \w` and escaped punctuation, classes with ranges and negation, groups, `? * + {n} {n,m}`),
//! so this crate needs no regex dependency. A pattern it doesn't understand panics: the tests
//! compile every pattern of the schema.

#[derive(Debug)]
enum Atom {
    Lit(char),
    Class(bool, Vec<Item>),
    Group(Vec<Rep>),
    Start,
    End,
}

#[derive(Debug)]
enum Item {
    Range(char, char),
    Space,
    Digit,
    Word,
}

#[derive(Debug)]
struct Rep {
    atom: Atom,
    min: usize,
    max: usize,
}

struct Parser {
    s: Vec<char>,
    i: usize,
}

impl Parser {
    fn seq(&mut self, in_group: bool) -> Vec<Rep> {
        let mut out = Vec::new();
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == ')' {
                assert!(in_group, "unbalanced ) in pattern");
                break;
            }
            self.i += 1;
            let atom = match c {
                '^' => Atom::Start,
                '$' => Atom::End,
                '(' => {
                    let g = self.seq(true);
                    assert!(self.s.get(self.i) == Some(&')'), "unclosed ( in pattern");
                    self.i += 1;
                    Atom::Group(g)
                }
                '[' => self.class(),
                '\\' => {
                    let e = self.s[self.i];
                    self.i += 1;
                    match e {
                        's' => Atom::Class(false, vec![Item::Space]),
                        'd' => Atom::Class(false, vec![Item::Digit]),
                        'w' => Atom::Class(false, vec![Item::Word]),
                        c => Atom::Lit(c),
                    }
                }
                c => Atom::Lit(c),
            };
            let (min, max) = self.quantifier();
            out.push(Rep { atom, min, max });
        }
        out
    }

    fn quantifier(&mut self) -> (usize, usize) {
        match self.s.get(self.i) {
            Some('?') => {
                self.i += 1;
                (0, 1)
            }
            Some('*') => {
                self.i += 1;
                (0, usize::MAX)
            }
            Some('+') => {
                self.i += 1;
                (1, usize::MAX)
            }
            Some('{') => {
                let end = self.s[self.i..].iter().position(|c| *c == '}').expect("unclosed { in pattern") + self.i;
                let body: String = self.s[self.i + 1..end].iter().collect();
                self.i = end + 1;
                match body.split_once(',') {
                    Some((a, b)) => (a.parse().unwrap(), if b.is_empty() { usize::MAX } else { b.parse().unwrap() }),
                    None => {
                        let n = body.parse().unwrap();
                        (n, n)
                    }
                }
            }
            _ => (1, 1),
        }
    }

    fn class(&mut self) -> Atom {
        let neg = self.s.get(self.i) == Some(&'^');
        if neg {
            self.i += 1;
        }
        let mut items = Vec::new();
        loop {
            let c = *self.s.get(self.i).expect("unclosed [ in pattern");
            self.i += 1;
            if c == ']' {
                break;
            }
            let lo = if c == '\\' {
                let e = self.s[self.i];
                self.i += 1;
                match e {
                    's' => {
                        items.push(Item::Space);
                        continue;
                    }
                    'd' => {
                        items.push(Item::Digit);
                        continue;
                    }
                    'w' => {
                        items.push(Item::Word);
                        continue;
                    }
                    e => e,
                }
            } else {
                c
            };
            // a range, unless the dash is last
            if self.s.get(self.i) == Some(&'-') && self.s.get(self.i + 1).is_some_and(|n| *n != ']') {
                let hi = self.s[self.i + 1];
                self.i += 2;
                items.push(Item::Range(lo, hi));
            } else {
                items.push(Item::Range(lo, lo));
            }
        }
        Atom::Class(neg, items)
    }
}

fn class_has(neg: bool, items: &[Item], c: char) -> bool {
    let hit = items.iter().any(|it| match it {
        Item::Range(a, b) => *a <= c && c <= *b,
        Item::Space => c.is_whitespace(),
        Item::Digit => c.is_ascii_digit(),
        Item::Word => c.is_ascii_alphanumeric() || c == '_',
    });
    hit != neg
}

fn run(reps: &[Rep], text: &[char], pos: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match reps.split_first() {
        None => k(pos),
        Some((r, rest)) => rep(r, 0, rest, text, pos, k),
    }
}

fn rep(r: &Rep, count: usize, rest: &[Rep], text: &[char], pos: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    if count < r.max {
        let more = match &r.atom {
            Atom::Lit(c) => pos < text.len() && text[pos] == *c && rep(r, count + 1, rest, text, pos + 1, k),
            Atom::Class(neg, items) => pos < text.len() && class_has(*neg, items, text[pos]) && rep(r, count + 1, rest, text, pos + 1, k),
            Atom::Start => pos == 0 && count == 0 && rep(r, 1, rest, text, pos, k),
            Atom::End => pos == text.len() && count == 0 && rep(r, 1, rest, text, pos, k),
            Atom::Group(g) => run(g, text, pos, &mut |p| p != pos && rep(r, count + 1, rest, text, p, k)),
        };
        if more {
            return true;
        }
    }
    count >= r.min && run(rest, text, pos, k)
}

/// Whether `pattern` matches somewhere in `text` (like JavaScript's `RegExp.test`).
pub fn is_match(pattern: &str, text: &str) -> bool {
    let mut p = Parser { s: pattern.chars().collect(), i: 0 };
    let reps = p.seq(false);
    let t: Vec<char> = text.chars().collect();
    (0..=t.len()).any(|start| run(&reps, &t, start, &mut |_| true))
}

#[cfg(test)]
mod tests {
    use super::is_match;

    #[test]
    fn the_subset() {
        assert!(is_match("^=", "=1"));
        assert!(!is_match("^=", "a="));
        assert!(is_match("^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$", "#12abEF"));
        assert!(is_match("^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$", "#12abEF99"));
        assert!(!is_match("^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$", "#12abEF9"));
        assert!(is_match("^/[^\\s]*$", "/api/x?y=1"));
        assert!(!is_match("^/[^\\s]*$", "/api/ x"));
        assert!(is_match("^[a-z][A-Za-z0-9_]{0,63}(\\.[A-Za-z0-9_]{1,64})*$", "draft.start"));
        assert!(!is_match("^[a-z][A-Za-z0-9_]{0,63}$", "Draft"));
        assert!(is_match("^[A-Za-z0-9_.-]{1,64}$", "a-b.c"));
        assert!(is_match("^[a-z]+/[a-z0-9.+*-]+$", "image/*"));
    }
}
