//! The words for what the drive is doing, in the person's language.
use crate::logic::Status;
use crate::words::t;

/// The menu's first line.
pub fn status_line(status: &Status) -> String {
    match status {
        Status::SignedOut => t("drive.status.signedout", "Not signed in"),
        Status::Connecting => t("drive.status.connecting", "Connecting…"),
        Status::Syncing => t("drive.status.syncing", "Syncing…"),
        Status::UpToDate => t("drive.status.uptodate", "Up to date"),
        Status::Paused => t("drive.status.paused", "Paused"),
        Status::Problems(_) => t("drive.status.problems", "Some items couldn't sync"),
        Status::Unreachable(_) => t("drive.status.unreachable", "Can't reach your drive"),
    }
}

/// The tray's tooltip (at most 127 characters): the status line, then the reason when there is one.
pub fn tooltip(status: &Status) -> String {
    let mut s = format!("OwnWing Drive\n{}", status_line(status));
    if let Status::Unreachable(why) | Status::Problems(why) = status {
        s.push('\n');
        s.push_str(why);
    }
    s.chars().take(127).collect()
}

/// A conflicting copy's name: `{name}` (without its extension) and `{device}` (this PC), then the
/// extension: "Report (ALICE-PC).pdf".
pub fn conflict_template() -> String {
    t("drive.sync.conflict", "{name} ({device})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_words() {
        assert_eq!(status_line(&Status::UpToDate), "Up to date");
        assert_eq!(status_line(&Status::Syncing), "Syncing…");
        assert_eq!(status_line(&Status::SignedOut), "Not signed in");
        assert_eq!(status_line(&Status::Paused), "Paused");
        assert_eq!(status_line(&Status::Connecting), "Connecting…");
        assert_eq!(status_line(&Status::Problems("x".into())), "Some items couldn't sync");
        assert_eq!(tooltip(&Status::Unreachable("Because".into())), "OwnWing Drive\nCan't reach your drive\nBecause");
        assert_eq!(tooltip(&Status::UpToDate), "OwnWing Drive\nUp to date");
        assert!(tooltip(&Status::Problems("x".repeat(500))).chars().count() <= 127);
    }
}
