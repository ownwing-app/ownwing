import SwiftUI
import OwnWingCore
import OwnWingUI
import ContactsCore

/// Contacts' card on the OwnWing hub: the next birthday, else the favourites, else how many people.
public struct ContactsHubCard: View {
    let model: ContactsModel
    public init(model: ContactsModel) { self.model = model }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 10) {
                AppMark(.contacts, size: 30)
                Text(t("ios.contacts.app", "Contacts")).font(.system(size: 17, weight: .semibold)).foregroundStyle(Palette.ink)
                Spacer()
                if let n = model.contacts.value?.count, n > 0 {
                    Text(t("ios.contacts.hub.count", "{n, plural, one {# contact} other {# contacts}}", ["n": n]))
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(ConTokens.accentText)
                        .padding(.horizontal, 10).frame(height: 26).background(ConTokens.accentSoft, in: Capsule())
                }
            }
            let list = model.contacts.value ?? []
            let birthdays = Array(ConLayout.upcomingBirthdays(list).prefix(3))
            let favorites = Array(list.filter(\.favorite).prefix(5))
            if !birthdays.isEmpty {
                VStack(spacing: 8) {
                    ForEach(birthdays) { b in
                        HStack(spacing: 10) {
                            ContactAvatar(contact: b.contact, size: 30, model: model)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(b.contact.shownName).font(.subheadline.weight(.medium)).foregroundStyle(Palette.ink).lineLimit(1)
                                Text(b.turning.map { t("ios.contacts.hub.turning", "Turns {age}", ["age": $0]) } ?? t("ios.contacts.hub.birthday", "Birthday"))
                                    .font(.caption).foregroundStyle(Palette.ink3)
                            }
                            Spacer()
                            Image(systemName: "gift").font(.caption).foregroundStyle(Palette.ink3)
                            Text(ConFormat.inDays(b.days)).font(.caption).foregroundStyle(Palette.ink3)
                        }
                    }
                }
            } else if !favorites.isEmpty {
                HStack(spacing: 12) {
                    ForEach(favorites) { c in
                        VStack(spacing: 4) {
                            ContactAvatar(contact: c, size: 44, model: model)
                            Text(c.name.given.isEmpty ? c.shownName : c.name.given).font(.caption2).foregroundStyle(Palette.ink3).lineLimit(1)
                        }
                        .frame(width: 52)
                    }
                    Spacer(minLength: 0)
                }
            } else {
                Text(model.contacts.error != nil ? t("ios.contacts.hub.down", "Contacts isn't answering right now.") : t("ios.contacts.hub.idle", "Your people, in one place."))
                    .font(.subheadline).foregroundStyle(Palette.ink3)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.card, in: RoundedRectangle(cornerRadius: Metrics.cardRadius, style: .continuous))
        .task { await model.refreshHub() }
    }
}

public extension ContactsModel {
    /// The hub's pull to refresh.
    func refreshHub() async {
        if headers.isEmpty {
            headers = await api.client.authHeaders()
            baseURL = await api.client.baseURL
        }
        await loadContacts()
    }
}
