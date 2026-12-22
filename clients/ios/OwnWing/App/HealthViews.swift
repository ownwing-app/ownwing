import SwiftUI
import OwnWingCore
import OwnWingUI

// Health's two screens (packages/contracts/health/README.md § The person's yes): the question when an extension that
// reads health data first opens, and Settings › Health.

/// A kind's name and symbol, in both screens.
enum HealthText {
    static func name(_ k: Health.Kind) -> String {
        switch k {
        case .activeEnergy: t("ios.health.kind.active", "Active energy")
        case .restingEnergy: t("ios.health.kind.resting", "Resting energy")
        case .steps: t("ios.health.kind.steps", "Steps")
        case .workouts: t("ios.health.kind.workouts", "Workouts")
        case .weight: t("ios.health.kind.weight", "Weight")
        case .bodyFat: t("ios.health.kind.body_fat", "Body fat")
        }
    }

    static func symbol(_ k: Health.Kind) -> (String, IconChip.Tone) {
        switch k {
        case .activeEnergy: ("flame.fill", .red)
        case .restingEnergy: ("bed.double.fill", .indigo)
        case .steps: ("figure.walk", .green)
        case .workouts: ("dumbbell.fill", .blue)
        case .weight: ("scalemass.fill", .purple)
        case .bodyFat: ("percent", .teal)
        }
    }

    static func kinds(_ link: HealthCenter.Link) -> String {
        link.request.read.map(name).formatted(.list(type: .and).locale(I18n.locale))
    }
}

/// `Connect Sample Notes to Apple Health?`: what it reads, where it goes, Connect or Not now.
struct HealthConnectSheet: View {
    let link: HealthCenter.Link
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var working = false

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                Image(systemName: "heart.fill")
                    .font(.system(size: 34, weight: .semibold)).foregroundStyle(.pink)
                    .frame(width: 72, height: 72)
                    .background(Palette.card, in: .rect(cornerRadius: 18, style: .continuous))
                    .accessibilityHidden(true)
                VStack(spacing: 8) {
                    Text(t("ios.health.ask", "Connect {app} to Apple Health?", ["app": link.name]))
                        .font(.title2.bold()).multilineTextAlignment(.center)
                        .accessibilityAddTraits(.isHeader)
                    Text(t("ios.health.ask_body", "It goes from this iPhone straight to {app} on your own server. OwnWing only reads: it never changes your health data.", ["app": link.name]))
                        .font(.subheadline).foregroundStyle(Palette.label2).multilineTextAlignment(.center)
                }
                VStack(spacing: 0) {
                    ForEach(Array(link.request.read.enumerated()), id: \.element) { i, k in
                        if i > 0 { Divider().padding(.leading, 57) }
                        SettingLabel(HealthText.name(k)) { IconChip(HealthText.symbol(k).0, HealthText.symbol(k).1) }
                            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                            .padding(.horizontal, 16)
                    }
                }
                .background(Palette.card, in: .rect(cornerRadius: 20, style: .continuous))
            }
            .padding(.horizontal, 20).padding(.top, 32).padding(.bottom, 16)
        }
        .safeAreaInset(edge: .bottom) {
            VStack(spacing: 6) {
                Button {
                    working = true
                    Task { await app.health.connect(link); dismiss() }
                } label: {
                    Text(t("ios.health.connect", "Connect")).font(.headline).foregroundStyle(.white).frame(maxWidth: .infinity, minHeight: 34)
                }
                .buttonStyle(.borderedProminent).buttonBorderShape(.capsule).controlSize(.large)
                .disabled(working)
                .accessibilityIdentifier("health.connect")
                Button(t("ios.health.not_now", "Not now")) { app.health.disconnect(link); dismiss() }
                    .frame(minHeight: 44)
                    .disabled(working)
                    .accessibilityIdentifier("health.not_now")
            }
            .padding(.horizontal, 20).padding(.top, 8)
        }
        .shellBackground()
        .presentationDetents([.large])
        .interactiveDismissDisabled()
    }
}

/// Settings › Health: each extension that reads it, on or off, what it reads and when it last went.
struct HealthSettingsPage: View {
    @Environment(AppModel.self) private var app

    var center: HealthCenter { app.health }

    var body: some View {
        List {
            ForEach(center.links) { link in
                Section {
                    Toggle(isOn: Binding(get: { center.isOn(link) }, set: { on in
                        Haptics.selection()
                        if on { Task { await center.connect(link) } } else { center.disconnect(link) }
                    })) {
                        SettingLabel(link.name) { NotificationMark(appID: link.id, size: 29, color: link.color) }
                    }
                    .accessibilityIdentifier("health.app.\(link.id)")
                    if center.isOn(link) {
                        LabeledContent(t("ios.health.last_sent", "Last sent"), value: center.lastSent(link).map { agoText($0.timeIntervalSince1970 * 1000) } ?? t("ios.health.never", "Not yet"))
                        Button { Task { await center.connect(link) } } label: {
                            HStack {
                                Text(t("ios.health.sync_now", "Sync now"))
                                Spacer()
                                if center.sending.contains(link.id) { ProgressView() }
                            }
                        }
                        .disabled(center.sending.contains(link.id))
                        .accessibilityIdentifier("health.sync.\(link.id)")
                    }
                } footer: {
                    VStack(alignment: .leading, spacing: 6) {
                        if let problem = problem(link) { Text(problem).accessibilityIdentifier("health.problem.\(link.id)") }
                        Text(t("ios.health.reads", "{app} reads: {kinds}.", ["app": link.name, "kinds": HealthText.kinds(link)]))
                    }
                }
            }
            Section {} footer: {
                Text(t("ios.health.footer", "Each day's totals go from this iPhone to the app on your own server, when OwnWing opens and now and then in the background. To allow or refuse one kind, open the Health app, tap your picture, then Apps."))
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(t("ios.health.title", "Health"))
        .navigationBarTitleDisplayMode(.inline)
        #if DEBUG
        // dev route settings/health/ask: the first-open question
        .sheet(isPresented: .constant(app.devMode && ProcessInfo.processInfo.environment["OWNWING_DEV_ROUTE"] == "settings/health/ask")) { HealthConnectSheet(link: HealthCenter.sample) }
        #endif
    }

    func problem(_ link: HealthCenter.Link) -> String? {
        switch center.outcomes[link.id] {
        case .nothing: t("ios.health.nothing", "Apple Health has nothing to send yet, or OwnWing isn't allowed to read it.")
        case .locked: t("ios.health.locked", "This iPhone was locked. It goes the next time you open OwnWing.")
        case .failed(let why): t("ios.health.failed", "It couldn't be sent: {why}", ["why": why])
        case .sent, nil: nil
        }
    }
}
