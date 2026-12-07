import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore
import RemindersCore

/// The month: weeks of seven days, each day with its first events as coloured bars (the web's
/// month grid); a tap on a day lists it below, a tap on an event opens it.
struct MonthView: View {
    @Environment(CalendarModel.self) private var model
    @State private var picked: Date?

    var body: some View {
        let cal = model.cal
        let weeks = CalLayout.month(model.focus, calendar: cal)
        let month = cal.component(.month, from: model.focus)
        ScrollView {
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    ForEach(weeks.first ?? [], id: \.self) { d in
                        Text(CalFormat.weekdayShort(d)).font(.caption2.weight(.semibold)).foregroundStyle(Palette.ink3).frame(maxWidth: .infinity)
                    }
                }
                .padding(.bottom, 4)
                ForEach(weeks, id: \.self) { week in
                    HStack(spacing: 0) {
                        ForEach(week, id: \.self) { d in
                            dayCell(d, inMonth: cal.component(.month, from: d) == month, cal: cal)
                        }
                    }
                    Divider()
                }
                if let p = picked ?? (cal.isDate(Date(), equalTo: model.focus, toGranularity: .month) ? Date() : nil) {
                    DayList(day: p).padding(.top, 12)
                }
            }
            .padding(.horizontal, 8)
        }
        .gesture(DragGesture(minimumDistance: 30).onEnded { v in
            if abs(v.translation.width) > abs(v.translation.height) { picked = nil; model.step(v.translation.width < 0 ? 1 : -1) }
        })
    }

    func dayCell(_ d: Date, inMonth: Bool, cal: Calendar) -> some View {
        let events = model.events(on: d)
        let today = cal.isDateInToday(d)
        let selected = picked.map { cal.isDate($0, inSameDayAs: d) } ?? false
        return Button {
            if selected { model.openDay(d) } else { picked = d }
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(CalFormat.dayNumber(d))
                    .font(.footnote.weight(today ? .bold : .regular))
                    .foregroundStyle(today ? Color.white : inMonth ? Palette.ink : Palette.ink3)
                    .frame(width: 24, height: 24)
                    .background(Circle().fill(today ? CalTokens.accent : selected ? Palette.card2 : .clear))
                ForEach(events.prefix(3), id: \.key) { e in
                    Text(e.title.isEmpty ? t("ios.calendar.untitled", "New event") : e.title)
                        .font(.system(size: Metrics.type(10), weight: .medium))
                        .lineLimit(1)
                        .padding(.horizontal, 3)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .foregroundStyle(e.allDay ? Color.white : model.color(e))
                        .background(RoundedRectangle(cornerRadius: 3).fill(e.allDay ? model.color(e) : model.color(e).opacity(0.12)))
                }
                if events.count > 3 {
                    Text(t("ios.calendar.more", "+{n} more", ["n": events.count - 3])).font(.system(size: Metrics.type(9))).foregroundStyle(Palette.ink3)
                }
                Spacer(minLength: 0)
            }
            .frame(maxWidth: .infinity, minHeight: 78, alignment: .topLeading)
            .padding(2)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(CalFormat.day(d))
    }
}

#if os(macOS)
/// The month on the Mac, as Calendar draws it: the weeks fill the window, thin lines between the days, each day's
/// number at its cell's top trailing corner (today's in the accent's circle), its first events as 11 pt chips; a
/// click on an event opens it, a click on a day picks it, a second click opens the day.
struct MacMonthView: View {
    @Environment(CalendarModel.self) private var model
    @State private var picked: Date?

