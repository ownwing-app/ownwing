// swift-tools-version: 6.2
// OwnWing Drive for Mac (decision 0022): DriveCore, the server calls and rules it makes (Foundation and
// OwnWingCore only), tested with `swift test`. The app and its File Provider are an Xcode project
// (project.yml, XcodeGen) that builds on this package: clients/drive/scripts/mac.sh.
import PackageDescription

let package = Package(
    name: "OwnWingDrive",
    platforms: [.macOS(.v14)],
    products: [.library(name: "DriveCore", targets: ["DriveCore"])],
    dependencies: [
        // t(), PKCE and the 54 languages, the same runtime as the iPhone's
        .package(path: "../../ios/Packages/OwnWingCore"),
    ],
    targets: [
        .target(name: "DriveCore", dependencies: [.product(name: "OwnWingCore", package: "OwnWingCore")]),
        .testTarget(name: "DriveCoreTests", dependencies: ["DriveCore", .product(name: "OwnWingCore", package: "OwnWingCore")]),
    ]
)
