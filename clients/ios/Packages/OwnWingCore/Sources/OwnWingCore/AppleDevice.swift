import Foundation

/// Which Apple system this build is for (decision 0018): the iPhone app and the Mac app share every module, and the
/// few sentences that name the device have a Mac twin (`<key>_mac`), chosen with `isMac`.
public enum AppleDevice {
    #if os(macOS)
    public static let isMac = true
    #else
    public static let isMac = false
    #endif
}
