import Foundation
#if canImport(UIKit)
import UIKit
#endif
import OwnWingCore
import UICore

/// A made-up extension for the simulator's dev routes (`ui/<example>`): serves the documents of
/// `packages/contracts/ui/examples/` (passed in as `OWNWING_DEV_UI` by clients/ios/scripts/dev-sim.sh) and the data
/// they read (tasks, prefs, stats, events around today), so each can be drawn natively with no server.
public struct UIFakeServer: AdaptiveTransport {
    let examples: [String: JSON]

    public init(examples: [String: JSON]) { self.examples = examples }

    public func origin() async -> URL? { URL(string: "https://notes.example.com") }
    public func imageHeaders() async -> [String: String] { [:] }
    public func events(path: String) -> AsyncStream<String> { AsyncStream { _ in } }

    public func send(_ r: AdaptiveRequest) async -> AdaptiveResponse {
        let parts = r.path.split(separator: "?", maxSplits: 1).map(String.init)
        let path = parts[0]
        let q = UIPath.params(r.path)
        if r.method != "GET" {
            // revision 3's actions example: an upload answers with what it took
            if path == "/api/invoices/import" { return ok(.map(["imported": .list([.string("INV-0044"), .string("INV-0045")])])) }
            return ok(.map(["ok": .bool(true)]))
        }
        if path.hasPrefix("/api/ui/") { return screen(String(path.dropFirst("/api/ui/".count)), q) }
        switch path {
        case "/api/tasks": return ok(.map(["items": .list(Self.tasks(done: q["done"]?.string == "true", query: q["q"]?.string ?? "")), "next": .null]))
        case "/api/lists": return ok(.map(["items": .list([list("inbox", "Inbox"), list("home", "Home"), list("work", "Work")])]))
        case "/api/prefs":
            return ok(.map(["reminders": .bool(true), "sound": .bool(false), "digest": .string("weekly"), "lists": .list([.string("Inbox"), .string("Home"), .string("Work")]),
                            "bytes": .number(12_400_000), "version": .string("1.4.2"), "host": .string("notes.example.com")]))
        case "/api/me": return ok(.map(["name": .string("Alice Martin"), "avatar": .null, "accountUrl": .string("https://ownwing.example.com/account")]))
        case "/api/stats": return ok(Self.stats(q["range"]?.string ?? "month"))
        case "/api/expenses": return ok(.map(["items": .list(Self.expenses())]))
        case "/api/fitness/today": return ok(Self.fitToday())
        case "/api/fitness/plan": return ok(Self.fitPlan(from: q["from"]?.string))
        case "/api/fitness/progress": return ok(Self.fitProgress(q["range"]?.string ?? "12w"))
        case "/api/events": return ok(.map(["items": .list(Self.events(from: q["from"]?.string, to: q["to"]?.string))]))
        case "/api/timer/current":
            // the accessory example: a running timer, started a little over an hour ago
            let started = Int(Date().timeIntervalSince1970 * 1000) - (3_600_000 + 5 * 60_000 + 9_000)
            return ok(.map(["running": .bool(true), "id": .string("e41"), "project": .string("Website redesign"), "startedAt": .string(UIDate.formatInstant(started) ?? ""), "counted": .number(0)]))
        case "/api/clients":
            let text = (q["q"]?.string ?? "").lowercased()
            return ok(.map(["items": .list(Self.clients.filter { text.isEmpty || ($0["name"].string ?? "").lowercased().contains(text) || ($0["city"].string ?? "").lowercased().contains(text) })]))
        case "/api/invoices": return ok(.map(["items": .list(Self.invoices)]))
        case "/api/inbox/summary": return ok(.map(["unread": .number(3)]))
        case "/api/invoices/export.csv":
            let csv = "number,client,date,amount,status\n" + Self.invoices.map { "\($0["number"].string ?? ""),\($0["client"].string ?? ""),\($0["date"].string ?? ""),\(JSON.esNumber($0["amount"].number ?? 0)),\($0["status"].string ?? "")" }.joined(separator: "\n") + "\n"
            return AdaptiveResponse(status: 200, data: Data(csv.utf8), headers: ["content-type": "text/csv; charset=utf-8", "content-disposition": "attachment; filename=\"invoices.csv\""])
        case "/api/time/current":
            let started = Int(Date().timeIntervalSince1970 * 1000) - (3_600_000 + 5 * 60_000 + 9_000)
            return ok(.map(["id": .string("e41"), "project": .string("Website redesign"), "startedAt": .string(UIDate.formatInstant(started) ?? ""), "counted": .number(1_200_000)]))
        case "/api/invoices/INV-0042/pdf": return AdaptiveResponse(status: 200, data: Self.invoicePDF(), headers: ["content-type": "application/pdf"])
        case "/api/invoices/INV-0042/receipt.jpg": return AdaptiveResponse(status: 200, data: Self.receiptImage(), headers: ["content-type": "image/jpeg"])
        case "/api/branding/signature.png": return AdaptiveResponse(status: 200, data: Self.signatureImage(), headers: ["content-type": "image/png"])
        default:
            if path.hasPrefix("/api/tasks/") {
                let id = String(path.dropFirst("/api/tasks/".count))
                return ok(Self.tasks(done: nil, query: "").first { $0["id"].string == id } ?? .null)
            }
            return AdaptiveResponse(status: 404, data: JSON.map(["error": .string("Not found")]).serializedData())
        }
    }

