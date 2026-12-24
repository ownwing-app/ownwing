import SwiftUI
import OwnWingCore

/// "Sample Notes isn't in French yet. Showing English.": said once, quietly, to someone who chose a language the
/// app they're in doesn't speak (decision 0024; the web's LanguageNotice.tsx, Android's `LanguageNotice`).
/// Closing it keeps it closed on this iPhone, for that app, until they choose another language.
public struct LanguageNotice: ViewModifier {
    let id: String
    let app: String
    let speaks: (String) -> Bool
    let bottom: CGFloat
    @AppStorage private var closed: String

    public init(id: String, app: String, bottom: CGFloat, speaks: @escaping (String) -> Bool) {
        self.id = id; self.app = app; self.bottom = bottom; self.speaks = speaks
        _closed = AppStorage(wrappedValue: "", "ownwing.language.notice.\(id)")
    }

    public func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if let n = LanguageCoverage.notice(app: app, chosen: I18n.chosen, speaks: speaks), closed != n.tag {
                ToastBar(n.text, symbol: "globe") {
                    Button { withAnimation(OwnWingMotion.everyday) { closed = n.tag } } label: {
                        Image(systemName: "xmark").font(.footnote.weight(.semibold)).frame(width: 44, height: 44).contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(t("language.notice.close", "Dismiss"))
                    .accessibilityIdentifier("language.notice.close")
                }
                .padding(.horizontal, 16)
                .padding(.bottom, bottom)
                .frame(maxWidth: 520)
                .transition(.opacity)
                .accessibilityElement(children: .contain)
            }
        }
    }
}

public extension View {
    /// `speaks`: the languages the app has, by code (an extension: `I18n.speaksTags(languages)`); `bottom`: clear of its tab bar.
    func languageNotice(id: String, app: String, bottom: CGFloat = 16, speaks: @escaping (String) -> Bool = I18n.speaks) -> some View {
        modifier(LanguageNotice(id: id, app: app, bottom: bottom, speaks: speaks))
    }
}
