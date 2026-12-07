import SwiftUI
import OwnWingCore

/// A translated sentence with some placeholder values styled apart, as one `Text`:
///
///     styledT("ios.x.fee", "Deduct the {fee} fee.", ["fee": amount], ["fee": { $0.fontWeight(.semibold) }])
///
/// The sentence stays one message (the translator orders the words); only the inserted values named in
/// `styles` get the style. Values must be strings (format numbers before). Modifiers on the result
/// (`.font`, `.foregroundStyle`) apply to the whole sentence as for any `Text`.
public func styledT(_ id: String, _ english: String, _ vars: [String: Any] = [:], _ styles: [String: (Text) -> Text]) -> Text {
    var out = Text(verbatim: "")
    for run in tSegments(id, english, vars, styled: Set(styles.keys)) {
        let piece = Text(verbatim: run.text)
        out = out + (run.key.flatMap { styles[$0] }.map { $0(piece) } ?? piece)
    }
    return out
}