    func ok(_ j: JSON) -> AdaptiveResponse { AdaptiveResponse(status: 200, data: j.serializedData()) }
    func list(_ id: String, _ name: String) -> JSON { .map(["id": .string(id), "name": .string(name)]) }

    // MARK: screens

    func screen(_ name: String, _ q: JSONMap) -> AdaptiveResponse {
        // `charts~2`: the example with the first 2 children of its main stack left out, to see what a long page holds further down
        if let tilde = name.firstIndex(of: "~"), let n = Int(name[name.index(after: tilde)...]), let doc = examples[String(name[..<tilde])] {
            return ok(Self.skipping(n, in: doc))
        }
        let key: String
        switch name {
        case "home", "tasks": key = "tasks"
        case "tasks/new": key = "task-new"
        case "planner/month": key = "planner-month"
        case "planner/week": key = "planner-week"
        case "table-wide":
            // the table without its `compact` template: what an iPad (600 pt or more) draws, on the phone's width
            guard let doc = examples["table"] else { key = "table"; break }
            return ok(Self.strip("compact", from: doc))
        case "planner/event":
            let id = q["id"]?.string ?? ""
            let e = Self.events(from: nil, to: nil).first { $0["id"].string == id } ?? Self.events(from: nil, to: nil)[0]
            return ok(.map(["version": .number(1), "title": .string(e["title"].string ?? "Event"),
                            "body": .map(["type": .string("detail"), "title": .string(e["title"].string ?? ""), "icon": .string("calendar"), "iconColor": e["color"],
                                          "subtitle": .string("Calendar"),
                                          "fields": .list([.map(["label": .string("Starts"), "value": .string("=formatDate('\(e["start"].string ?? "")', 'datetime')")]),
                                                           .map(["label": .string("Ends"), "value": .string("=formatDate('\(e["end"].string ?? "")', 'time')")])])])]))
        default:
            if name.hasPrefix("tasks/") { key = "task" } else { key = name }
        }
        guard let doc = examples[key] else {
            return ok(.map(["version": .number(1), "title": .string("Not found"), "body": .map(["type": .string("empty"), "title": .string("No such screen"), "icon": .string("circle")])]))
        }
        return ok(doc)
    }

    // MARK: data

    static let clients: [JSON] = [("c1", "Sample Client Ltd", "Lyon"), ("c2", "Northwind Example", "Brussels"), ("c3", "alpha Example", "Geneva"), ("c4", "Atelier Example", "Nantes"),
                                  ("c5", "Example Bakery", "Lille"), ("c6", "Harbour Example", "Porto")].map { .map(["id": .string($0.0), "name": .string($0.1), "city": .string($0.2)]) }

    static let invoices: [JSON] = [("i1", "INV-0042", "Sample Client Ltd", "2026-12-01", 1305.0, "Sent"), ("i2", "INV-0041", "Northwind Example", "2026-11-28", 585, "Paid"),
                                   ("i3", "INV-0040", "alpha Example", "2026-11-02", 90, "Overdue"), ("i4", "INV-0043", "Atelier Example", "2026-12-03", 2400, "Draft"),
                                   ("i5", "INV-0039", "Example Bakery", "2026-10-15", 310.5, "Archived"), ("i6", "INV-0038", "Harbour Example", "2026-10-30", 760, "Overdue")]
        .map { .map(["id": .string($0.0), "number": .string($0.1), "client": .string($0.2), "date": .string($0.3), "amount": .number($0.4), "status": .string($0.5)]) }

