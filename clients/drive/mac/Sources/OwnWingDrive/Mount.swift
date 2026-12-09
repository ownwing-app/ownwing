// Files in Finder: macOS's own WebDAV client (NetFS), with no dialog of its own, so the drive is the
// same one Finder › Connect to Server makes (docs/computers.md). It shows under Locations.
import AppKit
import DriveCore
import Foundation
import NetFS
import OwnWingCore

enum Mount {
    /// Where `dav` is mounted now, if it is.
    static func current(_ dav: URL) -> URL? {
        let keys: [URLResourceKey] = [.volumeURLForRemountingKey]
        let volumes = FileManager.default.mountedVolumeURLs(includingResourceValuesForKeys: keys, options: [.skipHiddenVolumes]) ?? []
        return volumes.first { v in
            guard let r = try? v.resourceValues(forKeys: Set(keys)).volumeURLForRemounting else { return false }
            return same(r, dav)
        }
    }

    static func same(_ a: URL, _ b: URL) -> Bool {
        func key(_ u: URL) -> String {
            var s = u.absoluteString.lowercased()
            while s.hasSuffix("/") { s.removeLast() }
            if let user = u.user?.lowercased() { s = s.replacingOccurrences(of: "\(user)@", with: "") }
            return s
        }
        return key(a) == key(b)
    }

    /// Mounts `dav` in /Volumes with the app password; the mount point.
    static func mount(_ dav: URL, user: String, password: String) async throws -> URL {
        if let here = current(dav) { return here }
        let result: (Int32, [String]) = await Task.detached {
            var points: Unmanaged<CFArray>?
            let open = NSMutableDictionary()
            open[kNAUIOptionKey] = kNAUIOptionNoUI
            let rc = NetFSMountURLSync(dav as CFURL, nil, user as CFString, password as CFString, open, nil, &points)
            let list = (points?.takeRetainedValue() as? [String]) ?? []
            return (rc, list)
        }.value
        let (rc, points) = result
        if rc == 0, let p = points.first { return URL(fileURLWithPath: p) }
        if rc == EEXIST, let here = current(dav) { return here }
        throw DriveError(.unreachable, words(rc, dav))
    }

    static func unmount(_ point: URL) async throws {
        try await FileManager.default.unmountVolume(at: point, options: [.withoutUI])
    }

    /// NetFS's answer in words.
    static func words(_ rc: Int32, _ dav: URL) -> String {
        let host = Address.label(dav)
        switch rc {
        case EAUTH, EACCES, EPERM:
            return t("drive.error.refused", "Files refused this Mac's app password. Sign out and sign in again in Settings.")
        case ETIMEDOUT, EHOSTUNREACH, ENETUNREACH, ECONNREFUSED, ENOENT:
            return t("drive.error.unreachable", "Can't reach {host}.", ["host": host])
        default:
            return t("drive.error.mount", "Finder couldn't connect the drive at {host} (error {code}). If your install uses its own certificate, this Mac must trust it first.", ["host": host, "code": String(rc)])
        }
    }
}
