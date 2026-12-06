//! What a file or folder may be called, and the "(2)" that keeps both when a name is taken.
use unicode_normalization::UnicodeNormalization;

use crate::lang::t;

/// The longest name, in bytes (the filesystem's limit).
pub const MAX_NAME: usize = 255;

/// A name people chose, cleaned (NFC, trimmed), or why it can't be used. Names never hold a path:
/// no `/`, no NUL or control characters, not `.` or `..`.
pub fn clean(name: &str) -> Result<String, String> {
    let n: String = name.nfc().collect();
    let n = n.trim().to_string();
    if n.is_empty() {
        return Err(t("files.err.give_it_a_name", "Give it a name.", &[]));
    }
    if n == "." || n == ".." {
        return Err(t("files.err.that_name_is_reserved", "That name is reserved.", &[]));
    }
    if n.contains('/') || n.contains('\\') {
        return Err(t("files.err.a_name_can_t_contain_or", "A name can't contain / or \\.", &[]));
    }
    if n.chars().any(|c| c.is_control()) {
        return Err(t("files.err.a_name_can_t_contain_control_characters", "A name can't contain control characters.", &[]));
    }
    if n.len() > MAX_NAME {
        return Err(t("files.err.that_name_is_too_long", "That name is too long.", &[]));
    }
    Ok(n)
}