    /// The document with the first `n` children of the first block (down the first-child chain) that has several left out.
    static func skipping(_ n: Int, in j: JSON) -> JSON {
        guard case .map(var m) = j else { return j }
        if case .list(let l)? = m["children"], l.count > 1 {
            m["children"] = .list(Array(l.dropFirst(min(n, l.count - 1))))
        } else if case .list(let l)? = m["children"], let first = l.first {
            m["children"] = .list([skipping(n, in: first)])
        } else if let body = m["body"] {
            m["body"] = skipping(n, in: body)
        }
        return .map(m)
    }

    static func strip(_ key: String, from j: JSON) -> JSON {
        switch j {
        case .map(let m):
            var o = JSONMap()
            for (k, v) in m.entries where k != key { o[k] = strip(key, from: v) }
            return .map(o)
        case .list(let l): return .list(l.map { strip(key, from: $0) })
        default: return j
        }
    }

    /// A three-page invoice, drawn here (the dev routes carry no files).
    static func invoicePDF() -> Data {
        #if os(iOS)
        let rect = CGRect(x: 0, y: 0, width: 595, height: 842)
        return UIGraphicsPDFRenderer(bounds: rect).pdfData { ctx in
            for page in 1...3 {
                ctx.beginPage()
                let title = NSAttributedString(string: "Invoice INV-0042", attributes: [.font: UIFont.boldSystemFont(ofSize: 28)])
                title.draw(at: CGPoint(x: 48, y: 56))
                NSAttributedString(string: "Sample Client Ltd · page \(page) of 3", attributes: [.font: UIFont.systemFont(ofSize: 14), .foregroundColor: UIColor.darkGray]).draw(at: CGPoint(x: 48, y: 98))
                for i in 0..<12 {
                    NSAttributedString(string: "Website redesign, line \(page * 12 + i)", attributes: [.font: UIFont.systemFont(ofSize: 13)]).draw(at: CGPoint(x: 48, y: 160 + CGFloat(i) * 28))
                    NSAttributedString(string: "EUR \(100 + i * 25).00", attributes: [.font: UIFont.monospacedDigitSystemFont(ofSize: 13, weight: .regular)]).draw(at: CGPoint(x: 440, y: 160 + CGFloat(i) * 28))
                }
            }
        }
        #else
        return Data()
        #endif
    }

    static func receiptImage() -> Data {
        #if os(iOS)
        UIGraphicsImageRenderer(size: CGSize(width: 600, height: 800)).jpegData(withCompressionQuality: 0.85) { c in
            UIColor(white: 0.97, alpha: 1).setFill(); c.fill(CGRect(x: 0, y: 0, width: 600, height: 800))
            NSAttributedString(string: "RECEIPT", attributes: [.font: UIFont.monospacedSystemFont(ofSize: 40, weight: .bold)]).draw(at: CGPoint(x: 60, y: 60))
            for i in 0..<10 {
                NSAttributedString(string: "Item \(i + 1)            \(10 + i * 3).00", attributes: [.font: UIFont.monospacedSystemFont(ofSize: 24, weight: .regular)]).draw(at: CGPoint(x: 60, y: 160 + CGFloat(i) * 52))
            }
        }
        #else
        Data()
        #endif
    }

    static func signatureImage() -> Data {
        #if os(iOS)
        UIGraphicsImageRenderer(size: CGSize(width: 320, height: 120)).pngData { c in
            UIColor.systemIndigo.setStroke()
            let p = UIBezierPath()
            p.move(to: CGPoint(x: 10, y: 80)); p.addCurve(to: CGPoint(x: 300, y: 70), controlPoint1: CGPoint(x: 80, y: -10), controlPoint2: CGPoint(x: 160, y: 140))
            p.lineWidth = 5; p.stroke()
        }
        #else
        Data()
        #endif
    }

    static func iso(_ f: UIDate.Fields) -> String {
        let tz = TimeZone.current
        return UIDate.formatInstant(UIDate.fromZone(f, tz)) ?? ""
    }

    static func today() -> UIDate.Fields {
        let ms = Int(Date().timeIntervalSince1970 * 1000)
        return UIDate.toZone(ms, .current)
    }

