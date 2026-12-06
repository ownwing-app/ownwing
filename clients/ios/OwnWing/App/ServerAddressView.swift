import SwiftUI
import OwnWingCore
import OwnWingUI

/// The first launch: where this person's OwnWing ID is. Nothing is built in, so anyone's server
/// works: they type the address they sign in at in a browser (`id.example.com`, with or without
/// `https://`). It is checked (OwnWing ID's OpenID discovery has to answer), kept, and then the
/// sign-in screen follows. Each app's address comes from OwnWing ID after sign-in.
struct ServerAddressView: View {
    @Environment(AppModel.self) private var app
    @State private var text = ""
    @State private var busy = false
    @State private var error: String?
    @FocusState private var focused: Bool

    var body: some View {
        SignInPage(title: t("ios.app.signin.welcome", "Welcome to OwnWing"), subtitle: t("ios.app.signin.tagline", "Your agentic private cloud.")) {
            Card {
                VStack(alignment: .leading, spacing: 14) {
                    FieldRow(t("ios.app.signin.your_id", "Your OwnWing ID")) {
                        TextField(t("ios.app.signin.address_placeholder", "id.example.com"), text: $text)
                            .keyboardType(.URL).textContentType(.URL)
                            .textInputAutocapitalization(.never).autocorrectionDisabled()
                            .submitLabel(.continue).onSubmit(submit)
                            .focused($focused)
                    }
                    Text(t("ios.app.signin.address_help", "The address you sign in at in a browser. Whoever runs your OwnWing can tell you."))
                        .font(.footnote).foregroundStyle(Palette.label2)
                    if let error { ErrorLine(error) }
                    Button(action: submit) {
                        if busy { ProgressView().tint(Palette.primaryInk) } else { Text(t("ios.app.signin.continue", "Continue")) }
                    }
                    .buttonStyle(PrimaryButtonStyle())
                    .disabled(ServerSettings.normalize(text) == nil || busy)
                }
            }
            Label(t("ios.app.signin.talks_only", "OwnWing talks only to your server. Nothing goes anywhere else."), systemImage: "lock.fill")
                .font(.footnote).foregroundStyle(Palette.label2).multilineTextAlignment(.center)
        }
    }

    func submit() {
        guard !busy else { return }
        guard let url = ServerSettings.normalize(text) else {
            error = t("ios.app.signin.enter_address", "Enter an address, like id.example.com.")
            return
        }
        busy = true
        error = nil
        Task {
            do {
                try await OwnWingID.check(url)
                Haptics.success()
                await app.setOwnWingID(url)
            } catch {
                Haptics.error()
                self.error = Loadable<Int>.apiError(error).localizedDescription
            }
            busy = false
        }
    }
}
