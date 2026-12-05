// swift-tools-version: 6.2
// __Name__'s native module for the OwnWing iPhone app (tools/agent/design/extensions.md § On the iPhone),
// written by `./ownwing ext new` from tools/templates/extension-ios: __Type__Core (Foundation only: the
// models and the API client; builds and tests on Linux too) and __Type__Feature (SwiftUI screens and
// `__Type__Module`, the `OwnWingModule` the app's hub picks up). It uses only what OwnWing's core
// packages export. clients/ios/scripts/extensions.sh adds it to the app because ownwing-extension.json names
// it in "ios".
import PackageDescription

let coreTargets: [Target] = [
    .target(name: "__Type__Core", dependencies: [.product(name: "OwnWingCore", package: "OwnWingCore")]),
    .testTarget(name: "__Type__Tests", dependencies: ["__Type__Core", .product(name: "OwnWingCore", package: "OwnWingCore")]),
]

var products: [Product] = [
    .library(name: "__Type__Core", targets: ["__Type__Core"]),
]

let dependencies: [Package.Dependency] = [
    .package(path: "../../../clients/ios/Packages/OwnWingCore"),
]

#if os(Linux)
let uiTargets: [Target] = []
#else
let uiTargets: [Target] = [
    .target(name: "__Type__Feature", dependencies: [
        "__Type__Core",
        .product(name: "OwnWingCore", package: "OwnWingCore"),
        .product(name: "OwnWingUI", package: "OwnWingCore"),
    ], resources: [.copy("Locales")]),
]
products += [
    .library(name: "__Type__Feature", targets: ["__Type__Feature"]),
]
#endif

let package = Package(
    name: "__Type__Extension",
    platforms: [.iOS(.v26), .macOS(.v26)],
    products: products,
    dependencies: dependencies,
    targets: coreTargets + uiTargets,
    swiftLanguageModes: [.v5]
)
