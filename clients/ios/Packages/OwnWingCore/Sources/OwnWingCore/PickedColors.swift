import Foundation

/// The colours a person picks from for a calendar, a list or an address book, in this order on every system
/// (`COLORS` in the web apps' `manage.tsx`).
public enum PickedColors {
    public static let all: [String] = ["#ff6152", "#ff9a3d", "#ffc83d", "#a3d43b", "#2dbe8d", "#17b8c4", "#36a9ff", "#9a7bff", "#ff7fa8", "#8fa9cc"]
    /// what a new one starts with
    public static let calendar = "#ff6152"
    public static let list = "#2dbe8d"
    public static let book = "#17b8c4"
    /// one whose colour is missing
    public static let fallback = "#8fa9cc"
}
