#if os(iOS)
import UIKit
#else
import AppKit
#endif
import OwnWingCore

/// Asks for the OwnWing passcode (or a two-step code) over whatever is on screen, for a step-up on
/// a phone that has no step-up key yet. UIKit's alert, so it shows above any module sheet too; on the
/// Mac, AppKit's, as a sheet on the window in front.
@MainActor
enum StepUpPrompt {
    #if os(macOS)
    /// The typed text, or nil when cancelled.
    static func ask(title: String, message: String, code: Bool = false) async -> String? {
        let a = NSAlert()
        a.messageText = title
        a.informativeText = message
        let frame = NSRect(x: 0, y: 0, width: 240, height: 24)
        let field: NSTextField = code ? NSTextField(frame: frame) : NSSecureTextField(frame: frame)
        field.placeholderString = code ? t("ios.app.stepup.code", "6-digit code") : t("ios.app.stepup.passcode", "Passcode")
        field.contentType = code ? .oneTimeCode : .password
        a.accessoryView = field
        a.addButton(withTitle: t("ios.app.stepup.continue", "Continue"))
        a.addButton(withTitle: t("ios.app.stepup.cancel", "Cancel"))
        a.window.initialFirstResponder = field
        let answer: NSApplication.ModalResponse
        if let window = NSApp.keyWindow ?? NSApp.mainWindow {
            answer = await a.beginSheetModal(for: window)
        } else {
            answer = a.runModal()
        }
        guard answer == .alertFirstButtonReturn else { return nil }
        let text = field.stringValue.trimmingCharacters(in: .whitespaces)
        return text.isEmpty ? nil : text
    }
    #else
    /// The typed text, or nil when cancelled.
    static func ask(title: String, message: String, code: Bool = false) async -> String? {
        guard let top = topController() else { return nil }
        return await withCheckedContinuation { (c: CheckedContinuation<String?, Never>) in
            let a = UIAlertController(title: title, message: message, preferredStyle: .alert)
            a.addTextField { f in
                f.isSecureTextEntry = !code
                f.placeholder = code ? t("ios.app.stepup.code", "6-digit code") : t("ios.app.stepup.passcode", "Passcode")
                f.keyboardType = code ? .numberPad : .default
                f.textContentType = code ? .oneTimeCode : .password
            }
            a.addAction(UIAlertAction(title: t("ios.app.stepup.cancel", "Cancel"), style: .cancel) { _ in c.resume(returning: nil) })
            let go = UIAlertAction(title: t("ios.app.stepup.continue", "Continue"), style: .default) { [weak a] _ in
                let text = a?.textFields?.first?.text?.trimmingCharacters(in: .whitespaces) ?? ""
                c.resume(returning: text.isEmpty ? nil : text)
            }
            a.addAction(go)
            // the main action in OwnWing's blue, over any module's own colours
            a.preferredAction = go
            a.view.tintColor = UIColor(named: "AccentColor")
            top.present(a, animated: true)
        }
    }

    private static func topController() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        var vc = scene?.keyWindow?.rootViewController
        while let p = vc?.presentedViewController, !p.isBeingDismissed { vc = p }
        return vc
    }
    #endif
}