    var body: some View {
        let cal = model.cal
        let weeks = CalLayout.month(model.focus, calendar: cal)
        let month = cal.component(.month, from: model.focus)
        VStack(spacing: 0) {
            HStack(spacing: 0) {
                ForEach(weeks.first ?? [], id: \.self) { d in
                    Text(CalFormat.string(d, "EEE")).font(.subheadline).foregroundStyle(Palette.ink3)
                        .frame(maxWidth: .infinity, alignment: .trailing).padding(.trailing, 8)
                }
            }
            .padding(.bottom, 4)
            Divider()
            GeometryReader { g in
                let rowHeight = g.size.height / CGFloat(max(weeks.count, 1))
                let fits = max(0, Int((rowHeight - 26) / 17))
                // a timed event's time beside its title when the day is wide enough for both
                let showTime = g.size.width / 7 >= 150
                VStack(spacing: 0) {
                    ForEach(weeks, id: \.self) { week in
                        HStack(spacing: 0) {
                            ForEach(Array(week.enumerated()), id: \.element) { i, d in
                                cell(d, inMonth: cal.component(.month, from: d) == month, fits: fits, showTime: showTime, cal: cal)
                                if i < week.count - 1 { Divider() }
                            }
                        }
                        .frame(height: rowHeight)
                        Divider()
                    }
                }
            }
        }
    }

    func cell(_ d: Date, inMonth: Bool, fits: Int, showTime: Bool, cal: Calendar) -> some View {
        let events = model.events(on: d)
        let today = cal.isDateInToday(d)
        let selected = picked.map { cal.isDate($0, inSameDayAs: d) } ?? false
        let shown = events.count > fits ? max(0, fits - 1) : events.count
        return VStack(alignment: .leading, spacing: 2) {
            Text(CalFormat.dayNumber(d))
                .font(.body.weight(today ? .semibold : .regular)).monospacedDigit()
                .foregroundStyle(today ? Color.white : inMonth ? Palette.ink : Palette.ink3)
                .padding(.horizontal, 5).frame(minWidth: 22, minHeight: 20)
                .background(Capsule().fill(today ? CalTokens.accent : .clear))
                .frame(maxWidth: .infinity, alignment: .trailing)
            ForEach(events.prefix(shown), id: \.key) { e in
                Button { model.path.append(.event(e)) } label: { chip(e, showTime: showTime, cal: cal) }
                    .buttonStyle(.plain)
            }
            if events.count > shown {
                Text(t("ios.calendar.more", "+{n} more", ["n": events.count - shown])).font(.subheadline).foregroundStyle(Palette.ink3)
                    .padding(.leading, 4)
            }
            Spacer(minLength: 0)
        }
        .padding(4)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(selected ? Palette.card2.opacity(0.7) : .clear)
        .contentShape(Rectangle())
        .onTapGesture { if selected { model.openDay(d) } else { picked = d } }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(CalFormat.day(d))
    }

    /// An event in a day: an all-day one as a filled bar; a timed one as its colour's dot, its title and its time.
    func chip(_ e: CalEvent, showTime: Bool, cal: Calendar) -> some View {
        let color = model.color(e)
        let title = e.title.isEmpty ? t("ios.calendar.untitled", "New event") : e.title
        return HStack(spacing: 4) {
            if e.allDay {
                Text(title).foregroundStyle(.white).lineLimit(1)
            } else {
                Circle().fill(color).frame(width: 6, height: 6)
                Text(title).foregroundStyle(Palette.ink).lineLimit(1)
                if showTime {
                    Spacer(minLength: 2)
                    Text(CalFormat.time(e.startDate(cal))).foregroundStyle(Palette.ink3).lineLimit(1).monospacedDigit()
                }
            }
        }
        .font(.subheadline)
        .padding(.horizontal, 4).frame(height: 15)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 3).fill(e.allDay ? color : .clear))
        .contentShape(Rectangle())
    }
}
#endif

/// One day's events as rows (under the month, and in the list).
struct DayList: View {
    let day: Date
    @Environment(CalendarModel.self) private var model

    var body: some View {
        let events = model.events(on: day)
        VStack(alignment: .leading, spacing: 8) {
            Text(CalFormat.day(day)).font(.headline).foregroundStyle(Palette.ink)
            if events.isEmpty {
                Text(t("ios.calendar.no_events", "No events")).font(.subheadline).foregroundStyle(Palette.ink3)
            }
            ForEach(events, id: \.key) { e in EventRow(event: e) }
        }
        .padding(.horizontal, 8)
    }
}

/// An event as a row: its colour, title, time and where.
struct EventRow: View {
    let event: CalEvent
    @Environment(CalendarModel.self) private var model

