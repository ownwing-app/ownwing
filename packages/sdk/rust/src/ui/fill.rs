//! Fills (README § 3): what an evaluated fill value must look like (a colour, a gradient, from revision 3 a
//! pattern) and the ink rule. The twin of `fill.ts` in `@ownwing/sdk/ui`; both pass `fills` in
//! `packages/contracts/ui/vectors.json`.
use serde_json::{Map, Value};

/// The colour tokens (README § 3).
pub const COLOR_TOKENS: [&str; 30] = [
    "accent", "accentSoft", "ink", "ink2", "ink3", "canvas", "surface", "surface2", "surface3", "line", "lineStrong", "primary", "primaryInk", "danger", "success",
    "warning", "clear", "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray",
];

/// Above this average luminance a fill takes dark ink.
pub const INK_THRESHOLD: f64 = 0.179;

/// red, green, blue (0–255) and alpha (0–1)
pub type Rgba = [f64; 4];

/// `#RRGGBB` or `#RRGGBBAA`.
pub fn parse_hex(s: &str) -> Option<Rgba> {
    let h = s.strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map(f64::from).ok();
    Some([b(0)?, b(2)?, b(4)?, if h.len() == 8 { b(6)? / 255.0 } else { 1.0 }])
}

/// WCAG relative luminance (0–1) of an sRGB colour.
pub fn relative_luminance(r: f64, g: f64, b: f64) -> f64 {
    let lin = |c: f64| {
        let x = c / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// A colour token or a hex colour (expressions are not looked at here).
pub fn is_color_value(v: &Value) -> bool {
    v.as_str().is_some_and(|s| COLOR_TOKENS.contains(&s) || parse_hex(s).is_some())
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

/// The pattern's default gap.
pub const PATTERN_GAP: f64 = 6.0;

fn check_pattern(p: &Value) -> Result<(), String> {
    let Some(p) = p.as_object() else { return Err("a pattern fill is {pattern: {kind, color, ...}}".into()) };
    for k in p.keys() {
        if !["kind", "color", "background", "angle", "gap", "width"].contains(&k.as_str()) {
            return Err(format!("{k} isn't a pattern property"));
        }
    }
    if !matches!(p.get("kind").and_then(Value::as_str), Some("stripes" | "dots" | "grid")) {
        return Err("kind is stripes, dots or grid".into());
    }
    if !p.get("color").is_some_and(is_color_value) {
        return Err("a pattern's color is a token or #RRGGBB[AA], never a gradient".into());
    }
    if p.get("background").is_some_and(|b| !is_color_value(b)) {
        return Err("a pattern's background is a token or #RRGGBB[AA]".into());
    }
    if p.get("angle").is_some_and(|a| !num(a).is_some_and(|a| a.abs() <= 3600.0)) {
        return Err("angle is a number from -3600 to 3600".into());
    }
    if p.get("gap").is_some_and(|g| !num(g).is_some_and(|g| (2.0..=64.0).contains(&g))) {
        return Err("gap is from 2 to 64".into());
    }
    let gap = p.get("gap").and_then(num).unwrap_or(PATTERN_GAP);
    if p.get("width").is_some_and(|w| !num(w).is_some_and(|w| w >= 0.5 && w <= gap)) {
        return Err("width is from 0.5 to the gap".into());
    }
    Ok(())
}

/// Checks an evaluated fill value: a colour, `{gradient: {...}}` or `{pattern: {...}}`. A renderer draws
/// nothing for a fill that isn't ok.
pub fn check_fill(v: &Value) -> Result<(), String> {
    if let Value::String(_) = v {
        return if is_color_value(v) { Ok(()) } else { Err("not a colour token or #RRGGBB[AA]".into()) };
    }
    let Some(m) = v.as_object() else { return Err("not a colour or a gradient".into()) };
    if m.len() == 1 && m.contains_key("pattern") {
        return check_pattern(&m["pattern"]);
    }
    let Some(g) = (m.len() == 1).then(|| m.get("gradient").and_then(Value::as_object)).flatten() else {
        return Err("a gradient fill is {gradient: {...}}, a pattern fill {pattern: {...}}".into());
    };
    check_gradient(g)
}

fn check_gradient(g: &Map<String, Value>) -> Result<(), String> {
    let kind = g.get("kind").and_then(Value::as_str);
    if kind != Some("linear") && kind != Some("radial") {
        return Err("kind is linear or radial".into());
    }
    let linear = kind == Some("linear");
    let allowed: &[&str] = if linear { &["kind", "angle", "stops"] } else { &["kind", "center", "radius", "stops"] };
    for k in g.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("{k} doesn't go with {}", kind.unwrap_or("")));
        }
    }
    if g.get("angle").is_some_and(|a| !num(a).is_some_and(|a| a.abs() <= 3600.0)) {
        return Err("angle is a number from -3600 to 3600".into());
    }
    if g.get("radius").is_some_and(|r| !num(r).is_some_and(|r| r > 0.0 && r <= 4.0)) {
        return Err("radius is above 0 and at most 4".into());
    }
    if let Some(c) = g.get("center") {
        let ok = c.as_object().is_some_and(|c| c.keys().all(|k| k == "x" || k == "y") && c.values().all(|n| num(n).is_some_and(|n| (0.0..=1.0).contains(&n))));
        if !ok {
            return Err("center is {x, y} from 0 to 1".into());
        }
    }
    let Some(stops) = g.get("stops").and_then(Value::as_array).filter(|s| (2..=8).contains(&s.len())) else {
        return Err("a gradient has 2 to 8 stops".into());
    };
    let mut last = 0.0;
    for s in stops {
        let Some(s) = s.as_object().filter(|s| s.keys().all(|k| k == "color" || k == "at")) else { return Err("a stop is {color, at}".into()) };
        if !s.get("color").is_some_and(is_color_value) {
            return Err("a stop's color is a token or #RRGGBB[AA]".into());
        }
        let Some(at) = s.get("at").and_then(num).filter(|a| (0.0..=1.0).contains(a)) else { return Err("a stop's at is from 0 to 1".into()) };
        if at < last {
            return Err("stops go in order of at".into());
        }
        last = at;
    }
    Ok(())
}

