import Foundation
#if canImport(LocalAuthentication)
import LocalAuthentication
#endif

/// What this phone unlocks with: Face ID, Touch ID or Optic ID (the iPhone passcode otherwise).
/// The one place a screen asks, so no text names "Face ID" on a phone that has Touch ID.
public enum Biometry {
    public static var current: (name: String, symbol: String) {
        #if canImport(LocalAuthentication)
        let ctx = LAContext()
        var e: NSError?
        _ = ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &e)
        switch ctx.biometryType {
        case .faceID: return ("Face ID", "faceid")
        case .touchID: return ("Touch ID", "touchid")
        case .opticID: return ("Optic ID", "opticid")
        default: return ((AppleDevice.isMac ? t("ios.app.lock.iphone_passcode_mac", "your Mac's password") : t("ios.app.lock.iphone_passcode", "your iPhone passcode")), "lock.fill")
        }
        #else
        return (t("ios.core.biometry.generic", "quick sign-in"), "lock.fill")
        #endif
    }
    /// For a sentence: "Open with {biometry}".
    public static var name: String { current.name }
    /// An SF Symbol: faceid, touchid, opticid or lock.fill.
    public static var symbol: String { current.symbol }
    /// What OwnWing records for this phone: faceid, touchid, opticid or passcode.
    public static var code: String {
        switch symbol { case "faceid": "faceid"; case "touchid": "touchid"; case "opticid": "opticid"; default: "passcode" }
    }
    /// Face ID, Touch ID or Optic ID is set up.
    public static var available: Bool { symbol != "lock.fill" }
}
