import Foundation
import OwnWingCore

/// What the phone decides the same way the server and the web do (Foundation only, tested on Linux).
public enum NotesRules {
    /// A locked note's answer: 403 `{stepUp: true}`.
    public static func needsStepUp(status: Int, body: Data) -> Bool {
        guard status == 403, let obj = try? JSONSerialization.jsonObject(with: body) as? [String: Any] else { return false }
        return obj["stepUp"] as? Bool == true
    }

    /// The `#words` in a text, lowercase, each once, in order (the server's tags): letters, digits,
    /// `_` and `-`, after a start or a space (a `#` inside a word or a link isn't one).
    public static func tags(in text: String) -> [String] {
        var out: [String] = []
        let chars = Array(text)
        var i = 0
        while i < chars.count {
            if chars[i] == "#", i == 0 || chars[i - 1].isWhitespace || "([{".contains(chars[i - 1]) {
                var j = i + 1
                while j < chars.count, chars[j].isLetter || chars[j].isNumber || chars[j] == "_" || chars[j] == "-" { j += 1 }
                let word = String(chars[(i + 1)..<j]).lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "-_"))
                if !word.isEmpty, word.contains(where: \.isLetter), !out.contains(word) { out.append(word) }
                i = j
            } else {
                i += 1
            }
        }
        return out
    }

    /// The note's words, one block a line.
    public static func plainText(_ blocks: [NotesBlock]) -> String {
        blocks.map(\.plainText).filter { !$0.isEmpty }.joined(separator: "\n")
    }

    /// Its title: the first line with words, cut at 80 characters.
    public static func title(_ blocks: [NotesBlock]) -> String {
        for b in blocks {
            let line = b.plainText.split(separator: "\n").first.map(String.init)?.trimmingCharacters(in: .whitespaces) ?? ""
            if !line.isEmpty { return String(line.prefix(80)) }
        }
        return ""
    }

    public static func wordCount(_ blocks: [NotesBlock]) -> Int {
        plainText(blocks).split { $0.isWhitespace || $0.isNewline }.count
    }

    /// The blocks a quick note's text makes: a paragraph a line (empty lines kept as space between).
    public static func blocks(fromText text: String) -> [NotesBlock] {
        let lines = text.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")
        var out = lines.map(NotesBlock.paragraph)
        while out.last?.plainText.isEmpty == true { out.removeLast() }
        return out
    }

    /// Whether an outbox send failed for good (the note is gone, locked, or not yours to change:
    /// keeping it would retry forever) or only for now (offline, the server down).
    public static func isPermanent(_ error: Error) -> Bool {
        if error is NotesLockedError { return true }
        if case APIError.server(let status, _) = error { return (400..<500).contains(status) && status != 408 && status != 429 }
        return false
    }
}

/// Editing a block's text without losing its marks (the phone's editor; Foundation only).
public enum NotesEditing {
    /// The runs after the text became `newText`: what didn't change keeps its marks, the typed part
    /// takes the marks of the text just before it (as an editor does).
    public static func replaceText(_ runs: [NotesRun], with newText: String) -> [NotesRun] {
        let old = Array(runs.map(\.text).joined())
        let new = Array(newText)
        if old == new { return runs }
        guard !runs.isEmpty else { return newText.isEmpty ? [] : [NotesRun(newText)] }
        var p = 0
        while p < old.count, p < new.count, old[p] == new[p] { p += 1 }
        var s = 0
        while s < old.count - p, s < new.count - p, old[old.count - 1 - s] == new[new.count - 1 - s] { s += 1 }
        // each old character's run
        var marks: [NotesRun] = []
        for r in runs { for _ in r.text { marks.append(r) } }
        let typedMarks = marks[max(0, min(p - 1, marks.count - 1))]
        var out: [NotesRun] = []
        func add(_ c: Character, _ like: NotesRun) {
            if let last = out.last, last.with(text: "") == like.with(text: "") {
                out[out.count - 1].text.append(c)
            } else {
                out.append(like.with(text: String(c)))
            }
        }
        for i in 0..<p { add(old[i], marks[i]) }
        for c in new[p..<(new.count - s)] { add(c, typedMarks) }
        for i in (old.count - s)..<old.count { add(old[i], marks[i]) }
        return out
    }

