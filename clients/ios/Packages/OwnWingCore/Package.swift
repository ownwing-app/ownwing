// swift-tools-version: 6.2
// OwnWing's core: one target pair per core module: <Module>Core (Foundation only: models, API,
// parsing, rules; builds and tests on Linux too) and <Module>Feature (SwiftUI screens). An
// extension's native module is its own package (extensions/<id>/ios) that depends on this one
// (tools/agent/design/extensions.md).
import PackageDescription

let coreTargets: [Target] = [
    .target(name: "OwnWingCore"),
    .target(name: "PhotosCore", dependencies: ["OwnWingCore"]),
    .target(name: "FilesCore", dependencies: ["OwnWingCore"]),
    .target(name: "NotesCore", dependencies: ["OwnWingCore"]),
    .target(name: "CalendarCore", dependencies: ["OwnWingCore"]),
    .target(name: "RemindersCore", dependencies: ["OwnWingCore", "CalendarCore"]),
    .target(name: "ContactsCore", dependencies: ["OwnWingCore"]),
    // the adaptive UI's document, expressions, actions and offline cache (packages/contracts/ui); Foundation only
    .target(name: "UICore", dependencies: ["OwnWingCore"]),
    .testTarget(name: "CoreTests", dependencies: ["OwnWingCore", "PhotosCore", "FilesCore", "NotesCore", "CalendarCore", "RemindersCore", "ContactsCore", "UICore"]),
]

var products: [Product] = [
    .library(name: "OwnWingCore", targets: ["OwnWingCore"]),
    .library(name: "PhotosCore", targets: ["PhotosCore"]),
    .library(name: "FilesCore", targets: ["FilesCore"]),
    .library(name: "NotesCore", targets: ["NotesCore"]),
    .library(name: "CalendarCore", targets: ["CalendarCore"]),
    .library(name: "RemindersCore", targets: ["RemindersCore"]),
    .library(name: "ContactsCore", targets: ["ContactsCore"]),
    .library(name: "UICore", targets: ["UICore"]),
]

#if os(Linux)
let uiTargets: [Target] = []
#else
let uiTargets: [Target] = [
    // Resources: Gabarito, the display face (Typeface.swift)
    .target(name: "OwnWingUI", dependencies: ["OwnWingCore"], resources: [.process("Resources")]),
    .target(name: "PhotosFeature", dependencies: ["OwnWingUI", "PhotosCore"]),
    .target(name: "FilesFeature", dependencies: ["OwnWingUI", "FilesCore"]),
    .target(name: "NotesFeature", dependencies: ["OwnWingUI", "NotesCore"]),
    .target(name: "CalendarFeature", dependencies: ["OwnWingUI", "CalendarCore", "RemindersCore"]),
    .target(name: "RemindersFeature", dependencies: ["OwnWingUI", "RemindersCore", "CalendarFeature"]),
    .target(name: "ContactsFeature", dependencies: ["OwnWingUI", "ContactsCore"]),
    // the adaptive UI's SwiftUI renderer and the module that opens an extension's screens (packages/contracts/ui)
    .target(name: "UIFeature", dependencies: ["OwnWingUI", "UICore"]),
]
products += [
    .library(name: "OwnWingUI", targets: ["OwnWingUI"]),
    .library(name: "PhotosFeature", targets: ["PhotosFeature"]),
    .library(name: "FilesFeature", targets: ["FilesFeature"]),
    .library(name: "NotesFeature", targets: ["NotesFeature"]),
    .library(name: "CalendarFeature", targets: ["CalendarFeature"]),
    .library(name: "RemindersFeature", targets: ["RemindersFeature"]),
    .library(name: "ContactsFeature", targets: ["ContactsFeature"]),
    .library(name: "UIFeature", targets: ["UIFeature"]),
]
#endif

let package = Package(
    name: "OwnWingCore",
    // macOS: OwnWing Drive (clients/drive/mac) uses OwnWingCore, its t() and languages; nothing else here is built for the Mac
    platforms: [.iOS(.v26), .macOS(.v14)],
    products: products,
    targets: coreTargets + uiTargets,
    // Swift 5 mode for now (ADR 0004); Swift 6 mode once the app settles
    swiftLanguageModes: [.v5]
)
