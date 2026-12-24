import CoreText
import SwiftUI
import UIKit

/// Gabarito, OwnWing's display face: titles, buttons, app names, tabs, chips and big numbers. Everything read
/// at length stays the system's font. Every size follows the person's text size.
public enum Typeface {
    /// What it is used for, with its size at the usual text size.
    public enum Use: Sendable {
        /// a page's title on the wall
        case page
        /// the title of a floor page (empty, done, locked)
        case moment
        /// a month, a big heading on the sheet
        case title
        /// a section's heading, a card's name, a pushed page's title
        case heading
        /// a main button
        case button
        /// a group's heading, a segment
        case label
        /// a chip, a tab, a small button
        case chip
        /// a logo's letter, a clock, a count: any size
        case number(CGFloat)

        public var size: CGFloat {
            switch self {
            case .page: 40
            case .moment: 36
            case .title: 24
            case .heading: 18
            case .button: 17
            case .label: 15
            case .chip: 14
            case .number(let s): s
            }
        }
        /// Tighter as it grows, in ems.
        var em: CGFloat {
            switch self {
            case .page, .moment: -0.03
            case .number(let s): s >= 40 ? -0.04 : -0.02
            case .chip, .label, .button: 0
            default: -0.02
            }
        }
        var style: Font.TextStyle {
            switch self {
            case .page, .moment: .largeTitle
            case .title: .title2
            case .heading: .headline
            case .button: .body
            case .label: .subheadline
            case .chip: .footnote
            case .number(let s): s >= 34 ? .largeTitle : s >= 22 ? .title2 : .headline
            }
        }
        var uiStyle: UIFont.TextStyle {
            switch self {
            case .page, .moment: .largeTitle
            default: .headline
            }
        }
    }

    public static let name = "Gabarito-Regular_ExtraBold"

    /// Known to the app from the first use on, once.
    static let registered: Bool = {
        guard let url = Bundle.module.url(forResource: "Gabarito", withExtension: "ttf") else { return false }
        return CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }()

    static func font(_ use: Use) -> Font {
        _ = registered
        return .custom(name, size: use.size, relativeTo: use.style)
    }

    /// The same for UIKit's bars.
    public static func uiFont(_ use: Use, maximum: CGFloat? = nil) -> UIFont {
        _ = registered
        let base = UIFont(name: name, size: use.size) ?? .systemFont(ofSize: use.size, weight: .heavy)
        let metrics = UIFontMetrics(forTextStyle: use.uiStyle)
        return maximum.map { metrics.scaledFont(for: base, maximumPointSize: $0) } ?? metrics.scaledFont(for: base)
    }
}

public extension Font {
    /// Gabarito for `use`. On a view, `typeface(_:)` also sets the spacing.
    static func display(_ use: Typeface.Use) -> Font { Typeface.font(use) }

    /// Gabarito at a size the layout fixes (a clock's digits in a ring): the person's text size doesn't change it.
    static func display(fixed size: CGFloat) -> Font { _ = Typeface.registered; return .custom(Typeface.name, fixedSize: size) }
}

public extension View {
    /// Gabarito for `use`, with its spacing between letters.
    func typeface(_ use: Typeface.Use) -> some View {
        font(.display(use)).tracking(use.size * use.em)
    }
}