/// The luminance of a colour drawn over `backdrop` (alpha below 1 is composited over it).
pub fn color_luminance(c: Rgba, backdrop: Rgba) -> f64 {
    let mix = |i: usize| c[i] * c[3] + backdrop[i] * (1.0 - c[3]);
    relative_luminance(mix(0), mix(1), mix(2))
}

/// The average luminance of a fill (README § 3, The ink rule); a pattern's is its `background`'s (`clear`, the
/// default, is the `surface` token). `resolve` gives the sRGB value of a token or hex; `None` when a colour can't
/// be resolved or the fill is invalid.
pub fn fill_luminance(fill: &Value, resolve: &dyn Fn(&str) -> Option<Rgba>, backdrop: Rgba) -> Option<f64> {
    check_fill(fill).ok()?;
    if let Some(s) = fill.as_str() {
        return resolve(s).map(|c| color_luminance(c, backdrop));
    }
    if let Some(p) = fill.get("pattern") {
        let bg = p.get("background").and_then(Value::as_str).unwrap_or("clear");
        return resolve(bg).map(|c| color_luminance(c, backdrop));
    }
    let stops = fill["gradient"]["stops"].as_array()?;
    let mut ls = Vec::new();
    let mut ats = Vec::new();
    for s in stops {
        ls.push(color_luminance(resolve(s["color"].as_str()?)?, backdrop));
        ats.push(s["at"].as_f64()?);
    }
    let mut sum = ats[0] * ls[0];
    for i in 0..stops.len() - 1 {
        sum += (ats[i + 1] - ats[i]) * ((ls[i] + ls[i + 1]) / 2.0);
    }
    sum += (1.0 - ats[ats.len() - 1]) * ls[ls.len() - 1];
    Some(sum)
}

/// Which ink a fill asks for: `"dark"` above [`INK_THRESHOLD`], else `"light"`.
pub fn ink_on(fill: &Value, resolve: &dyn Fn(&str) -> Option<Rgba>, backdrop: Rgba) -> Option<&'static str> {
    fill_luminance(fill, resolve, backdrop).map(|l| if l > INK_THRESHOLD { "dark" } else { "light" })
}
