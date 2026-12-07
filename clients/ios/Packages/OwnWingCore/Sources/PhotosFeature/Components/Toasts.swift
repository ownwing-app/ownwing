import SwiftUI
import OwnWingUI
import Observation
#if canImport(UIKit)
import UIKit
#endif
import OwnWingCore

/// Toasts with Undo, like the web's sonner toasts (actions.tsx): every change to a file offers
/// Undo for seven seconds.
@MainActor @Observable
final class Toaster {
    struct Toast: Identifiable, Equatable {
        let id = UUID()
        var text: String
        var isError = false
        var undo: (@MainActor () async -> Void)?
        static func == (a: Toast, b: Toast) -> Bool { a.id == b.id && a.text == b.text }
    }

    private(set) var current: Toast?
    private var dismissTask: Task<Void, Never>?

    func show(_ text: String, undo: (@MainActor () async -> Void)? = nil) {
        present(Toast(text: text, undo: undo), seconds: undo == nil ? 3 : 7)
        Haptics.success()
    }

    func error(_ text: String) {
        present(Toast(text: text, isError: true), seconds: 5)
        Haptics.notify(.error)
    }

    private func present(_ t: Toast, seconds: Double) {
        dismissTask?.cancel()
        current = t
        dismissTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(seconds))
            guard !Task.isCancelled else { return }
            self?.current = nil
        }
    }

    func dismiss() { dismissTask?.cancel(); current = nil }

    func runUndo() {
        guard let undo = current?.undo else { return }
        dismiss()
        Task {
            await undo()
            self.show(t("ios.photos.undone", "Undone"))
        }
    }
}

struct ToastHost: ViewModifier {
    let toaster: Toaster
    @Environment(\.photos) private var style

    func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if let toast = toaster.current {
                HStack(spacing: 12) {
                    if toast.isError { Image(systemName: "exclamationmark.circle.fill").foregroundStyle(PhotosTokens.danger) }
                    Text(toast.text).font(.subheadline.weight(.medium)).lineLimit(2)
                    if toast.undo != nil {
                        Spacer(minLength: 8)
                        Button(t("ios.photos.undo", "Undo")) { toaster.runUndo() }.font(.subheadline.weight(.bold)).foregroundStyle(style.accent.text)
                    }
                }
                .padding(.horizontal, 18)
                .padding(.vertical, 14)
                .glassEffect(.regular, in: Capsule())
                .padding(.horizontal, 16)
                .padding(.bottom, 92)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .onTapGesture { toaster.dismiss() }
                .id(toast.id)
            }
        }
        .animation(style.spring, value: toaster.current)
    }
}