/// The key names are compared by: two names that differ only by case are the same name in Files,
/// so Finder and Windows clients never meet both.
pub fn fold(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// `n`-th alternative of a name: "report.pdf" → "report (2).pdf", "Photos" → "Photos (2)".
pub fn numbered(name: &str, n: u32, folder: bool) -> String {
    let (stem, ext) = split_ext(name, folder);
    let mut out = format!("{stem} ({n}){ext}");
    while out.len() > MAX_NAME {
        // shorten the stem, on a character boundary
        let mut s: String = stem.chars().collect();
        let cut = out.len() - MAX_NAME;
        for _ in 0..cut {
            s.pop();
        }
        out = format!("{s} ({n}){ext}");
    }
    out
}

/// "a.tar.gz" keeps ".gz" as its extension; dotfiles and folders have none.
pub fn split_ext(name: &str, folder: bool) -> (&str, &str) {
    if folder {
        return (name, "");
    }
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 && name.len() - i <= 10 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// Names a folder of the drive never shows: Finder and Windows leftovers, Files' own `.files/`
/// (trash, uploads) and the NAS's recycle bin and index folders.
pub fn hidden(name: &str) -> bool {
    name == ".DS_Store"
        || name.starts_with("._")
        || name == "Thumbs.db"
        || name == "desktop.ini"
        || name == ".files-tmp"
        || name == ".files"
        || name == "#recycle"
        || name == "#snapshot"
        || name == "@eaDir"
}

/// Names My Drive's top level never shows: it is the person's home folder on the NAS, so anything
/// starting with `.`, `#` or `@` there is a system folder (Files' `.files/`, the recycle bin…).
pub fn hidden_at_top(name: &str) -> bool {
    hidden(name) || name.starts_with('.') || name.starts_with('#') || name.starts_with('@')
}

/// A top-level folder another OwnWing app keeps in each person's home: its name there is kept for
/// that app (nothing else can take it, and the folder can't be renamed, moved or trashed).
#[derive(Clone, Debug, PartialEq)]
pub struct AppFolder {
    /// the app's id (`photos`, or an extension's manifest id): the API's `app`
    pub app: String,
    /// the folder's name at the top of the home, as the app makes it
    pub name: String,
    /// Files only reads it (the app's database names its files by path): open, download, star;
    /// no upload, rename, move, trash or new folder inside
    pub readonly: bool,
}

/// The app folders Files knows: Photos' library (built in: Photos is a core app; fully usable,
/// changes show in Photos too), then those `OWNWING_APP_FOLDERS` lists.
#[derive(Clone, Debug)]
pub struct AppFolders(Vec<AppFolder>);

impl AppFolders {
    /// `OWNWING_APP_FOLDERS`: comma-separated `<id>=<Folder>[:ro]` (`./ownwing` writes it from the
    /// added extensions' manifests), e.g. `notes=Notes:ro,pomodoro=Pomodoro`. An entry that can't be one
    /// (a bad id or name, Photos', a name or id listed twice) is left out and named in the warnings.
    pub fn parse(v: &str) -> (AppFolders, Vec<String>) {
        let mut all = vec![AppFolder { app: "photos".into(), name: "Photos".into(), readonly: false }];
        let mut warnings = vec![];
        for entry in v.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            let Some((id, rest)) = entry.split_once('=') else {
                warnings.push(format!("{entry:?}: not <id>=<Folder>[:ro]"));
                continue;
            };
            let (id, rest) = (id.trim(), rest.trim());
            let (folder, readonly) = match rest.strip_suffix(":ro") {
                Some(f) => (f.trim(), true),
                None => (rest, false),
            };
            let id_ok = (1..=64).contains(&id.len()) && id.as_bytes()[0].is_ascii_lowercase() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            let name = match clean(folder) {
                Ok(n) if id_ok && !hidden_at_top(&n) => n,
                _ => {
                    warnings.push(format!("{entry:?}: not <id>=<Folder>[:ro] (an id of a-z, 0-9 and -, a folder name)"));
                    continue;
                }
            };
            if all.iter().any(|a| a.app == id || fold(&a.name) == fold(&name)) {
                warnings.push(format!("{entry:?}: that app or folder is already an app folder"));
                continue;
            }
            all.push(AppFolder { app: id.into(), name, readonly });
        }
        (AppFolders(all), warnings)
    }

    /// The app folder a top-level folder named `name` is (any case).
    pub fn of(&self, name: &str) -> Option<&AppFolder> {
        let f = fold(name);
        self.0.iter().find(|a| fold(&a.name) == f)
    }

    /// No app folders at all: the family space (`<users>/_family/Files`) belongs to no app.
    pub fn none() -> AppFolders {
        AppFolders(vec![])
    }
}

/// A username from OwnWing ID, safe as a folder name (the same rule OwnWing ID enforces).
pub fn valid_username(u: &str) -> bool {
    (2..=24).contains(&u.len()) && u.as_bytes()[0].is_ascii_lowercase() && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Percent-encodes a query value or an RFC 6266 file name: RFC 3986's unreserved characters pass,
/// every other byte is `%XX`. Files' one encoder (sign-in URLs, `Content-Disposition`).
pub fn pct_encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for bad in ["", "  ", ".", "..", "a/b", "../x", "a\\b", "a\0b", "tab\tname", &"x".repeat(256)] {
            assert!(clean(bad).is_err(), "{bad:?}");
        }
        assert_eq!(clean("  Résumé.pdf ").unwrap(), "Résumé.pdf");
        // NFD (as macOS sends it) becomes NFC
        assert_eq!(clean("Re\u{301}sume\u{301}").unwrap(), "Résumé");
        assert_eq!(clean(".env").unwrap(), ".env");
        assert_eq!(fold("Rapport.PDF"), fold("rapport.pdf"));
    }

    #[test]
    fn keep_both() {
        assert_eq!(numbered("report.pdf", 2, false), "report (2).pdf");
        assert_eq!(numbered("archive.tar.gz", 3, false), "archive.tar (3).gz");
        assert_eq!(numbered("Photos.2024", 2, true), "Photos.2024 (2)");
        assert_eq!(numbered(".env", 2, false), ".env (2)");
        assert!(numbered(&format!("{}.txt", "é".repeat(126)), 12, false).len() <= MAX_NAME);
    }

    #[test]
    fn hidden_names() {
        for h in [".files", "#recycle", "@eaDir", ".DS_Store", "._x"] {
            assert!(hidden(h) && hidden_at_top(h), "{h}");
        }
        for h in [".config", ".bashrc", "#snapshot-old", "@tmp"] {
            assert!(hidden_at_top(h) && !hidden(h), "{h}");
        }
        assert!(!hidden(".env") && !hidden_at_top("Documents"));
    }

    #[test]
    fn app_folders() {
        let (apps, warnings) = AppFolders::parse(" sample-notes=Sample Notes:ro , pomodoro=Pomodoro,,bad,Up=Up,x=.hidden,y=photos,z=pomodoro,pomodoro=Other");
        assert_eq!(warnings.len(), 6, "{warnings:?}");
        let notes = apps.of("SAMPLE NOTES").unwrap();
        assert_eq!((notes.app.as_str(), notes.name.as_str(), notes.readonly), ("sample-notes", "Sample Notes", true));
        assert_eq!(apps.of("pomodoro").map(|a| (a.app.as_str(), a.readonly)), Some(("pomodoro", false)));
        assert_eq!(apps.of("Photos").map(|a| (a.app.as_str(), a.readonly)), Some(("photos", false)));
        assert!(apps.of("Archive").is_none() && apps.of("Other").is_none());
        let (none, warnings) = AppFolders::parse("");
        assert!(warnings.is_empty() && none.of("photos").is_some() && none.0.len() == 1);
    }
}
