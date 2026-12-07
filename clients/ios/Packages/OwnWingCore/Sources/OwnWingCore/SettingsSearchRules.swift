import Foundation

/// Settings' small semantic search, the same on the web (apps/auth/web/src/settingsWords.ts) and Android
/// (`SettingsSearchRules` in core/LanguageRules.kt), cases in packages/contracts/auth/settings-search.json:
/// every word of the query starts a word of the text (a row's title, the line under it and the words people
/// use for it), or, from 4 letters, is one typo from such a word or from its start. Case and accents never count.
public enum SettingsSearchRules {
    static func words(_ s: String) -> [String] {
        s.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil).lowercased()
            .components(separatedBy: CharacterSet.alphanumerics.inverted).filter { !$0.isEmpty }
    }

    /// At most one letter added, dropped, changed, or two swapped.
    static func near(_ a: [Character], _ b: [Character]) -> Bool {
        if abs(a.count - b.count) > 1 { return false }
        var i = 0
        while i < a.count, i < b.count, a[i] == b[i] { i += 1 }
        if i == a.count || i == b.count { return abs(a.count - b.count) <= 1 }
        let swap = i + 1 < a.count && i + 1 < b.count && a[i] == b[i + 1] && a[i + 1] == b[i] && a[(i + 2)...].elementsEqual(b[(i + 2)...])
        return swap || a[(i + 1)...].elementsEqual(b[(i + 1)...]) || a[i...].elementsEqual(b[(i + 1)...]) || a[(i + 1)...].elementsEqual(b[i...])
    }

    public static func matches(_ query: String, _ text: String) -> Bool {
        let want = words(query)
        if want.isEmpty { return false }
        let have = words(text).map(Array.init)
        return want.allSatisfy { w in
            let wc = Array(w)
            return have.contains { h in
                h.starts(with: wc) || (wc.count >= 3 && String(h).contains(w)) || (wc.count >= 4 && (near(wc, h) || near(wc, Array(h.prefix(wc.count)))))
            }
        }
    }
}