    var body: some View {
        Button { model.path.append(.event(event)) } label: {
            HStack(spacing: 12) {
                RoundedRectangle(cornerRadius: 2).fill(model.color(event)).frame(width: 4)
                VStack(alignment: .leading, spacing: 2) {
                    Text(event.title.isEmpty ? t("ios.calendar.untitled", "New event") : event.title)
                        .font(.body.weight(.medium)).foregroundStyle(Palette.ink).lineLimit(2)
                    HStack(spacing: 6) {
                        Text(CalFormat.when(event, cal: model.cal))
                        if !event.location.isEmpty { Text("·"); Text(event.location).lineLimit(1) }
                    }
                    .font(.subheadline).foregroundStyle(Palette.ink3)
                }
                Spacer(minLength: 0)
                if event.myStatus == .needsAction {
                    Image(systemName: "envelope.badge").foregroundStyle(CalTokens.accentText)
                }
                if event.repeats { Image(systemName: "repeat").font(.caption).foregroundStyle(Palette.ink3) }
            }
            #if os(macOS)
            // a Mac list's two-line row (13 pt over 11 pt), no card around it
            .padding(.vertical, 3)
            .contentShape(Rectangle())
            #else
            .padding(12)
            .background(Palette.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            #endif
        }
        .buttonStyle(.plain)
    }
}

/// A week (seven columns) or a day (one): the all-day events on top, then the hours with each
/// timed event in its lane, the now line on today. A day also lists today's reminders.
struct CalTimeline: View {
    let days: [Date]
    @Environment(CalendarModel.self) private var model
    static let hour: CGFloat = 52
    static let gutter: CGFloat = 44
    /// the scrolled content, where a drag's position is read (it stays put while a block moves)
    static let space = "calTimeline"

