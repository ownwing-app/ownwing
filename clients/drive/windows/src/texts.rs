//! The words for what the drive is doing, and the problems Windows reports, in the person's language.
use crate::logic::Status;
use crate::words::{t, tf};

/// The menu's first line.
pub fn status_line(status: &Status, username: &str) -> String {
    match status {
        Status::SignedOut => t("drive.status.signedout", "Not signed in"),
        Status::Connecting => t("drive.status.connecting", "Connecting…"),
        Status::Connected => tf("drive.status.connected", "Connected as {username}", &[("username", username)]),
        Status::NotConnected => t("drive.status.notconnected", "Not connected"),
        Status::Unreachable(_) => t("drive.status.unreachable", "Can't reach your drive"),
    }
}

/// The tray's tooltip (at most 127 characters): the status line, then the reason when there is one.
pub fn tooltip(status: &Status, username: &str) -> String {
    let mut s = format!("OwnWing Drive\n{}", status_line(status, username));
    if let Status::Unreachable(why) = status {
        s.push('\n');
        s.push_str(why);
    }
    s.chars().take(127).collect()
}

/// What a Windows network error (`WNetAddConnection2W`) means here, in a sentence.
pub fn wnet_problem(code: u32) -> String {
    match code {
        // ERROR_BAD_NET_NAME, ERROR_BAD_NETPATH
        67 | 53 => t("drive.problem.netname", "Windows can't open the drive. Its WebClient service may not be running, or Windows doesn't trust this OwnWing's certificate. OwnWing's computers guide explains how (Your install's certificate)."),
        // ERROR_ALREADY_ASSIGNED
        85 => t("drive.problem.assigned", "That drive letter is already in use. Choose another in Settings."),
        // ERROR_INVALID_PASSWORD, ERROR_LOGON_FAILURE, ERROR_ACCESS_DENIED
        86 | 1326 | 5 => t("drive.problem.password", "OwnWing didn't accept this PC's password. Sign out and sign in again."),
        // ERROR_SESSION_CREDENTIAL_CONFLICT
        1219 => t("drive.problem.conflict", "Windows already has a connection to this drive with other credentials. Disconnect it first."),
        // ERROR_NO_NETWORK, ERROR_NETWORK_UNREACHABLE, ERROR_HOST_UNREACHABLE
        1222 | 1231 | 1232 => t("drive.problem.offline", "There's no network connection."),
        n => tf("drive.problem.other", "Windows said: error {code}", &[("code", &n.to_string())]),
    }
}

/// How big a file Windows' WebClient takes, from `FileSizeLimitInBytes` (`None`: not set, so 50 MB).
pub fn large_files_state(limit: Option<u32>) -> String {
    match limit {
        None => t("drive.large.default", "Windows opens files up to 50 MB on this drive."),
        Some(u32::MAX) => t("drive.large.allowed", "Windows opens files up to 4 GB on this drive."),
        Some(n) => {
            let mb = (n as u64).div_ceil(1 << 20);
            tf("drive.large.some", "Windows opens files up to {size} MB on this drive.", &[("size", &mb.to_string())])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_words() {
        assert_eq!(status_line(&Status::Connected, "alice"), "Connected as alice");
        assert_eq!(status_line(&Status::SignedOut, ""), "Not signed in");
        assert_eq!(status_line(&Status::Connecting, ""), "Connecting…");
        assert_eq!(status_line(&Status::NotConnected, ""), "Not connected");
        assert_eq!(tooltip(&Status::Unreachable("Because".into()), "alice"), "OwnWing Drive\nCan't reach your drive\nBecause");
        assert!(tooltip(&Status::Unreachable("x".repeat(500)), "").chars().count() <= 127);
    }

    #[test]
    fn problems_in_plain_words() {
        assert!(wnet_problem(67).contains("WebClient"));
        assert!(wnet_problem(67).contains("certificate"));
        assert!(wnet_problem(1326).contains("password"));
        assert_eq!(wnet_problem(9999), "Windows said: error 9999");
    }

    #[test]
    fn large_files_words() {
        assert!(large_files_state(None).contains("50 MB"));
        assert!(large_files_state(Some(u32::MAX)).contains("4 GB"));
        assert!(large_files_state(Some(200 << 20)).contains("200 MB"));
    }
}
