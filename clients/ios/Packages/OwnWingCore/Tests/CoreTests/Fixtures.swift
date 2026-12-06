import Foundation

/// Reads a contract fixture from the repo's `packages/contracts/` folder (shared by web and iOS).
enum Fixtures {
    /// The repository root: …/clients/ios/Packages/OwnWingCore/Tests/CoreTests/Fixtures.swift, seven levels up.
    static var repo: URL {
        var u = URL(fileURLWithPath: #filePath)
        for _ in 0..<7 { u.deleteLastPathComponent() }
        return u
    }

    static var root: URL { repo.appendingPathComponent("packages").appendingPathComponent("contracts") }

    static func data(_ module: String, _ name: String) throws -> Data {
        try Data(contentsOf: root.appendingPathComponent(module).appendingPathComponent(name))
    }
}
