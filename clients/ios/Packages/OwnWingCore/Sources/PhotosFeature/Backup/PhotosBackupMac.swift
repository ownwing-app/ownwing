#if os(macOS)
import SwiftUI
import OwnWingCore
import PhotosCore

// Phone backup and "Free up space" are the iPhone's (its photo library, its background tasks, its
// storage): on the Mac they don't exist. These stand-ins keep the shared screens and the app's
// shell free of `#if`: they draw nothing and do nothing. The pages and rows that lead to the
// backup are left out on the Mac (Settings, More, the account menu).

@MainActor
public final class PhotosBackup {
    public static let shared = PhotosBackup()
    public struct Connection: Sendable {
        public let makeAPI: @Sendable () -> PhotosAPI
        public let reconnect: @Sendable () async -> Bool
        public init(makeAPI: @escaping @Sendable () -> PhotosAPI, reconnect: @escaping @Sendable () async -> Bool) {
            self.makeAPI = makeAPI; self.reconnect = reconnect
        }
    }
    private init() {}
    public func configure(_ c: Connection) {}
    public func launch() {}
    public func signedOut() async {}
    public func kick(after seconds: Double = 0.3) {}
    public func foreground() {}
    public func sessionRenewed() {}
    public var asksAfterSignIn: Bool { false }
}

struct BackupHomePill: View { var body: some View { EmptyView() } }
struct FreeUpButton: View { var body: some View { EmptyView() } }
struct BackupAvatarRing: View { var body: some View { EmptyView() } }

extension View {
    func photosFreeUpHost() -> some View { self }
}
#endif