    var body: some View {
        let cal = model.cal
        VStack(spacing: 0) {
            if days.count > 1 {
                HStack(spacing: 0) {
                    Color.clear.frame(width: Self.gutter, height: 1)
                    ForEach(days, id: \.self) { d in
                        Button { model.openDay(d) } label: {
                            VStack(spacing: 2) {
                                Text(AppleDevice.isMac ? CalFormat.string(d, "EEE") : CalFormat.weekdayShort(d)).font(.caption2).foregroundStyle(Palette.ink3)
                                Text(CalFormat.dayNumber(d)).font(.subheadline.weight(.semibold))
                                    .foregroundStyle(cal.isDateInToday(d) ? Color.white : Palette.ink)
                                    .frame(width: 28, height: 28)
                                    .background(Circle().fill(cal.isDateInToday(d) ? CalTokens.accent : .clear))
                            }
                            .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.bottom, 4)
            }
            allDayStrip(cal)
            if days.count == 1, !model.todayReminders.isEmpty {
                remindersStrip
            }
            Divider()
            ScrollViewReader { proxy in
                ScrollView {
                    ZStack(alignment: .topLeading) {
                        hours
                        HStack(alignment: .top, spacing: 0) {
                            Color.clear.frame(width: Self.gutter)
                            ForEach(Array(days.enumerated()), id: \.element) { i, d in
                                DayColumn(day: d, index: i, count: days.count)
                                    // the Mac's week: a thin line between the days, as Calendar's
                                    .overlay(alignment: .leading) { if AppleDevice.isMac && days.count > 1 { Rectangle().fill(.separator).frame(width: 1) } }
                            }
                        }
                    }
                    .frame(height: Self.hour * 24)
                    .coordinateSpace(name: Self.space)
                }
                .onAppear { proxy.scrollTo(8, anchor: .top) }
            }
        }
        .gesture(DragGesture(minimumDistance: 30).onEnded { v in
            if abs(v.translation.width) > abs(v.translation.height) * 1.5 { model.step(v.translation.width < 0 ? 1 : -1) }
        })
    }

    var hours: some View {
        VStack(spacing: 0) {
            ForEach(0..<24, id: \.self) { h in
                HStack(alignment: .top, spacing: 4) {
                    Text(hourLabel(h)).font(.system(size: Metrics.type(10))).foregroundStyle(Palette.ink3).frame(width: Self.gutter - 4, alignment: .trailing).offset(y: -6)
                    VStack { Divider() }
                }
                .frame(height: Self.hour, alignment: .top)
                .id(h)
            }
        }
    }

    func hourLabel(_ h: Int) -> String {
        guard h > 0, let d = model.cal.date(bySettingHour: h, minute: 0, second: 0, of: Date()) else { return "" }
        return CalFormat.string(d, "j")
    }

    @ViewBuilder func allDayStrip(_ cal: Calendar) -> some View {
        let all = days.map { d in model.events(on: d).filter(\.allDay) }
        if all.contains(where: { !$0.isEmpty }) {
            HStack(alignment: .top, spacing: 0) {
                Text(t("ios.calendar.all_day", "All day")).font(.system(size: Metrics.type(9))).foregroundStyle(Palette.ink3).frame(width: Self.gutter)
                ForEach(Array(days.enumerated()), id: \.offset) { i, _ in
                    VStack(spacing: 2) {
                        ForEach(all[i], id: \.key) { e in
                            Button { model.path.append(.event(e)) } label: {
                                Text(e.title).font(.system(size: Metrics.type(11), weight: .medium)).lineLimit(1).foregroundStyle(.white)
                                    .padding(.horizontal, 4).padding(.vertical, 2)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(RoundedRectangle(cornerRadius: 4).fill(model.color(e)))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, 1)
                }
            }
            .padding(.vertical, 4)
        }
    }

    /// Today's reminders (`GET /api/reminders?smart=today`), listed above the hours as the web's
    /// panel beside the day: the title, and when it is due when that has a time.
    var remindersStrip: some View {
        VStack(alignment: .leading, spacing: 4) {
            Label(t("ios.calendar.reminders_today", "Today's reminders"), systemImage: "checklist").font(.caption.weight(.semibold)).foregroundStyle(Palette.ink3)
            ScrollView {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(model.todayReminders) { r in
                        HStack(spacing: 8) {
                            Image(systemName: "circle").foregroundStyle(Palette.ink3)
                            Text(r.title).font(.subheadline).foregroundStyle(Palette.ink).lineLimit(1)
                            Spacer()
                            if let due = r.dueDate(model.cal), !r.dueIsDay {
                                Text(CalFormat.time(due)).font(.caption).monospacedDigit()
                                    .foregroundStyle(ReminderRules.overdue(r) ? Palette.danger : Palette.ink3)
                            } else if ReminderRules.overdue(r) {
                                Text(t("ios.calendar.overdue", "Overdue")).font(.caption).foregroundStyle(Palette.danger)
                            }
                        }
                    }
                }
            }
            .frame(maxHeight: 96)
            .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.horizontal, 16).padding(.vertical, 6)
    }
}

/// The list: the next days holding events, each with its events (the web's agenda).
struct AgendaView: View {
    @Environment(CalendarModel.self) private var model

    var body: some View {
        let days = CalLayout.agenda(model.shown, from: model.focus, days: 31, calendar: model.cal)
        #if os(macOS)
        // the Mac's list: a full-width list, each day a section header in small secondary type
        List {
            ForEach(days, id: \.day) { d in
                Section {
                    ForEach(d.events, id: \.key) { e in EventRow(event: e) }
                } header: {
                    Text(CalFormat.day(d.day))
                        .foregroundStyle(model.cal.isDateInToday(d.day) ? CalTokens.accentText : Palette.ink3)
                }
            }
        }
        .listStyle(.inset)
        .scrollContentBackground(.hidden) // the calendar's background under the header and the list alike
        .measuresArrivingSections(empty: days.isEmpty)
        .overlay {
            if days.isEmpty && !model.events(in: model.visibleRange).isLoading {
                MessageView(symbol: "calendar", title: t("ios.calendar.list_empty", "Nothing in the next month"))
            }
        }
        #else
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 18) {
                if days.isEmpty && !model.events(in: model.visibleRange).isLoading {
                    MessageView(symbol: "calendar", title: t("ios.calendar.list_empty", "Nothing in the next month"))
                        .padding(.top, 40)
                }
                ForEach(days, id: \.day) { d in
                    VStack(alignment: .leading, spacing: 8) {
                        Text(CalFormat.day(d.day)).font(.headline)
                            .foregroundStyle(model.cal.isDateInToday(d.day) ? CalTokens.accentText : Palette.ink)
                        ForEach(d.events, id: \.key) { e in EventRow(event: e) }
                    }
                }
            }
            .padding(16)
        }
        #endif
    }
}

/// One day's column of the timeline: its events as blocks in lanes, the now line, and the
/// gestures the web's grid has (`views.tsx`): a long press on an empty slot starts an event that
/// follows the finger down (it opens in the editor on release), a long press on a block lifts it to
/// move (to another day too, in a week), and its bottom handle changes its end. Everything snaps to
/// a quarter of an hour (`CalDrag`); the change is saved as the editor saves it.
struct DayColumn: View {
    let day: Date
    let index: Int
    let count: Int
    @Environment(CalendarModel.self) private var model
    @State private var drag: Drag?
    @State private var lastSnap: Double = .nan