    static func tasks(done: Bool?, query: String) -> [JSON] {
        let t = today()
        func day(_ n: Int, _ h: Int, _ m: Int = 0) -> String {
            let c = UIDate.civilFromDays(UIDate.daysFromCivil(t.y, t.mo, t.d) + n)
            return iso(.init(y: c.y, mo: c.mo, d: c.d, h: h, mi: m))
        }
        func task(_ id: String, _ title: String, _ notes: String, _ due: String?, done: Bool, list: String) -> JSON {
            .map(["id": .string(id), "title": .string(title), "notes": .string(notes), "due": due.map(JSON.string) ?? .null, "done": .bool(done),
                  "doneAt": done ? .string(day(-1, 17)) : .null, "list": .string(list), "estimate": .number(45), "url": id == "2" ? .string("https://example.com/menu") : .null])
        }
        let all = [
            task("1", "Buy oat milk and eggs", "Before the market closes", day(0, 17), done: false, list: "home"),
            task("2", "Book a table for Saturday", "Four people, near the park", day(0, 12, 30), done: false, list: "home"),
            task("3", "Review the quarterly draft", "Comments by Wednesday", day(1, 9), done: false, list: "work"),
            task("4", "Renew the passport", "", day(3, 10), done: false, list: "inbox"),
            task("5", "Water the plants", "", nil, done: false, list: "home"),
            task("6", "Send the invoice", "Client B", day(-1, 16), done: true, list: "work"),
        ]
        return all.filter { (done == nil ? true : (done! || $0["done"].bool != true)) && (query.isEmpty || ($0["title"].string ?? "").localizedCaseInsensitiveContains(query)) }
    }

    static func stats(_ range: String) -> JSON {
        let n = range == "week" ? 7 : (range == "year" ? 52 : 30)
        let t = today()
        var byDay: [JSON] = []
        for i in 0..<n {
            let c = UIDate.civilFromDays(UIDate.daysFromCivil(t.y, t.mo, t.d) - (n - 1 - i) * (range == "year" ? 7 : 1))
            let v = 20.0 + Double((i * 37) % 90) + (i % 5 == 0 ? 60 : 0)
            byDay.append(.map(["day": .string(UIDate.formatDate(y: c.y, mo: c.mo, d: c.d)), "total": .number(v)]))
        }
        let total = byDay.reduce(0.0) { $0 + ($1["total"].number ?? 0) }
        var byMonth: [JSON] = []
        for m in 0..<6 {
            let c = UIDate.civilFromDays(UIDate.daysFromCivil(t.y, t.mo, 1) - 30 * (5 - m))
            for (p, base) in [("Alice", 420.0), ("Sam", 260.0)] {
                byMonth.append(.map(["month": .string(UIDate.formatDate(y: c.y, mo: c.mo, d: 1)), "total": .number(base + Double((m * 53 + (p == "Sam" ? 17 : 0)) % 140)), "person": .string(p)]))
            }
        }
        return .map(["total": .number(total), "currency": .string("EUR"), "days": .number(Double(n)), "count": .number(Double(n) * 1.6), "change": .number(0.082),
                     "byDay": .list(byDay),
                     "byCategory": .list([("Groceries", 412.0), ("Transport", 168.0), ("Eating out", 233.0), ("Home", 121.0), ("Other", 64.0)].map { .map(["name": .string($0.0), "total": .number($0.1)]) }),
                     "byMonth": .list(byMonth)])
    }

    static func expenses() -> [JSON] {
        let t = today()
        func d(_ n: Int, _ h: Int) -> String {
            let c = UIDate.civilFromDays(UIDate.daysFromCivil(t.y, t.mo, t.d) - n)
            return iso(.init(y: c.y, mo: c.mo, d: c.d, h: h))
        }
        let rows: [(String, String, Double, Int, Int, String)] = [("Marché Bio", "e1", 38.4, 0, 9, "green"), ("Metro pass", "e2", 86.4, 1, 8, "blue"), ("Café Lune", "e3", 12.8, 2, 15, "orange"), ("Hardware store", "e4", 54.1, 3, 11, "brown"), ("Bookshop", "e5", 27.0, 5, 17, "purple")]
        return rows.map { .map(["id": .string($0.1), "merchant": .string($0.0), "amount": .number($0.2), "currency": .string("EUR"), "date": .string(d($0.3, $0.4)), "color": .string($0.5)]) }
    }

    // MARK: the diet and gym showcase (fitness-*.json), the same data as packages/sdk/react/e2e/fake-server.mjs

    static func ymd(_ off: Int) -> String {
        let t = today()
        let c = UIDate.civilFromDays(UIDate.daysFromCivil(t.y, t.mo, t.d) + off)
        return UIDate.formatDate(y: c.y, mo: c.mo, d: c.d)
    }

    static let fitGoal: JSONMap = ["kcal": .number(2200), "protein": .number(150), "carbs": .number(240), "fat": .number(70)]

