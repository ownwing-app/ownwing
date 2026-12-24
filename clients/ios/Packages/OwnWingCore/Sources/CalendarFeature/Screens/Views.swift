import SwiftUI
import OwnWingCore
import OwnWingUI
import CalendarCore
import RemindersCore

/// The month: weeks of seven days, a dot under a day for each of its first events, today on the paint; a tap
/// on a day lists it below, another opens it, a tap on an event opens the event.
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
                        Text(CalFormat.weekdayShort(d)).typeface(.chip).foregroundStyle(Palette.label2).frame(maxWidth: .infinity)
                    }
                }
                .padding(.bottom, 4)
                ForEach(weeks, id: \.self) { week in
                    HStack(spacing: 0) {
                        ForEach(week, id: \.self) { d in
                            dayCell(d, inMonth: cal.component(.month, from: d) == month, cal: cal)
                        }
                    }
                }
                if let p = picked ?? (cal.isDate(Date(), equalTo: model.focus, toGranularity: .month) ? Date() : nil) {
                    DayList(day: p).padding(.top, 16)
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 24)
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
            if selected { model.openDay(d) } else { withAnimation(OwnWingMotion.everyday) { picked = d } }
        } label: {
            VStack(spacing: 2) {
                Text(CalFormat.dayNumber(d))
                    .font(.callout.weight(.semibold)).monospacedDigit()
                    .foregroundStyle(today ? ModuleStyle.calendar.on : inMonth ? Palette.label : Palette.label2)
                    .frame(width: 34, height: 34)
                    .background(Circle().fill(today ? ModuleStyle.calendar.paint : selected ? ModuleStyle.calendar.soft : .clear))
                HStack(spacing: 3) {
                    ForEach(events.prefix(3), id: \.key) { e in Circle().fill(model.color(e)).frame(width: 5, height: 5) }
                }
                .frame(height: 5)
            }
            .frame(maxWidth: .infinity, minHeight: 46)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(CalFormat.day(d))
        .accessibilityValue(events.isEmpty ? "" : t("ios.calendar.n_events", "{n, plural, one {# event} other {# events}}", ["n": events.count]))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// One day's events as rows (under the month, and in the list).
struct DayList: View {
    let day: Date
    @Environment(CalendarModel.self) private var model

    var body: some View {
        let events = model.events(on: day)
        VStack(alignment: .leading, spacing: 8) {
            Text(CalFormat.day(day)).typeface(.heading).foregroundStyle(Palette.label).accessibilityAddTraits(.isHeader).padding(.bottom, 4)
            if events.isEmpty {
                Text(t("ios.calendar.no_events", "No events")).font(.subheadline).foregroundStyle(Palette.label2)
            }
            ForEach(events, id: \.key) { e in EventRow(event: e, next: e.key == next(events)?.key) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

extension DayList {
    /// The event under way or coming up, when the day is today.
    func next(_ events: [CalEvent]) -> CalEvent? {
        guard model.cal.isDateInToday(day) else { return nil }
        return events.first { !$0.allDay && $0.endDate(model.cal) > Date() }
    }
}

/// An event as a row: when it starts, then its card in its calendar's colour with its title, how long and where;
/// the next one stands on the paint.
struct EventRow: View {
    let event: CalEvent
    var next = false
    @Environment(CalendarModel.self) private var model

    var body: some View {
        Button { model.path.append(.event(event)) } label: {
            let look = model.color(event).room
            HStack(alignment: .center, spacing: 12) {
                Text(event.allDay ? t("ios.calendar.all_day", "All day") : CalFormat.time(event.startDate(model.cal)))
                    .typeface(.chip).monospacedDigit().foregroundStyle(Brand.ink2).lineLimit(2)
                    .frame(width: 66, alignment: .leading)
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(event.title.isEmpty ? t("ios.calendar.untitled", "New event") : event.title)
                            .typeface(.label).foregroundStyle(next ? look.on : Palette.label).lineLimit(2)
                        HStack(spacing: 6) {
                            Text(CalFormat.when(event, cal: model.cal)).lineLimit(1)
                            if !event.location.isEmpty { Text("·"); Text(event.location).lineLimit(1) }
                        }
                        .font(.footnote).foregroundStyle(next ? look.on : Brand.ink2)
                    }
                    Spacer(minLength: 0)
                    if event.myStatus == .needsAction { Image(systemName: "envelope.badge") }
                    if event.repeats { Image(systemName: "repeat").font(.caption) }
                }
                .foregroundStyle(next ? look.on : look.text)
                .padding(.horizontal, 14).padding(.vertical, 12)
                .background(next ? look.paint : look.soft, in: RoundedRectangle(cornerRadius: 14))
            }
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
                                Text(CalFormat.weekdayShort(d)).font(.caption2).foregroundStyle(Palette.label2)
                                Text(CalFormat.dayNumber(d)).font(.subheadline.weight(.semibold))
                                    .foregroundStyle(cal.isDateInToday(d) ? ModuleStyle.calendar.on : Palette.label)
                                    .frame(width: 28, height: 28)
                                    .background(Circle().fill(cal.isDateInToday(d) ? ModuleStyle.calendar.paint : .clear))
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
                    Text(hourLabel(h)).font(.system(size: 10)).foregroundStyle(Palette.label2).frame(width: Self.gutter - 4, alignment: .trailing).offset(y: -6)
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
                Text(t("ios.calendar.all_day", "All day")).font(.system(size: 9)).foregroundStyle(Palette.label2).frame(width: Self.gutter)
                ForEach(Array(days.enumerated()), id: \.offset) { i, _ in
                    VStack(spacing: 2) {
                        ForEach(all[i], id: \.key) { e in
                            Button { model.path.append(.event(e)) } label: {
                                Text(e.title).font(.system(size: 11, weight: .medium)).lineLimit(1).foregroundStyle(model.color(e).room.on)
                                    .padding(.horizontal, 6).padding(.vertical, 3)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(RoundedRectangle(cornerRadius: 6).fill(model.color(e).room.paint))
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
            Label(t("ios.calendar.reminders_today", "Today's reminders"), systemImage: "checklist").font(.caption.weight(.semibold)).foregroundStyle(Palette.label2)
            ScrollView {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(model.todayReminders) { r in
                        HStack(spacing: 8) {
                            Image(systemName: "circle").foregroundStyle(Palette.label2)
                            Text(r.title).font(.subheadline).foregroundStyle(Palette.label).lineLimit(1)
                            Spacer()
                            if let due = r.dueDate(model.cal), !r.dueIsDay {
                                Text(CalFormat.time(due)).font(.caption).monospacedDigit()
                                    .foregroundStyle(ReminderRules.overdue(r) ? Palette.danger : Palette.label2)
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
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 18) {
                if days.isEmpty && !model.events(in: model.visibleRange).isLoading {
                    MessageView(.freeDay, title: t("ios.calendar.list_empty", "Nothing in the next month"))
                        .padding(.top, 40)
                }
                ForEach(days, id: \.day) { d in
                    VStack(alignment: .leading, spacing: 8) {
                        Text(CalFormat.day(d.day)).typeface(.heading)
                            .foregroundStyle(model.cal.isDateInToday(d.day) ? ModuleStyle.calendar.text : Palette.label)
                        ForEach(d.events, id: \.key) { e in EventRow(event: e) }
                    }
                }
            }
            .padding(16)
        }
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
                    Rectangle().fill(ModuleStyle.calendar.paint).frame(height: 2).offset(y: CGFloat(now) * hour)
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
        let look = model.color(e).room
        VStack(alignment: .leading, spacing: 1) {
            if let live, bottom - top < 40 {
                Text("\(e.title) \(CalFormat.range(live.start, live.end))").font(.system(size: 10, weight: .semibold)).lineLimit(1)
            } else {
                Text(e.title).font(.system(size: 11, weight: .semibold)).lineLimit(2).minimumScaleFactor(0.75)
            }
            if let live, bottom - top >= 40 {
                Text(CalFormat.range(live.start, live.end)).font(.system(size: 10, weight: .medium)).lineLimit(1).minimumScaleFactor(0.8)
            } else if live == nil, m.end - m.start >= 45 {
                Text(CalFormat.time(e.startDate(cal))).font(.system(size: 10)).lineLimit(1).minimumScaleFactor(0.8)
            }
        }
        .foregroundStyle(Palette.label)
        .padding(.vertical, 3).padding(.leading, 7).padding(.trailing, 3) // clear of the 3 pt bar
        .frame(width: max(0, w - 2), height: max(14, y(bottom - top) - 2), alignment: .topLeading)
        .background(RoundedRectangle(cornerRadius: 8).fill(look.soft))
        .overlay(alignment: .leading) { Rectangle().fill(look.paint).frame(width: 4) }
        .overlay(alignment: .bottom) {
            if editable(e) { resizeHandle(e, color: look.text, cal: cal, height: y(bottom - top)) }
        }
        .clipShape(RoundedRectangle(cornerRadius: 8))
        .overlay { if lifted { RoundedRectangle(cornerRadius: 8).strokeBorder(look.text, lineWidth: 2) } }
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
        return RoundedRectangle(cornerRadius: 8).fill(ModuleStyle.calendar.soft)
            .overlay(alignment: .topLeading) {
                Text(CalFormat.range(t.start, t.end)).font(.system(size: 10, weight: .semibold)).foregroundStyle(ModuleStyle.calendar.text).padding(6)
            }
            .overlay(alignment: .bottom) { Circle().fill(ModuleStyle.calendar.paint).frame(width: 10, height: 10).offset(y: 5) }
            .overlay(RoundedRectangle(cornerRadius: 8).stroke(ModuleStyle.calendar.paint, lineWidth: 2))
            .frame(height: max(14, y(f.end - f.start) - 2))
            .padding(.horizontal, 1)
            .offset(y: y(f.start) + 1)
            .animation(.snappy(duration: 0.12), value: f.end)
            .allowsHitTesting(false)
    }
}
