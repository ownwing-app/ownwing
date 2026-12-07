// swift-tools-version: 6.2
// OwnWing's helpers for an extension's iPhone module (tools/agent/design/extensions.md § On the iPhone):
// OwnWing-token decoding and verification, events, and the step-up helpers. The module protocol itself
// is `OwnWingModule` in OwnWingUI (clients/ios/Packages/OwnWingCore/Sources/OwnWingUI/OwnWingModule.swift), and
// the app's step-up provider is `OwnWingStepUp` in OwnWingCore: depend on those for the module, on this
// for the token rules. Foundation + CryptoKit on Apple platforms; swift-crypto on Linux (tests).
import PackageDescription

#if os(Linux)
let dependencies: [Package.Dependency] = [
    .package(url: "https://github.com/apple/swift-crypto.git", "3.0.0" ..< "5.0.0"),
]
let crypto: [Target.Dependency] = [.product(name: "Crypto", package: "swift-crypto")]
#else
let dependencies: [Package.Dependency] = []
let crypto: [Target.Dependency] = []
#endif

let package = Package(
    name: "OwnWingSDK",
    platforms: [.iOS(.v26), .macOS(.v26)],
    products: [
        .library(name: "OwnWingSDK", targets: ["OwnWingSDK"]),
    ],
    dependencies: dependencies,
    targets: [
        .target(name: "OwnWingSDK", dependencies: crypto),
        .testTarget(name: "OwnWingSDKTests", dependencies: ["OwnWingSDK"]),
    ],
    swiftLanguageModes: [.v6]
)