    static func fitToday() -> JSON {
        let foods: [(String, String, String, String, Double, Double, Double, Double)] = [
            ("f1", "breakfast", "Greek yogurt, berries, honey", "1 bowl", 310, 24, 38, 7), ("f2", "breakfast", "Black coffee", "1 cup", 5, 0, 1, 0),
            ("f3", "lunch", "Chicken and quinoa bowl", "450 g", 640, 52, 62, 16), ("f4", "lunch", "Sparkling water, lemon", "500 ml", 0, 0, 0, 0),
            ("f5", "snacks", "Banana and almond butter", "1 + 1 tbsp", 245, 6, 34, 10), ("f6", "snacks", "Whey shake", "1 scoop", 120, 24, 3, 2)]
        let meals: [(String, String, String, String)] = [("breakfast", "Breakfast", "cup", "orange"), ("lunch", "Lunch", "fork", "green"), ("dinner", "Dinner", "fork", "blue"), ("snacks", "Snacks", "leaf", "pink")]
        let sets: [(String, [(Double, Double, Bool)])] = [
            ("Bench press", [(8, 60, true), (8, 60, true), (8, 62.5, false)]), ("Overhead press", [(10, 35, true), (10, 35, false), (10, 35, false)]),
            ("Incline dumbbell press", [(12, 22, false), (12, 22, false), (12, 22, false)]), ("Triceps pushdown", [(12, 25, false), (12, 25, false), (12, 25, false)])]
        return .map([
            "goal": .map(fitGoal),
            "meals": .list(meals.map { m in
                .map(["id": .string(m.0), "name": .string(m.1), "icon": .string(m.2), "color": .string(m.3),
                      "items": .list(foods.filter { $0.1 == m.0 }.map { f in
                          .map(["id": .string(f.0), "meal": .string(f.1), "name": .string(f.2), "qty": .string(f.3), "kcal": .number(f.4), "protein": .number(f.5), "carbs": .number(f.6), "fat": .number(f.7)]) })])
            }),
            "workout": .map(["id": .string("w2"), "name": .string("Push day"), "minutes": .number(52),
                             "exercises": .list(sets.enumerated().map { e, x in
                                 .map(["id": .string("e\(e)"), "name": .string(x.0),
                                       "sets": .list(x.1.enumerated().map { i, s in .map(["id": .string("s\(e)_\(i)"), "reps": .number(s.0), "weight": .number(s.1), "done": .bool(s.2)]) })]) })]),
        ])
    }

    static func fitPlan(from: String?) -> JSON {
        // the week starting at `from` (a date), as days of meals and the workouts that fall in it
        var base = 0
        if let from, case .date(let f)? = UIDate.parse(from) {
            let t = today()
            base = UIDate.daysFromCivil(f.y, f.mo, f.d) - UIDate.daysFromCivil(t.y, t.mo, t.d)
        }
        let slots = ["Breakfast", "Lunch", "Dinner"]
        let plates: [[(String, Double)]] = [[("Overnight oats", 420), ("Eggs on rye toast", 460), ("Yogurt, granola, fruit", 390)],
                                            [("Chicken quinoa bowl", 640), ("Tuna and white bean salad", 580), ("Falafel wrap", 610)],
                                            [("Salmon, rice and greens", 680), ("Chilli with beans", 720), ("Pasta with turkey ragu", 750)]]
        let looks = [("cup", "orange"), ("fork", "green"), ("fork", "blue")]
        let days: [JSON] = (0..<7).map { i in
            let meals: [JSON] = slots.enumerated().map { k, slot in
                let p = plates[k][(i + k) % 3]
                return .map(["id": .string("d\(i)m\(k)"), "slot": .string(slot), "name": .string(p.0), "kcal": .number(p.1 + Double((i % 2) * 40)), "icon": .string(looks[k].0), "color": .string(looks[k].1)])
            }
            let kcal = meals.reduce(250.0) { $0 + ($1["kcal"].number ?? 0) }
            return .map(["date": .string(ymd(base + i)), "kcal": .number(kcal), "goal": .number(2200), "meals": .list(meals)])
        }
        let ws: [(String, String, Int, Int, Double, String, String)] = [("w1", "Pull day", -2, 0, 60, "blue", "dumbbell"), ("w2", "Push day", 0, 0, 52, "orange", "dumbbell"), ("w3", "Legs", 2, 0, 65, "purple", "dumbbell"),
                                                                       ("w4", "Long run", 3, 0, 45, "green", "bolt"), ("w5", "Mobility", 3, 1, 20, "teal", "leaf"), ("w6", "Upper body", 1, 0, 55, "blue", "dumbbell")]
        let workouts: [JSON] = ws.filter { $0.2 >= base && $0.2 <= base + 6 }.map {
            .map(["id": .string($0.0), "name": .string($0.1), "date": .string(ymd($0.2)), "slot": .number(Double($0.3)), "minutes": .number($0.4), "color": .string($0.5), "icon": .string($0.6)])
        }
        return .map(["days": .list(days), "workouts": .list(workouts)])
    }

