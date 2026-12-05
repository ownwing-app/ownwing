import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore

/// Calendar's card on the OwnWing hub: today's date and the next events of the week.
public struct CalendarHubCard: View {
    let model: CalendarModel
    public init(model: CalendarModel) { self.model = model }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                AppMark(.calendar, size: 30)
                Text(t("ios.calendar.app", "Calendar")).font(.system(size: 17, weight: .semibold)).foregroundStyle(Palette.ink)
                Spacer()
                let invites = model.invitations.value?.count ?? 0
                if invites > 0 {
                    Text(t("ios.calendar.hub.invites", "{n, plural, one {# invitation} other {# invitations}}", ["n": invites]))
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(CalTokens.accentText)
                        .padding(.horizontal, 10).frame(height: 26).background(CalTokens.accentSoft, in: Capsule())
                }
            }
            let next = Array((model.upcoming.value ?? []).prefix(3))
            if next.isEmpty {
                Text(model.upcoming.error != nil ? t("ios.calendar.hub.down", "Calendar isn't answering right now.") : t("ios.calendar.hub.idle", "Nothing in the next seven days."))
                    .font(.subheadline).foregroundStyle(Palette.ink3)
            } else {
                VStack(spacing: 8) {
                    ForEach(next, id: \.key) { e in
                        HStack(spacing: 10) {
                            RoundedRectangle(cornerRadius: 2).fill(model.color(e)).frame(width: 4, height: 30)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(e.title).font(.subheadline.weight(.medium)).foregroundStyle(Palette.ink).lineLimit(1)
                                Text(CalFormat.when(e, cal: model.cal)).font(.caption).foregroundStyle(Palette.ink3)
                            }
                            Spacer()
                            Text(Calendar.current.isDateInToday(e.startDate()) ? t("ios.calendar.today", "Today") : CalFormat.shortDay(e.startDate()))
                                .font(.caption).foregroundStyle(Palette.ink3)
                        }
                    }
                }
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        .task { await model.refreshHub() }
    }
}

public extension CalendarModel {
    /// The hub's pull to refresh.
    func refreshHub() async {
        if calendars.value == nil { await loadCalendars() }
        async let u: Void = loadUpcoming()
        async let i: Void = loadInvitations()
        _ = await (u, i)
    }
}
