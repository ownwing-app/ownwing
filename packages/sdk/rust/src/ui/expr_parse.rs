//! A parser for the expression language (packages/contracts/ui/README.md § 8), enough to check an
//! expression's syntax, its helpers' names and argument counts, and to list the root names it
//! reads. It never evaluates: the web, iPhone and Android renderers do. Mirrors `parse` in
//! `packages/sdk/typescript/src/ui/expr.ts`.
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Characters in one expression's source.
pub const MAX_SOURCE: usize = 4000;
/// Nesting of the parse tree.
pub const MAX_DEPTH: usize = 64;

/// Why an expression doesn't parse, and where (a character index from 0).
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub at: usize,
}

fn err<T>(message: impl Into<String>, at: usize) -> Result<T, ParseError> {
    Err(ParseError { message: message.into(), at })
}

struct Helper {
    min: usize,
    max: usize,
    fns: Vec<usize>,
}

fn helpers() -> &'static HashMap<String, Helper> {
    static H: OnceLock<HashMap<String, Helper>> = OnceLock::new();
    H.get_or_init(|| {
        let v: Value = serde_json::from_str(include_str!("helpers.json")).expect("helpers.json");
        v["helpers"]
            .as_object()
            .expect("helpers")
            .iter()
            .map(|(name, h)| {
                (
                    name.clone(),
                    Helper {
                        min: h["min"].as_u64().unwrap() as usize,
                        max: h["max"].as_u64().map_or(usize::MAX, |m| m as usize),
                        fns: h["fn"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect(),
                    },
                )
            })
            .collect()
    })
}

/// The names of every helper (`packages/contracts/ui/helpers.json`).
pub fn helper_names() -> Vec<&'static str> {
    let mut v: Vec<&str> = helpers().keys().map(String::as_str).collect();
    v.sort_unstable();
    v
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num,
    Str(String),
    Id(String),
    Op(&'static str),
    End,
}

const OPS: [&str; 25] = [
    "=>", "==", "!=", "<=", ">=", "??", "&&", "||", "<", ">", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ".", ":", "!",
];

