import XCTest

/// The Photos viewer, driven like a finger would (the bugs were taps and swipes that did nothing).
/// Needs a Photos dev server: run with TEST_RUNNER_OWNWING_DEV_PHOTOS_URL and TEST_RUNNER_OWNWING_DEV_PHOTOS_COOKIE
/// (xcodebuild passes TEST_RUNNER_* to the test, which hands them to the app). Skips without them.
final class PhotosViewerUITests: XCTestCase {
    var app: XCUIApplication!

    override func setUpWithError() throws {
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
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "photos/library/viewer"
        app.launch()
    }

    /// The ⋯ menu opens and its items run (Rename opens its sheet).
    func testMoreMenuItemsWork() throws {
        let more = app.buttons["More actions"]
        XCTAssertTrue(more.waitForExistence(timeout: 20), "the viewer opened")
        more.tap()
        let rename = app.buttons["Rename"]
        XCTAssertTrue(rename.waitForExistence(timeout: 5), "the menu opened")
        XCTAssertTrue(app.buttons["Save to Photos"].exists, "Save to Photos is offered")
        rename.tap()
        XCTAssertTrue(app.navigationBars["Rename the file"].waitForExistence(timeout: 6), "Rename sheet opened")
    }

    /// The bottom bar's buttons respond: Details opens the info sheet.
    func testBottomBarButtonsWork() throws {
        let details = app.buttons["Details"]
        XCTAssertTrue(details.waitForExistence(timeout: 20))
        details.tap()
        let folder = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Folder in '")).firstMatch
        XCTAssertTrue(folder.waitForExistence(timeout: 8), "the info sheet opened")
    }

    /// Swiping left moves to the next photo (the name in the top bar changes) and the chrome stays.
    func testSwipeChangesPhoto() throws {
        let more = app.buttons["More actions"]
        XCTAssertTrue(more.waitForExistence(timeout: 20))
        sleep(2)
        let before = app.staticTexts.allElementsBoundByIndex.map(\.label).joined(separator: "|")
        app.swipeLeft(velocity: .fast)
        sleep(2)
        let after = app.staticTexts.allElementsBoundByIndex.map(\.label).joined(separator: "|")
        XCTAssertNotEqual(before, after, "a new photo is showing")
        XCTAssertTrue(app.buttons["More actions"].exists, "the chrome is still there")
        app.swipeRight(velocity: .fast)
        sleep(2)
        let back = app.staticTexts.allElementsBoundByIndex.map(\.label).joined(separator: "|")
        XCTAssertEqual(before, back, "and back again")
    }

    /// Pulling down closes the viewer.
    func testPullDownCloses() throws {
        let more = app.buttons["More actions"]
        XCTAssertTrue(more.waitForExistence(timeout: 20))
        let start = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.45))
        start.press(forDuration: 0.05, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.95)))
        XCTAssertTrue(more.waitForNonExistence(timeout: 5), "the viewer closed")
    }

    /// Edit opens the editor (a full-screen cover over the viewer).
    func testEditOpens() throws {
        let edit = app.buttons["Edit"]
        XCTAssertTrue(edit.waitForExistence(timeout: 20))
        edit.tap()
        XCTAssertTrue(app.buttons["Save"].waitForExistence(timeout: 8) || app.buttons["Cancel"].waitForExistence(timeout: 2), "the editor opened")
    }

    /// Adjust a slider, go to Filters, pick one, adjust its strength, then go to Crop: the editor
    /// keeps answering the whole way (it used to hang on the way into Filters).
    func testAdjustThenFiltersStaysResponsive() throws {
        let edit = app.buttons["Edit"]
        XCTAssertTrue(edit.waitForExistence(timeout: 20))
        edit.tap()
        XCTAssertTrue(app.buttons["Save"].waitForExistence(timeout: 10))
        sleep(2)
        let ruler = app.otherElements["Adjust strength"].firstMatch
        XCTAssertTrue(ruler.waitForExistence(timeout: 5), "the adjust ruler")
        ruler.swipeLeft()
        app.buttons["Contrast"].tap()
        ruler.swipeRight()
        let segments = app.segmentedControls.firstMatch
        segments.buttons["Filters"].tap()
        let vivid = app.buttons["Vivid"]
        XCTAssertTrue(vivid.waitForExistence(timeout: 5), "the filter strip")
        vivid.tap()
        app.otherElements["Filter strength"].firstMatch.swipeRight()
        segments.buttons["Adjust"].tap()
        XCTAssertTrue(app.buttons["Contrast"].waitForExistence(timeout: 5), "back in Adjust")
        segments.buttons["Filters"].tap()
        XCTAssertTrue(app.buttons["Dramatic"].waitForExistence(timeout: 5))
        app.buttons["Dramatic"].tap()
        segments.buttons["Crop"].tap()
        XCTAssertTrue(app.buttons["Square"].waitForExistence(timeout: 5), "still answering after Filters")
        app.buttons["Square"].tap()
        XCTAssertTrue(app.buttons["Save"].isEnabled)
    }
}

