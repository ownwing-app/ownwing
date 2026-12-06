//! SVG path data as the `path` block takes it (README § 4): `M L H V C Q Z` and, from revision 3, `A`,
//! absolute and relative. Only the syntax is checked. The twin of `pathProblem` in `@ownwing/sdk/ui`.

fn args(c: char) -> Option<usize> {
    Some(match c.to_ascii_lowercase() {
        'm' | 'l' => 2,
        'h' | 'v' => 1,
        'c' => 6,
        'q' => 4,
        'z' => 0,
        'a' => 7,
        _ => return None,
    })
}

/// A number at `i` (sign, digits, fraction, exponent): its end.
fn number(d: &[char], mut i: usize) -> Option<usize> {
    if i < d.len() && (d[i] == '+' || d[i] == '-') {
        i += 1;
    }
    let digits = |mut j: usize| {
        let s = j;
        while j < d.len() && d[j].is_ascii_digit() {
            j += 1;
        }
        (j, j > s)
    };
    let (j, int) = digits(i);
    i = j;
    let mut frac = false;
    if i < d.len() && d[i] == '.' {
        let (j, f) = digits(i + 1);
        frac = f;
        if int || f {
            i = j;
        }
    }
    if !int && !frac {
        return None;
    }
    if i < d.len() && (d[i] == 'e' || d[i] == 'E') {
        let mut j = i + 1;
        if j < d.len() && (d[j] == '+' || d[j] == '-') {
            j += 1;
        }
        let (k, ok) = digits(j);
        if ok {
            i = k;
        }
    }
    Some(i)
}

/// What is wrong with the path data, or `None` when it parses.
pub fn path_problem(d: &str) -> Option<String> {
    let d: Vec<char> = d.chars().collect();
    let n = d.len();
    let mut i = 0;
    let ws = |i: &mut usize| {
        while *i < n && (d[*i].is_whitespace() || d[*i] == ',') {
            *i += 1;
        }
    };
    ws(&mut i);
    if i >= n {
        return Some("is empty".into());
    }
    let mut first = true;
    while i < n {
        let c = d[i];
        let Some(k) = args(c) else {
            return Some(format!("has an unknown command {c:?} at {} (M L H V C Q Z A are known)", i + 1));
        };
        if first && c.to_ascii_lowercase() != 'm' {
            return Some("must start with M".into());
        }
        first = false;
        i += 1;
        if k == 0 {
            ws(&mut i);
            continue;
        }
        let mut count = 0;
        loop {
            ws(&mut i);
            if i >= n || d[i].is_ascii_alphabetic() {
                break;
            }
            for a in 0..k {
                ws(&mut i);
                let flag = c.to_ascii_lowercase() == 'a' && (a == 3 || a == 4);
                let ok = if flag {
                    if i < n && (d[i] == '0' || d[i] == '1') {
                        i += 1;
                        true
                    } else {
                        false
                    }
                } else if let Some(e) = number(&d, i) {
                    i = e;
                    true
                } else {
                    false
                };
                if !ok {
                    return Some(format!("has a bad {} at {}", if flag { "arc flag" } else { "number" }, i + 1));
                }
            }
            count += 1;
        }
        if count == 0 {
            return Some(format!("{c} needs {k} number{} at {}", if k > 1 { "s" } else { "" }, i + 1));
        }
    }
    None
}
