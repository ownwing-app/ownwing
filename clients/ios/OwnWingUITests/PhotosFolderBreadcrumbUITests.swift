import XCTest

/// The folder path above a folder's title: each parent is a tap away, the open folder is not.
/// Needs a Photos dev server with the test library (Camera/2024/2024-10): run with
/// TEST_RUNNER_OWNWING_DEV_PHOTOS_URL and TEST_RUNNER_OWNWING_DEV_PHOTOS_COOKIE. Skips without them.
final class PhotosFolderBreadcrumbUITests: XCTestCase {
    var app: XCUIApplication!

    func launch(_ route: String) throws {
        continueAfterFailure = false
        let env = ProcessInfo.processInfo.environment
        guard let url = env["OWNWING_DEV_PHOTOS_URL"], let cookie = env["OWNWING_DEV_PHOTOS_COOKIE"], !url.isEmpty, !cookie.isEmpty else {
            throw XCTSkip("no Photos dev server")
        }
        app = XCUIApplication()
        app.launchEnvironment["OWNWING_DEV_STILL"] = "1"
        app.launchEnvironment["OWNWING_DEV_PHOTOS_URL"] = url
        app.launchEnvironment["OWNWING_DEV_PHOTOS_COOKIE"] = cookie
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = route
        app.launch()
    }

    func current(_ name: String) -> XCUIElement { app.descendants(matching: .any)["\(name), current folder"] }

    /// Folders › Camera › 2024 › 2024-10: tapping "Camera" goes back down the stack to it, and Back
    /// then returns to the folders it was opened from.
    func testParentGoesBackToIt() throws {
        try launch("photos/more/folders/Camera/2024/2024-10")
        XCTAssertTrue(current("2024-10").waitForExistence(timeout: 20), "the deep folder opened")
        XCTAssertFalse(app.buttons["Go to folder 2024-10"].exists, "the open folder is not a link")
        app.buttons["Go to folder Camera"].tap()
        XCTAssertTrue(current("Camera").waitForExistence(timeout: 6), "landed on Camera")
        XCTAssertTrue(app.buttons["Go to folder Photos"].exists)
        XCTAssertFalse(app.buttons["Go to folder 2024"].exists, "2024 was popped")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssertTrue(app.staticTexts["Folders"].waitForExistence(timeout: 6), "Back goes to the root folders")
    }

    /// "Show in folder" from the viewer pushes the photo's folder alone; tapping "Photos" puts the
    /// root in its place, and Back returns to the photo.
    func testShowInFolderThenRoot() throws {
        try launch("photos/library/viewer")
        let more = app.buttons["More actions"]
        XCTAssertTrue(more.waitForExistence(timeout: 20), "the viewer opened")
        more.tap()
        let show = app.buttons["Show in folder"]
        XCTAssertTrue(show.waitForExistence(timeout: 5))
        show.tap()
        let root = app.buttons["Go to folder Photos"]
        XCTAssertTrue(root.waitForExistence(timeout: 8), "the folder opened with its path")
        root.tap()
        XCTAssertTrue(app.staticTexts["Folders"].waitForExistence(timeout: 6), "landed on the root folders")
        XCTAssertFalse(app.buttons["Go to folder Photos"].exists, "the root has no path")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssertTrue(app.buttons["More actions"].waitForExistence(timeout: 6), "Back returns to the photo")
    }
}