fn lex(src: &[char]) -> Result<Vec<(Tok, usize)>, ParseError> {
    let mut out = Vec::new();
    let mut i = 0;
    let digits = |from: usize| src[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    while i < src.len() {
        let c = src[i];
        if matches!(c, ' ' | '\t' | '\n' | '\r') {
            i += 1;
            continue;
        }
        let at = i;
        if c.is_ascii_digit() {
            i += digits(i);
            if src.get(i) == Some(&'.') && digits(i + 1) > 0 {
                i += 1 + digits(i + 1);
            }
            if matches!(src.get(i), Some('e' | 'E')) {
                let sign = usize::from(matches!(src.get(i + 1), Some('+' | '-')));
                if digits(i + 1 + sign) > 0 {
                    i += 1 + sign + digits(i + 1 + sign);
                }
            }
            if src.get(i).is_some_and(|c| c.is_ascii_alphabetic() || *c == '_') {
                return err("a number runs into a name", at);
            }
            out.push((Tok::Num, at));
            continue;
        }
        if c == '"' || c == '\'' {
            let mut s = String::new();
            i += 1;
            loop {
                let Some(&ch) = src.get(i) else { return err("a string isn't closed", at) };
                if ch == c {
                    i += 1;
                    break;
                }
                if ch == '\n' {
                    return err("a string runs past the line", at);
                }
                if ch == '\\' {
                    match src.get(i + 1) {
                        Some('\\') => s.push('\\'),
                        Some('\'') => s.push('\''),
                        Some('"') => s.push('"'),
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('r') => s.push('\r'),
                        Some('u') if src.len() >= i + 6 && src[i + 2..i + 6].iter().all(|c| c.is_ascii_hexdigit()) => {
                            let h: String = src[i + 2..i + 6].iter().collect();
                            s.push(char::from_u32(u32::from_str_radix(&h, 16).unwrap()).unwrap_or('\u{fffd}'));
                            i += 6;
                            continue;
                        }
                        _ => return err("an unknown escape", i),
                    }
                    i += 2;
                    continue;
                }
                s.push(ch);
                i += 1;
            }
            out.push((Tok::Str(s), at));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let n = src[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '_').count();
            out.push((Tok::Id(src[i..i + n].iter().collect()), at));
            i += n;
            continue;
        }
        let rest: String = src[i..src.len().min(i + 2)].iter().collect();
        match OPS.iter().find(|o| rest.starts_with(**o)) {
            Some(op) => {
                out.push((Tok::Op(op), at));
                i += op.len();
            }
            None => return err(format!("an unexpected {:?}", c.to_string()), at),
        }
    }
    out.push((Tok::End, src.len()));
    Ok(out)
}

const KEYWORDS: [&str; 6] = ["true", "false", "null", "and", "or", "not"];
const COMPARE: [&str; 6] = ["==", "!=", "<", "<=", ">", ">="];

struct P {
    toks: Vec<(Tok, usize)>,
    p: usize,
    depth: usize,
    names: Vec<String>,
    scopes: Vec<Vec<String>>,
}

type R<T> = Result<T, ParseError>;

fn describe(t: &Tok) -> String {
    match t {
        Tok::Op(o) => (*o).to_string(),
        Tok::Id(s) => s.clone(),
        Tok::Str(s) => s.clone(),
        Tok::Num => "number".into(),
        Tok::End => "end".into(),
    }
}

impl P {
    fn peek(&self) -> &Tok {
        &self.toks[self.p].0
    }
    fn at(&self) -> usize {
        self.toks[self.p].1
    }
    fn is_op(&self, v: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if *o == v)
    }
    fn is_word(&self, v: &str) -> bool {
        matches!(self.peek(), Tok::Id(s) if s == v)
    }
    fn expect(&mut self, v: &str) -> R<()> {
        if !self.is_op(v) {
            return err(format!("expected {v}"), self.at());
        }
        self.p += 1;
        Ok(())
    }
    fn enter(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return err(format!("nested deeper than {MAX_DEPTH}"), self.at());
        }
        Ok(())
    }

    fn expression(&mut self) -> R<()> {
        self.enter()?;
        self.coalesce()?;
        self.depth -= 1;
        Ok(())
    }
    fn coalesce(&mut self) -> R<()> {
        self.or()?;
        while self.is_op("??") {
            self.p += 1;
            self.or()?;
        }
        Ok(())
    }
    fn or(&mut self) -> R<()> {
        self.and()?;
        while self.is_word("or") || self.is_op("||") {
            self.p += 1;
            self.and()?;
        }
        Ok(())
    }
    fn and(&mut self) -> R<()> {
        self.not()?;
        while self.is_word("and") || self.is_op("&&") {
            self.p += 1;
            self.not()?;
        }
        Ok(())
    }
    fn not(&mut self) -> R<()> {
        if self.is_word("not") || self.is_op("!") {
            self.p += 1;
            self.enter()?;
            self.not()?;
            self.depth -= 1;
            return Ok(());
        }
        self.comparison()
    }
    fn is_compare(&self) -> bool {
        matches!(self.peek(), Tok::Op(o) if COMPARE.contains(o))
    }
    fn comparison(&mut self) -> R<()> {
        self.additive()?;
        if self.is_compare() {
            self.p += 1;
            self.additive()?;
            if self.is_compare() {
                return err("comparisons don't chain: use and", self.at());
            }
        }
        Ok(())
    }
    fn additive(&mut self) -> R<()> {
        self.multiplicative()?;
        while self.is_op("+") || self.is_op("-") {
            self.p += 1;
            self.multiplicative()?;
        }
        Ok(())
    }
    fn multiplicative(&mut self) -> R<()> {
        self.unary()?;
        while self.is_op("*") || self.is_op("/") || self.is_op("%") {
            self.p += 1;
            self.unary()?;
        }
        Ok(())
    }
    fn unary(&mut self) -> R<()> {
        if self.is_op("-") {
            self.p += 1;
            self.enter()?;
            self.unary()?;
            self.depth -= 1;
            return Ok(());
        }
        self.postfix()
    }
    fn postfix(&mut self) -> R<()> {
        self.primary()?;
        loop {
            if self.is_op(".") {
                self.p += 1;
                if !matches!(self.peek(), Tok::Id(_)) {
                    return err("expected a name after .", self.at());
                }
                self.p += 1;
            } else if self.is_op("[") {
                self.p += 1;
                self.expression()?;
                self.expect("]")?;
            } else if self.is_op("(") {
                return err("only a helper's name can be called", self.at());
            } else {
                return Ok(());
            }
        }
    }

    /// `x =>` or `(x, y) =>` ahead: consumed, its parameter names returned.
    fn lambda_ahead(&mut self) -> Option<Vec<String>> {
        if let Tok::Id(v) = self.peek() {
            if !KEYWORDS.contains(&v.as_str()) && matches!(self.toks[self.p + 1].0, Tok::Op("=>")) {
                let v = v.clone();
                self.p += 2;
                return Some(vec![v]);
            }
        }
        if self.is_op("(") {
            let mut q = self.p + 1;
            let mut params = Vec::new();
            loop {
                let Tok::Id(a) = &self.toks[q].0 else { return None };
                if KEYWORDS.contains(&a.as_str()) {
                    return None;
                }
                params.push(a.clone());
                match &self.toks[q + 1].0 {
                    Tok::Op(",") => q += 2,
                    Tok::Op(")") => {
                        if matches!(self.toks[q + 2].0, Tok::Op("=>")) {
                            self.p = q + 3;
                            return Some(params);
                        }
                        return None;
                    }
                    _ => return None,
                }
            }
        }
        None
    }

    fn call(&mut self, f: &str, at: usize) -> R<()> {
        let Some(h) = helpers().get(f) else { return err(format!("no helper named {f}"), at) };
        let mut count = 0;
        if !self.is_op(")") {
            loop {
                let pos = count;
                if let Some(params) = self.lambda_ahead() {
                    if !h.fns.contains(&pos) {
                        return err(format!("{f} takes no function in place {}", pos + 1), self.at());
                    }
                    if params.len() > 2 {
                        return err("a function takes one or two names", self.at());
                    }
                    for n in &params {
                        if !n.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') {
                            return err("a function's names start with a small letter", self.at());
                        }
                    }
                    self.scopes.push(params);
                    self.expression()?;
                    self.scopes.pop();
                } else {
                    if h.fns.contains(&pos) {
                        return err(format!("{f} takes a function in place {} (x => …)", pos + 1), self.at());
                    }
                    self.expression()?;
                }
                count += 1;
                if self.is_op(",") {
                    self.p += 1;
                    continue;
                }
                break;
            }
        }
        self.expect(")")?;
        if count < h.min || count > h.max {
            let want = if h.min == h.max {
                h.min.to_string()
            } else if h.max == usize::MAX {
                format!("{} to any number of", h.min)
            } else {
                format!("{} to {}", h.min, h.max)
            };
            return err(format!("{f} takes {want} values"), at);
        }
        Ok(())
    }

    fn primary(&mut self) -> R<()> {
        let (t, at) = self.toks[self.p].clone();
        match t {
            Tok::Num | Tok::Str(_) => {
                self.p += 1;
                Ok(())
            }
            Tok::Id(v) => {
                self.p += 1;
                if matches!(v.as_str(), "true" | "false" | "null") {
                    return Ok(());
                }
                if KEYWORDS.contains(&v.as_str()) {
                    return err(format!("{v} where a value goes"), at);
                }
                if self.is_op("(") {
                    self.p += 1;
                    return self.call(&v, at);
                }
                if !self.scopes.iter().any(|s| s.contains(&v)) && !self.names.contains(&v) {
                    self.names.push(v);
                }
                Ok(())
            }
            Tok::Op("(") => {
                self.p += 1;
                self.expression()?;
                self.expect(")")
            }
            Tok::Op("[") => {
                self.p += 1;
                while !self.is_op("]") {
                    self.expression()?;
                    if !self.is_op(",") {
                        break;
                    }
                    self.p += 1;
                }
                self.expect("]")
            }
            Tok::Op("{") => {
                self.p += 1;
                let mut keys: Vec<String> = Vec::new();
                while !self.is_op("}") {
                    let (key, kat) = self.toks[self.p].clone();
                    let name = match key {
                        Tok::Id(s) | Tok::Str(s) => s,
                        _ => return err("a key is a name or a string", kat),
                    };
                    self.p += 1;
                    self.expect(":")?;
                    if keys.contains(&name) {
                        return err(format!("the key {name} twice"), kat);
                    }
                    keys.push(name);
                    self.expression()?;
                    if !self.is_op(",") {
                        break;
                    }
                    self.p += 1;
                }
                self.expect("}")
            }
            Tok::End => err("the expression ends too soon", at),
            other => err(format!("an unexpected {}", describe(&other)), at),
        }
    }
}

/// Parses one expression (its source without the leading `=`) and returns the root names it reads
/// (`state`, `data`, `item`, …; a lambda's own parameters aren't counted).
pub fn parse(src: &str) -> Result<Vec<String>, ParseError> {
    let chars: Vec<char> = src.chars().collect();
    if chars.len() > MAX_SOURCE {
        return err(format!("longer than {MAX_SOURCE} characters"), 0);
    }
    let toks = lex(&chars)?;
    let mut p = P { toks, p: 0, depth: 0, names: Vec::new(), scopes: Vec::new() };
    p.expression()?;
    if !matches!(p.peek(), Tok::End) {
        return err(format!("an unexpected {}", describe(p.peek())), p.at());
    }
    Ok(p.names)
}