/// The library's fast-scroll bar appears while scrolling and can be dragged; the editor opens and
/// its sliders draw on the device.
final class PhotosLibraryUITests: XCTestCase {
    func launch(_ route: String) throws -> XCUIApplication {
        let env = ProcessInfo.processInfo.environment
        guard let url = env["OWNWING_DEV_PHOTOS_URL"], let cookie = env["OWNWING_DEV_PHOTOS_COOKIE"], !url.isEmpty, !cookie.isEmpty else { throw XCTSkip("no Photos dev server") }
        let app = XCUIApplication()
        app.launchEnvironment = ["OWNWING_DEV_STILL": "1", "OWNWING_DEV_PHOTOS_URL": url, "OWNWING_DEV_PHOTOS_COOKIE": cookie, "OWNWING_DEV_OPEN": "photos", "OWNWING_DEV_ROUTE": route]
        app.launch()
        return app
    }

    func testFastScrollBar() throws {
        let app = try launch("photos/library")
        XCTAssertTrue(app.buttons["Library"].waitForExistence(timeout: 20))
        sleep(3)
        app.swipeUp(velocity: .fast)
        let bar = app.otherElements["Scroll through the library"].firstMatch
        XCTAssertTrue(bar.waitForExistence(timeout: 4), "the scroll bar shows while scrolling")
        let start = bar.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.1))
        start.press(forDuration: 0.1, thenDragTo: bar.coordinate(withNormalizedOffset: CGVector(dx: 0.8, dy: 0.7)))
        let value = (bar.value as? String) ?? ""
        print("PROBE scrubber value=\(value)")
        XCTAssertFalse(value.isEmpty, "it names the month")
    }
}

/// "‹ Home" inside an app opens every app; picking one switches straight to it.
final class LauncherUITests: XCTestCase {
    func testSwitchAppsFromPhotos() throws {
        let env = ProcessInfo.processInfo.environment
        guard let url = env["OWNWING_DEV_PHOTOS_URL"], let cookie = env["OWNWING_DEV_PHOTOS_COOKIE"], !url.isEmpty, !cookie.isEmpty else { throw XCTSkip("no Photos dev server") }
        let app = XCUIApplication()
        app.launchEnvironment = ["OWNWING_DEV_STILL": "1", "OWNWING_DEV_PHOTOS_URL": url, "OWNWING_DEV_PHOTOS_COOKIE": cookie, "OWNWING_DEV_OPEN": "photos", "OWNWING_DEV_ROUTE": "photos/home"]
        app.launch()
        // the app's own "‹ Home" (top left; the hub's centre button is underneath, also "Your apps")
        let all = app.buttons.matching(identifier: "Your apps")
        XCTAssertTrue(all.firstMatch.waitForExistence(timeout: 20))
        sleep(2)
        let apps = all.allElementsBoundByIndex.first { $0.frame.minY < 200 } ?? all.firstMatch
        apps.tap()
        let files = app.buttons["Open Files"]
        XCTAssertTrue(files.waitForExistence(timeout: 5), "the launcher opened")
        files.tap()
        // no Files server in this test: its screen says so (or connects), either way it's Files
        let there = app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Files'")).firstMatch
        XCTAssertTrue(there.waitForExistence(timeout: 10), "switched to Files")
        XCTAssertFalse(app.buttons["Library"].exists, "Photos is gone")
    }
}

