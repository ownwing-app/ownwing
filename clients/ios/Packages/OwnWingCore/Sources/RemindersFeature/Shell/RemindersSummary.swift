import SwiftUI
import OwnWingCore
import OwnWingUI
import RemindersCore

/// Reminders' card on the OwnWing hub: how many are due today (or overdue), scheduled and flagged.
public struct RemindersHubCard: View {
    let model: RemindersModel
    public init(model: RemindersModel) { self.model = model }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                AppMark(.reminders, size: 30)
                Text(t("ios.reminders.app", "Reminders")).font(.system(size: 17, weight: .semibold)).foregroundStyle(Palette.ink)
                Spacer()
            }
            if let c = model.counts.value {
                HStack(spacing: 10) {
                    ForEach([SmartList.today, .scheduled, .flagged]) { s in
                        VStack(alignment: .leading, spacing: 4) {
                            Image(systemName: s.symbol).font(.system(size: 12, weight: .bold)).foregroundStyle(.white)
                                .frame(width: 24, height: 24).background(Circle().fill(Color(hex: s.color)))
                            Text("\(s.count(in: c))").font(.title3.weight(.bold)).foregroundStyle(Palette.ink).monospacedDigit()
                            Text(s.title).font(.caption).foregroundStyle(Palette.ink3)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(10)
                        .background(Palette.card2, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                }
                Text(c.today == 0 ? t("ios.reminders.hub.clear", "Nothing due today.") : t("ios.reminders.hub.today", "{n, plural, one {# reminder due today} other {# reminders due today}}", ["n": c.today]))
                    .font(.subheadline).foregroundStyle(Palette.ink2)
            } else {
                Text(model.counts.error != nil ? t("ios.reminders.hub.down", "Reminders isn't answering right now.") : t("ios.reminders.hub.idle", "Your to-dos, on your server."))
                    .font(.subheadline).foregroundStyle(Palette.ink3)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        .task { await model.loadCounts() }
    }
}

public extension RemindersModel {
    /// The hub's pull to refresh.
    func refreshHub() async { await loadCounts() }
}