    enum Drag: Equatable {
        case create(anchor: Double, to: Double?)
        case move(key: String, minutes: Double, days: Int)
        case resize(key: String, minutes: Double)
    }

    private var hour: CGFloat { CalTimeline.hour }
    private func y(_ minutes: Double) -> CGFloat { CGFloat(minutes) / 60 * hour }
    private func minutes(_ yy: CGFloat) -> Double { Double(yy / hour * 60) }

    var body: some View {
        let cal = model.cal
        let placed = CalLayout.lanes(model.events(on: day), calendar: cal)
        GeometryReader { g in
            ZStack(alignment: .topLeading) {
                // a tap on an empty hour: a new event there; a long press: one that follows the finger
                VStack(spacing: 0) {
                    ForEach(0..<24, id: \.self) { h in
                        Color.clear.contentShape(Rectangle()).frame(height: hour)
                            .onTapGesture {
                                if let s = cal.date(bySettingHour: h, minute: 0, second: 0, of: day), let target = CalGroups.defaultTarget(model.calendarList, kind: .events) {
                                    model.sheet = .editor(.new(calendar: target.id, start: s, cal: cal), nil)
                                }
                            }
                    }
                }
                .gesture(createGesture(cal))
                ForEach(placed, id: \.event.key) { p in block(p, width: g.size.width, cal: cal) }
                if case .create(let anchor, let to) = drag { ghost(anchor: anchor, to: to, cal: cal) }
                if cal.isDateInToday(day) {
                    let now = Date().timeIntervalSince(cal.startOfDay(for: day)) / 3600
                    Rectangle().fill(CalTokens.accent).frame(height: 2).offset(y: CGFloat(now) * hour)
                }
            }
        }
        .frame(maxWidth: .infinity)
        .background(GeometryReader { g in Color.clear.onChange(of: g.size.width, initial: true) { _, w in columnWidth = w } })
        .zIndex(drag == nil ? 0 : 1)
        #if DEBUG
        .task(id: model.shown.count) {
            guard let kind = CalendarModel.devDrag, cal.isDateInToday(day), drag == nil else { return }
            let first = model.events(on: day).first { editable($0) }
            switch kind {
            case "create": drag = .create(anchor: 10 * 60, to: 11 * 60 + 40)
            case "move": if let e = first { drag = .move(key: e.key, minutes: 60, days: 0) }
            case "resize": if let e = first { drag = .resize(key: e.key, minutes: 45) }
            default: break
            }
        }
        #endif
    }

    // MARK: blocks

    func editable(_ e: CalEvent) -> Bool { !e.allDay && !e.readonly && (model.calendar(e.calendar)?.writable ?? false) }

