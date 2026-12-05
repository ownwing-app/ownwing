import XCTest
@testable import PhotosCore

/// The folder breadcrumb: how a path splits (like the web's FolderPath) and where a tap lands.
final class PhotosFolderPathTests: XCTestCase {
    func testSegments() {
        let s = FolderPath("2024/Trips/Paris").segments
        XCTAssertEqual(s.map(\.name), ["Photos", "2024", "Trips", "Paris"])
        XCTAssertEqual(s.map(\.path), ["", "2024", "2024/Trips", "2024/Trips/Paris"])
        XCTAssertEqual(s.map(\.isCurrent), [false, false, false, true])
        XCTAssertEqual(FolderPath("2024/Trips/Paris").name, "Paris")
    }

    func testRootAndStraySlashes() {
        let root = FolderPath("")
        XCTAssertEqual(root.segments.map(\.name), ["Photos"])
        XCTAssertTrue(root.segments[0].isCurrent)
        XCTAssertEqual(root.name, "Photos")
        XCTAssertEqual(FolderPath("/Camera//2024/").path, "Camera/2024")
        XCTAssertEqual(FolderPath("Camera Uploads/Sara’s iPhone").segments.last?.name, "Sara’s iPhone")
    }

    func testContains() {
        XCTAssertTrue(FolderPath("").contains(FolderPath("A")))
        XCTAssertTrue(FolderPath("A").contains(FolderPath("A/B")))
        XCTAssertFalse(FolderPath("A").contains(FolderPath("AB")))
        XCTAssertFalse(FolderPath("A/B").contains(FolderPath("A")))
        XCTAssertFalse(FolderPath("A").contains(FolderPath("A")))
    }

    // MARK: where a tap lands

    func testBackToAFolderAlreadyInTheStack() {
        // More › Folders › 2024 › Trips › Paris; tap "2024"
        let stack: [String?] = ["", "2024", "2024/Trips", "2024/Trips/Paris"]
        XCTAssertTrue(FolderJump.plan(stack: stack, to: "2024") == (2, false))
        XCTAssertTrue(FolderJump.plan(stack: stack, to: "") == (1, false))
        // tapping the open folder changes nothing
        XCTAssertTrue(FolderJump.plan(stack: stack, to: "2024/Trips/Paris") == (4, false))
    }

    func testReplacesFoldersOpenedFromElsewhere() {
        // Home's "Camera" tile then its 2024 folder; tap "Photos": the folders give way to the root,
        // and Back still returns to Home
        XCTAssertTrue(FolderJump.plan(stack: ["Camera", "Camera/2024"], to: "") == (0, true))
        // the viewer's Show in folder pushed a deep folder; tap a parent
        XCTAssertTrue(FolderJump.plan(stack: [nil, "2024/Trips/Paris"], to: "2024") == (1, true))
    }

    func testKeepsParentsAboveTheTarget() {
        XCTAssertTrue(FolderJump.plan(stack: ["", "2024/Trips/Paris"], to: "2024/Trips") == (1, true))
        XCTAssertTrue(FolderJump.plan(stack: ["2024", "2024/Trips/Paris"], to: "2024/Trips") == (1, true))
    }

    func testNeverPopsPastAScreenThatIsNotAFolder() {
        // a folder under the Desk, the Desk, then a folder: tapping that first folder's path
        // goes back to it (it is in the stack)
        XCTAssertTrue(FolderJump.plan(stack: ["Camera", nil, "Camera/2024"], to: "Camera") == (1, false))
        // a folder not in the stack only replaces the folders above the Desk
        XCTAssertTrue(FolderJump.plan(stack: ["Camera", nil, "Camera/2024"], to: "") == (2, true))
    }

    func testEmptyStack() {
        XCTAssertTrue(FolderJump.plan(stack: [], to: "A") == (0, true))
    }
}
