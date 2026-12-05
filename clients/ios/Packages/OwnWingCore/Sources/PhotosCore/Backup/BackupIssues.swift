import Foundation
import OwnWingCore

// Needs a look: why a photo did not go through, in plain words, and what can be done about it.
// The phone keeps only the last error's words (from the NAS, PhotoKit or itself), so the kind is
// read from them; every message the server or the phone writes is covered by a test.

/// What went wrong, grouped by what fixes it.
public enum BackupIssueKind: String, CaseIterable, Hashable, Sendable {
    /// The original is only in iCloud and could not be downloaded.
    case iCloud
    /// The photo was deleted from the iPhone meanwhile.
    case gone
    /// It arrived damaged or cut short: sending it again fixes it.
    case damaged
    /// The NAS refused this kind of file (an edited render it can't take, an odd type or name).
    case unsupported
    /// Over the 50 GB per file limit.
    case tooBig
    /// The NAS is full, or this person's backup space is.
    case full
    /// Paused for this iPhone from Photos (the web or another phone).
    case paused
    /// The NAS was busy or out of reach: it goes by itself later.
    case busy
    case other

    public static func of(_ message: String) -> BackupIssueKind {
        let m = message.lowercased()
        func has(_ words: String...) -> Bool { words.contains { m.contains($0) } }
        if has("no longer on the iphone", "this item is no longer") { return .gone }
        if has("icloud", "phphotoserrordomain error 3164", "network access", "cloudphotolibrary") { return .iCloud }
        if has("too big") { return .tooBig }
        if has("almost full", "backup space is full", "not enough space") { return .full }
        if has("paused in photos") { return .paused }
        if has("damaged", "checksum", "wrong size", "upload failed", "not finished within a week", "chunk") { return .damaged }
        if has("is not the photo or video", "cannot be a", "nothing in this item", "needs its own role", "file name", "extension") { return .unsupported }
        if has("busy", "too many photos in flight", "try again", "timed out", "offline", "could not connect", "isn't answering", "network connection") { return .busy }
        return .other
    }

    /// The section title on Needs a look.
    public var title: String {
        switch self {
        case .iCloud: return t("ios.photos.issue.icloud", "Only in iCloud")
        case .gone: return t("ios.photos.issue.gone", "No longer on this iPhone")
        case .damaged: return t("ios.photos.issue.damaged", "Arrived damaged")
        case .unsupported: return t("ios.photos.issue.unsupported", "Refused by your server")
        case .tooBig: return t("ios.photos.issue.too_big", "Too big")
        case .full: return t("ios.photos.gate.server_full", "Your server is full")
        case .paused: return t("ios.photos.gate.paused_in_photos", "Paused in OwnWing Photos")
        case .busy: return t("ios.photos.issue.busy", "Couldn't reach your server")
        case .other: return t("ios.photos.issue.other", "Something else")
        }
    }

    /// What happened and what helps, under the section.
    public var advice: String {
        switch self {
        case .iCloud: return t("ios.photos.issue.icloud_help", "The full-size file is in iCloud and didn't download. Opening it in Photos downloads it; then try again.")
        case .gone: return t("ios.photos.issue.gone_help", "These were deleted from this iPhone before they went up. Nothing to back up; remove them from the list.")
        case .damaged: return t("ios.photos.issue.damaged_help", "The file changed or broke on its way. Sending it again almost always works.")
        case .unsupported: return t("ios.photos.issue.unsupported_help", "Your server didn't accept the file it got. The original, without iPhone edits, usually goes through; or leave it out.")
        case .tooBig: return t("ios.photos.issue.too_big_help", "Files over 50 GB can't be backed up. Leave it out, or copy it to your server another way.")
        case .full: return t("ios.photos.issue.full_help", "Backup waits until there's space. Free some on your server, or ask for more backup space, then try again.")
        case .paused: return t("ios.photos.issue.paused_help", "Backup from this iPhone was paused in OwnWing Photos. Resume it here.")
        case .busy: return t("ios.photos.issue.busy_help", "OwnWing Photos tries again by itself, waiting a little longer each time. Try now if your server is reachable.")
        case .other: return t("ios.photos.issue.other_help", "Try again; if it keeps failing, leave it out.")
        }
    }

    /// The fixes it offers, best first.
    public func fixes(_ s: BackupSettings) -> [BackupFix] {
        switch self {
        case .iCloud: return [.openPhotos, .retry, .skip]
        case .gone: return [.remove]
        case .damaged: return [.retry, .skip]
        case .unsupported: return s.edits == .edited ? [.sendOriginal, .retry, .skip] : [.retry, .skip]
        case .tooBig: return [.skip]
        case .full: return [.retry, .skip]
        case .paused: return [.resume, .skip]
        case .busy: return [.retry, .skip]
        case .other: return [.retry, .skip]
        }
    }
}

/// One way to deal with a photo on Needs a look.
public enum BackupFix: String, CaseIterable, Hashable, Sendable {
    /// Send it again now.
    case retry
    /// Back up this one as the original (no iPhone edits), whatever the setting says.
    case sendOriginal
    /// Open Photos, which downloads the file from iCloud.
    case openPhotos
    /// Resume backup for this iPhone (paused in Photos).
    case resume
    /// Leave it out of the backup; listed under Skipped by you, where it can come back.
    case skip
    /// Gone from the phone: drop it from the list.
    case remove

    public var label: String {
        switch self {
        case .retry: return t("ios.photos.fix.retry", "Try again now")
        case .sendOriginal: return t("ios.photos.fix.original", "Back up the original instead")
        case .openPhotos: return t("ios.photos.fix.open_photos", "Open Photos to download it")
        case .resume: return t("ios.photos.fix.resume", "Resume backup")
        case .skip: return t("ios.photos.fix.skip", "Don't back up this one")
        case .remove: return t("ios.photos.fix.remove", "Remove from the list")
        }
    }

    /// The same fix for every photo in a section.
    public var allLabel: String {
        switch self {
        case .retry: return t("ios.photos.fix.retry_all", "Try all again")
        case .sendOriginal: return t("ios.photos.fix.original_all", "Back up all as originals")
        case .openPhotos: return t("ios.photos.fix.open_photos_all", "Open Photos")
        case .resume: return t("ios.photos.fix.resume", "Resume backup")
        case .skip: return t("ios.photos.fix.skip_all", "Don't back up these")
        case .remove: return t("ios.photos.fix.remove_all", "Remove all")
        }
    }

    public var symbol: String {
        switch self {
        case .retry: return "arrow.clockwise"
        case .sendOriginal: return "photo"
        case .openPhotos: return "photo.on.rectangle"
        case .resume: return "play.fill"
        case .skip: return "minus.circle"
        case .remove: return "xmark.circle"
        }
    }

    /// Fixes that act on the photo itself (not on the whole backup or another app).
    public var perPhoto: Bool { self != .openPhotos && self != .resume }
}