    @ViewBuilder func block(_ p: CalLayout.Placed, width: CGFloat, cal: Calendar) -> some View {
        let e = p.event
        let m = CalLayout.minutes(e, on: day, calendar: cal)
        let w = width / CGFloat(max(1, p.lanes))
        let live = liveTimes(e, cal)
        let top = live.map { CalDrag.frame(start: $0.start, end: $0.end, day: day, calendar: cal).start } ?? m.start
        let bottom = live.map { CalDrag.frame(start: $0.start, end: $0.end, day: day, calendar: cal).end } ?? m.end
        let dayShift: CGFloat = { if case .move(let k, _, let d) = drag, k == e.key { return CGFloat(d) * width } else { return 0 } }()
        let lifted = isDragging(e)
        let color = model.color(e)
        VStack(alignment: .leading, spacing: 1) {
            if let live, bottom - top < 40 {
                Text("\(e.title) \(CalFormat.range(live.start, live.end))").font(.system(size: Metrics.type(10), weight: .semibold)).lineLimit(1)
            } else {
                Text(e.title).font(.system(size: Metrics.type(11), weight: .semibold)).lineLimit(2).minimumScaleFactor(0.75)
            }
            if let live, bottom - top >= 40 {
                Text(CalFormat.range(live.start, live.end)).font(.system(size: Metrics.type(10), weight: .medium)).lineLimit(1).minimumScaleFactor(0.8)
            } else if live == nil, m.end - m.start >= 45 {
                Text(CalFormat.time(e.startDate(cal))).font(.system(size: Metrics.type(10))).lineLimit(1).minimumScaleFactor(0.8)
            }
        }
        .foregroundStyle(color)
        .padding(.vertical, 3).padding(.leading, 7).padding(.trailing, 3) // clear of the 3 pt bar
        .frame(width: max(0, w - 2), height: max(14, y(bottom - top) - 2), alignment: .topLeading)
        .background(RoundedRectangle(cornerRadius: 5).fill(color.opacity(lifted ? 0.32 : 0.16)))
        .overlay(alignment: .leading) { Rectangle().fill(color).frame(width: 3) }
        .overlay(alignment: .bottom) {
            if editable(e) { resizeHandle(e, color: color, cal: cal, height: y(bottom - top)) }
        }
        .clipShape(RoundedRectangle(cornerRadius: 5))
        .shadow(color: .black.opacity(lifted ? 0.25 : 0), radius: 8, y: 3)
        .scaleEffect(lifted ? 1.02 : 1)
        .offset(x: CGFloat(p.lane) * w + 1 + dayShift, y: y(top) + 1)
        .zIndex(lifted ? 2 : 0)
        .animation(.snappy(duration: 0.12), value: top)
        .onTapGesture { model.path.append(.event(e)) }
        .gesture(moveGesture(e, cal), including: editable(e) ? .all : .subviews)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }

    /// Its bottom edge: a thin grip, a taller area to grab it.
    func resizeHandle(_ e: CalEvent, color: Color, cal: Calendar, height: CGFloat) -> some View {
        Color.clear.frame(height: min(18, height / 2)).frame(maxWidth: .infinity)
            .overlay(alignment: .bottom) { if height >= 40 { Capsule().fill(color.opacity(0.7)).frame(width: 22, height: 3).padding(.bottom, 3) } }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 2, coordinateSpace: .named(CalTimeline.space))
                .onChanged { v in
                    let m = CalDrag.snap(minutes(v.translation.height))
                    if drag == nil { Haptics.thud() }
                    if m != lastSnap { if drag != nil { Haptics.selection() }; lastSnap = m }
                    drag = .resize(key: e.key, minutes: m)
                }
                .onEnded { v in
                    let m = CalDrag.snap(minutes(v.translation.height))
                    commit(e, cal: cal) { CalDrag.resized(start: $0, end: $1, byMinutes: m) } unchanged: { m == 0 }
                })
    }