    public enum Mark: String, Sendable, CaseIterable { case bold, italic, underline, strike, code }

    /// Whether every run carries `mark`.
    public static func all(_ mark: Mark, in runs: [NotesRun]) -> Bool {
        !runs.isEmpty && runs.allSatisfy { value(mark, $0) }
    }

    /// Turns `mark` on for the whole block, or off when it is already on everywhere.
    public static func toggle(_ mark: Mark, in runs: [NotesRun]) -> [NotesRun] {
        let on = !all(mark, in: runs)
        return merge(runs.map { r in
            var r = r
            switch mark {
            case .bold: r.bold = on
            case .italic: r.italic = on
            case .underline: r.underline = on
            case .strike: r.strike = on
            case .code: r.code = on
            }
            return r
        })
    }

    /// A colour (`#RRGGBB`) on the whole block; nil takes it off.
    public static func color(_ color: String?, in runs: [NotesRun]) -> [NotesRun] {
        merge(runs.map { var r = $0; r.color = color; return r })
    }

    static func value(_ mark: Mark, _ r: NotesRun) -> Bool {
        switch mark {
        case .bold: r.bold
        case .italic: r.italic
        case .underline: r.underline
        case .strike: r.strike
        case .code: r.code
        }
    }

    /// Neighbouring runs with the same marks become one.
    public static func merge(_ runs: [NotesRun]) -> [NotesRun] {
        var out: [NotesRun] = []
        for r in runs where !r.text.isEmpty {
            if let last = out.last, last.with(text: "") == r.with(text: "") { out[out.count - 1].text += r.text } else { out.append(r) }
        }
        return out
    }

    /// A block whose text got a line break (Return in the editor) splits in two at it: the second
    /// part keeps a list item's kind (an unticked item for a checklist), anything else becomes a
    /// paragraph. A Return on an empty list item ends the list instead (it becomes a paragraph).
    public static func splitAtReturn(_ block: NotesBlock, text: String) -> [NotesBlock] {
        guard let nl = text.firstIndex(of: "\n") else {
            var b = block
            b.runs = replaceText(block.runs ?? [], with: text)
            return [b]
        }
        let head = String(text[..<nl])
        let tail = String(text[text.index(after: nl)...])
        if block.kind.isListItem && head.isEmpty && (block.runs ?? []).allSatisfy({ $0.text.isEmpty }) {
            return [NotesBlock.paragraph(tail)]
        }
        let headRuns = replaceText(block.runs ?? [], with: head + tail)
        // the marks of the text before the break carry on after it
        var first = block
        first.runs = slice(headRuns, 0, head.count)
        var second: NotesBlock
        switch block.kind {
        case .bullet, .ordered: second = NotesBlock(block.kind, indent: block.indent ?? 0)
        case .check: second = NotesBlock(.check, indent: block.indent ?? 0, checked: false)
        default: second = NotesBlock(.paragraph)
        }
        second.runs = slice(headRuns, head.count, head.count + tail.count)
        return [first] + splitAtReturn(second, text: tail)
    }

    /// The runs covering characters `from..<to`.
    static func slice(_ runs: [NotesRun], _ from: Int, _ to: Int) -> [NotesRun] {
        var out: [NotesRun] = []
        var pos = 0
        for r in runs {
            let n = r.text.count
            let a = max(from, pos), b = min(to, pos + n)
            if a < b {
                let s = r.text.index(r.text.startIndex, offsetBy: a - pos)
                let e = r.text.index(r.text.startIndex, offsetBy: b - pos)
                out.append(r.with(text: String(r.text[s..<e])))
            }
            pos += n
        }
        return merge(out)
    }
}
