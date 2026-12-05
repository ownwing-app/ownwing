// Every string the person sees: t("desktop.<area>.<what>", "English"), with {name} placeholders.
// A translation is Locales/<code>.json in the bundle ({"desktop.menu.pause": "…"}), chosen from
// the Mac's preferred languages (BCP 47 `pt-BR` → file `pt_BR`, then the base language); English
// when there is none.
import Foundation

/// The catalog code (`pt_BR`) for a BCP 47 tag (`pt-BR`, `zh-Hant-TW`, `de-AT`) among `available`:
/// the tag with `_` and without its script, else the base language, else the one regional catalog
/// of that language (`et` → `et_EE`). nil: English.
func catalogCode(for tag: String, available: Set<String>) -> String? {
    let parts = tag.replacingOccurrences(of: "_", with: "-").split(separator: "-").map(String.init)
    guard let first = parts.first, !first.isEmpty else { return nil }
    let base = first.lowercased()
    if let region = parts.dropFirst().first(where: { $0.count == 2 || ($0.count == 3 && $0.allSatisfy(\.isNumber)) }) {
        let full = "\(base)_\(region.uppercased())"
        if available.contains(full) { return full }
    }
    if available.contains(base) { return base }
    return available.sorted().first { $0.hasPrefix("\(base)_") }
}

private let table: [String: String] = {
    let urls = Bundle.main.urls(forResourcesWithExtension: "json", subdirectory: "Locales") ?? []
    let files = Dictionary(urls.map { ($0.deletingPathExtension().lastPathComponent, $0) }, uniquingKeysWith: { a, _ in a })
    for lang in Locale.preferredLanguages {
        if let code = catalogCode(for: lang, available: Set(files.keys)),
           let data = try? Data(contentsOf: files[code]!),
           let map = try? JSONDecoder().decode([String: String].self, from: data) {
            return map
        }
    }
    return [:]
}()

func t(_ id: String, _ english: String, _ args: [String: String] = [:]) -> String {
    args.reduce(table[id] ?? english) { $0.replacingOccurrences(of: "{\($1.key)}", with: $1.value) }
}
