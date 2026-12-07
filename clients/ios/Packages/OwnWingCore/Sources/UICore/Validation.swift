import Foundation

/// A form field's rules, checked before `submit` runs and as the person leaves a field
/// (packages/contracts/ui/README.md § 4.3): `required`, `minLength`/`maxLength` (code points), `min`/`max`
/// (numbers; dates compared as dates). The `validate` expression runs after these, in the renderer.
public enum UIValidation {
    public enum Problem: Equatable, Sendable {
        case required
        case tooShort(Int)
        case tooLong(Int)
        case below(Double)
        case above(Double)
        case beforeDate(String)
        case afterDate(String)
    }

    /// The first rule `value` breaks, or nil. `kind` is the field's kind; `min`/`max` are numbers or
    /// ISO dates.
    public static func problem(kind: String, value: JSON, required: Bool, min: JSON?, max: JSON?, minLength: Int?, maxLength: Int?) -> Problem? {
        let empty: Bool
        switch value {
        case .null: empty = true
        case .string(let s): empty = s.isEmpty
        case .list(let l): empty = l.isEmpty
        default: empty = false
        }
        if required && empty { return .required }
        if empty { return nil }
        if case .string(let s) = value {
            let n = s.unicodeScalars.count
            if let minLength, n < minLength { return .tooShort(minLength) }
            if let maxLength, n > maxLength { return .tooLong(maxLength) }
        }
        switch value {
        case .number(let x):
            if let lo = min?.number, x < lo { return .below(lo) }
            if let hi = max?.number, x > hi { return .above(hi) }
        case .string(let s) where ["date", "time", "datetime"].contains(kind):
            if let lo = min?.string, Expr.compareStrings(s, lo) < 0 { return .beforeDate(lo) }
            if let hi = max?.string, Expr.compareStrings(s, hi) > 0 { return .afterDate(hi) }
        default: break
        }
        return nil
    }
}
