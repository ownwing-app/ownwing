// swift-tools-version: 6.2
// OwnWing Drive for Mac (decision 0022): a menu-bar app that signs in with OwnWing, makes its own
// app password for Files and connects the Files drive in Finder over WebDAV. DriveCore holds the
// server calls and rules (Foundation and OwnWingCore only; `swift test`); OwnWingDrive is the app (SwiftUI, NetFS,
// the Keychain). Built into an app bundle by clients/drive/scripts/mac.sh.
import PackageDescription

let package = Package(
    name: "OwnWingDrive",
    platforms: [.macOS(.v14)],
    dependencies: [
        // t() and the 54 languages, the same runtime as the iPhone's
        .package(path: "../../ios/Packages/OwnWingCore"),
    ],
    targets: [
        .target(name: "DriveCore", dependencies: [.product(name: "OwnWingCore", package: "OwnWingCore")]),
        .executableTarget(
            name: "OwnWingDrive",
            dependencies: ["DriveCore", .product(name: "OwnWingCore", package: "OwnWingCore")],
            linkerSettings: [.linkedFramework("NetFS"), .linkedFramework("ServiceManagement")]
        ),
        .testTarget(name: "DriveCoreTests", dependencies: ["DriveCore", .product(name: "OwnWingCore", package: "OwnWingCore")]),
    ]
)