    func moveGesture(_ e: CalEvent, _ cal: Calendar) -> some Gesture {
        LongPressGesture(minimumDuration: 0.35)
            .sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: .named(CalTimeline.space)))
            .onChanged { v in
                guard case .second(true, let d) = v else { return }
                if drag == nil { drag = .move(key: e.key, minutes: 0, days: 0); Haptics.thud() }
                guard let d else { return }
                let m = CalDrag.snap(minutes(d.translation.height))
                let days = dayOffset(d.translation.width)
                if m != lastSnap { Haptics.selection(); lastSnap = m }
                drag = .move(key: e.key, minutes: m, days: days)
            }
            .onEnded { v in
                guard case .second(true, let d?) = v else { drag = nil; return }
                let m = CalDrag.snap(minutes(d.translation.height))
                let days = dayOffset(d.translation.width)
                commit(e, cal: cal) { CalDrag.moved(start: $0, end: $1, byMinutes: m, days: days, calendar: cal) } unchanged: { m == 0 && days == 0 }
            }
    }

    /// Whole columns moved sideways, kept inside the days shown.
    func dayOffset(_ dx: CGFloat) -> Int {
        guard count > 1, let w = columnWidth, w > 0 else { return 0 }
        return max(-index, min(count - 1 - index, Int((dx / w).rounded())))
    }

    @State private var columnWidth: CGFloat?

    /// What the block shows while it is dragged.
    func liveTimes(_ e: CalEvent, _ cal: Calendar) -> (start: Date, end: Date)? {
        switch drag {
        case .move(let k, let m, let d) where k == e.key:
            return CalDrag.moved(start: e.startDate(cal), end: e.endDate(cal), byMinutes: m, days: d, calendar: cal)
        case .resize(let k, let m) where k == e.key:
            return CalDrag.resized(start: e.startDate(cal), end: e.endDate(cal), byMinutes: m)
        default: return nil
        }
    }

    func isDragging(_ e: CalEvent) -> Bool {
        switch drag {
        case .move(let k, _, _), .resize(let k, _): k == e.key
        default: false
        }
    }

    /// Saves the dragged event the way the editor does (a repeating one asks which events), then lets go.
    func commit(_ e: CalEvent, cal: Calendar, _ change: @escaping (Date, Date) -> (start: Date, end: Date), unchanged: () -> Bool) {
        lastSnap = .nan
        guard !unchanged() else { drag = nil; return }
        var d = CalEventDraft(e, cal: cal)
        let t = change(e.startDate(cal), e.endDate(cal))
        d.start = t.start
        d.end = t.end
        Task {
            if await model.save(d, original: e) { Haptics.success() }
            drag = nil
        }
    }

    // MARK: a new event

    func createGesture(_ cal: Calendar) -> some Gesture {
        LongPressGesture(minimumDuration: 0.35)
            .sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: .named(CalTimeline.space)))
            .onChanged { v in
                guard case .second(true, let d) = v else { return }
                guard let d else { if drag == nil { Haptics.thud() }; return }
                let anchor = minutes(d.startLocation.y)
                let to = minutes(d.location.y)
                if drag == nil { Haptics.thud() }
                let snapped = CalDrag.snap(to)
                if snapped != lastSnap { Haptics.selection(); lastSnap = snapped }
                drag = .create(anchor: anchor, to: to)
            }
            .onEnded { v in
                lastSnap = .nan
                defer { drag = nil }
                guard case .second(true, let d?) = v, let target = CalGroups.defaultTarget(model.calendarList, kind: .events) else { return }
                let t = CalDrag.created(day: day, anchor: minutes(d.startLocation.y), to: minutes(d.location.y), calendar: cal)
                var draft = CalEventDraft.new(calendar: target.id, start: t.start, cal: cal)
                draft.end = t.end
                model.sheet = .editor(draft, nil)
            }
    }

    /// The event being drawn, with a handle at its end.
    func ghost(anchor: Double, to: Double?, cal: Calendar) -> some View {
        let t = CalDrag.created(day: day, anchor: anchor, to: to, calendar: cal)
        let f = CalDrag.frame(start: t.start, end: t.end, day: day, calendar: cal)
        return RoundedRectangle(cornerRadius: 5).fill(CalTokens.accent.opacity(0.22))
            .overlay(alignment: .topLeading) {
                Text(CalFormat.range(t.start, t.end)).font(.system(size: Metrics.type(10), weight: .semibold)).foregroundStyle(CalTokens.accent).padding(4)
            }
            .overlay(alignment: .bottom) { Circle().fill(CalTokens.accent).frame(width: 10, height: 10).offset(y: 5) }
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(CalTokens.accent, lineWidth: 1.5))
            .frame(height: max(14, y(f.end - f.start) - 2))
            .padding(.horizontal, 1)
            .offset(y: y(f.start) + 1)
            .animation(.snappy(duration: 0.12), value: f.end)
            .allowsHitTesting(false)
    }
}