    static func fitProgress(_ range: String) -> JSON {
        let n = range == "4w" ? 4 : (range == "6m" ? 26 : 12)
        let weeks = (0..<n).map { ymd(-((n - 1 - $0) * 7)) }
        let weight: [JSON] = (0..<(n * 2)).map { i in
            let x = Double(i)
            let trend: Double = 84.6 - x * (3.1 / Double(n * 2))
            let wobble: Double = sin(x * 1.7) * 0.35
            let kg: Double = ((trend + wobble) * 10).rounded() / 10
            let daysAgo: Int = Int(Double(n * 2 - 1 - i) * 3.5)
            return .map(["date": .string(ymd(-daysAgo)), "kg": .number(kg)])
        }
        let volume: [JSON] = weeks.enumerated().map { i, w in
            .map(["week": .string(w), "kg": .number(Double(9200 + i * (n > 12 ? 140 : 380) + ((i * 53) % 7) * 310)), "sessions": .number(i % 3 == 0 ? 4 : 3)])
        }
        let calories: [JSON] = weeks.enumerated().map { i, w in .map(["week": .string(w), "kcal": .number(Double(2050 + ((i * 97) % 5) * 60)), "goal": .number(2200)]) }
        let streak: [JSON] = (0..<14).map { i in .map(["date": .string(ymd(-13 + i)), "done": .bool(![2, 5, 6, 9].contains(i))]) }
        return .map(["weight": .list(weight), "volume": .list(volume), "calories": .list(calories),
                     "streak": .map(["current": .number(9), "best": .number(21), "days": .list(streak)])])
    }

    /// Events for each day from `from` to `to` (instants), a small fixed week pattern.
    static func events(from: String?, to: String?) -> [JSON] {
        let tz = TimeZone.current
        let fromMs: Int
        if let from, case .instant(let ms)? = UIDate.parse(from) { fromMs = ms } else { fromMs = UIDate.fromZone(UIDate.Fields(y: today().y, mo: today().mo, d: today().d), tz) }
        var toMs = fromMs + 7 * 86_400_000
        if let to, case .instant(let ms)? = UIDate.parse(to) { toMs = ms }
        let start = UIDate.toZone(fromMs + 3_600_000, tz)
        let days = max(1, min(60, Int((toMs - fromMs) / 86_400_000)))
        // by ISO weekday: (title, color, start minutes, minutes)
        let pattern: [Int: [(String, String, Int, Int)]] = [
            1: [("Standup", "blue", 9 * 60, 15), ("Design review", "orange", 14 * 60, 60)],
            2: [("Lunch with Sam", "green", 12 * 60, 60), ("Dentist", "purple", 16 * 60 + 30, 45)],
            3: [("Workshop", "purple", 10 * 60, 120), ("Gym", "green", 18 * 60, 60)],
            4: [("1:1", "blue", 11 * 60, 45)],
            5: [("Demo day", "orange", 15 * 60, 60), ("Drinks", "pink", 18 * 60 + 30, 90)],
            6: [("Brunch", "green", 10 * 60 + 30, 90)],
        ]
        var out: [JSON] = []
        for i in 0..<days {
            let c = UIDate.civilFromDays(UIDate.daysFromCivil(start.y, start.mo, start.d) + i)
            let wd = (((UIDate.daysFromCivil(c.y, c.mo, c.d) + 3) % 7) + 7) % 7 + 1
            for (j, e) in (pattern[wd] ?? []).enumerated() {
                let s = UIDate.Fields(y: c.y, mo: c.mo, d: c.d, h: e.2 / 60, mi: e.2 % 60)
                let en = UIDate.utcToFields(UIDate.fieldsToUtc(s) + e.3 * 60_000)
                out.append(.map(["id": .string("ev-\(c.y)\(c.mo)\(c.d)-\(j)"), "title": .string(e.0), "color": .string(e.1), "start": .string(iso(s)), "end": .string(iso(en))]))
            }
        }
        return out
    }
}
