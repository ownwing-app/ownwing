//! Keyboard shortcuts (packages/contracts/ui/README.md § 4.4, revision 3): an author's string to its canonical
//! form, or why it is refused. The twin of `parseShortcut` in `@ownwing/sdk/ui`; both pass `shortcuts`
//! in `packages/contracts/ui/vectors.json`.

/// Why a shortcut is refused (the vectors name these).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutRefusal {
    /// not one or two steps, an empty part
    Syntax,
    /// not mod, ctrl, alt or shift, or given twice
    Modifier,
    /// not in the list of keys
    Key,
    /// the system's or the browser's own
    Refused,
}

impl ShortcutRefusal {
    /// The name `vectors.json` uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Modifier => "modifier",
            Self::Key => "key",
            Self::Refused => "refused",
        }
    }
}

/// One step of a shortcut: modifiers and a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutStep {
    pub modifier: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

/// A shortcut that passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// lowercase, modifiers in the order mod, ctrl, alt, shift, steps joined by a space
    pub canonical: String,
    pub steps: Vec<ShortcutStep>,
    /// some step has none of mod, ctrl, alt: it only fires when no text field has focus
    pub bare: bool,
}

const MODIFIERS: [&str; 4] = ["mod", "ctrl", "alt", "shift"];
const NAMED_KEYS: [&str; 12] = ["enter", "escape", "space", "backspace", "delete", "up", "down", "left", "right", "slash", "period", "comma"];

/// Canonical single steps no shortcut may take: clipboard and editing keys, the app's and the browser's own, a bare escape.
pub const REFUSED_SHORTCUTS: [&str; 26] = [
    "mod+c", "mod+v", "mod+x", "mod+z", "mod+shift+z", "mod+y", "mod+a", "mod+q", "mod+w", "mod+t", "mod+shift+t", "mod+n", "mod+shift+n", "mod+r",
    "mod+shift+r", "mod+l", "mod+h", "mod+m", "mod+p", "mod+f", "mod+0", "f5", "f11", "f12", "mod+tab", "escape",
];

fn is_key(k: &str) -> bool {
    if NAMED_KEYS.contains(&k) {
        return true;
    }
    let mut it = k.chars();
    match (it.next(), it.next()) {
        (Some(c), None) => c.is_ascii_lowercase() || c.is_ascii_digit(),
        _ => k.strip_prefix('f').is_some_and(|n| !n.starts_with('0') && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()) && n.parse::<u8>().is_ok_and(|n| (1..=12).contains(&n))),
    }
}

/// Parses `"Shift+Mod+K"` or `"g i"`; the error says why not and in words what is wrong.
pub fn parse_shortcut(input: &str) -> Result<Shortcut, (ShortcutRefusal, String)> {
    use ShortcutRefusal::{Key, Modifier, Refused, Syntax};
    if input.is_empty() {
        return Err((Syntax, "a shortcut is one or two steps".into()));
    }
    let lower = input.to_lowercase();
    let raw: Vec<&str> = lower.split(' ').collect();
    if raw.len() > 2 {
        return Err((Syntax, "a shortcut is one step or a chord of two".into()));
    }
    let (mut steps, mut canon) = (Vec::new(), Vec::new());
    for part in raw {
        if part.is_empty() {
            return Err((Syntax, "steps are separated by exactly one space".into()));
        }
        let mut bits: Vec<&str> = part.split('+').collect();
        if bits.iter().any(|b| b.is_empty()) {
            return Err((Syntax, format!("\"{part}\" has an empty part")));
        }
        let key = bits.pop().unwrap_or("");
        let mut have = [false; 4];
        for m in bits {
            let Some(i) = MODIFIERS.iter().position(|x| *x == m) else {
                return Err((Modifier, format!("{m} isn't a modifier (mod, ctrl, alt, shift)")));
            };
            if have[i] {
                return Err((Modifier, format!("{m} is given twice")));
            }
            have[i] = true;
        }
        let mut text: Vec<&str> = MODIFIERS.iter().zip(have).filter(|(_, h)| *h).map(|(m, _)| *m).collect();
        text.push(key);
        let text = text.join("+");
        if REFUSED_SHORTCUTS.contains(&text.as_str()) {
            return Err((Refused, format!("{text} belongs to the system or the browser")));
        }
        if !is_key(key) {
            return Err((Key, format!("{key} isn't a key a shortcut can use")));
        }
        steps.push(ShortcutStep { modifier: have[0], ctrl: have[1], alt: have[2], shift: have[3], key: key.to_string() });
        canon.push(text);
    }
    let bare = steps.iter().any(|s| !s.modifier && !s.ctrl && !s.alt);
    Ok(Shortcut { canonical: canon.join(" "), steps, bare })
}

/// The canonical form of a shortcut, or `None` when it is refused.
pub fn normalize_shortcut(input: &str) -> Option<String> {
    parse_shortcut(input).ok().map(|s| s.canonical)
}
