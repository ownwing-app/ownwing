import XCTest

/// Photos › Backup, driven like a finger would, in demo mode (OWNWING_DEV_BACKUP_DEMO: fixed numbers, no
/// server, no photo permission), so it runs anywhere.
final class BackupSettingsUITests: XCTestCase {
    var app: XCUIApplication!

    override func setUpWithError() throws {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchEnvironment["OWNWING_DEV_STILL"] = "1"
        app.launchEnvironment["OWNWING_DEV_BACKUP_DEMO"] = "1"
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "photos/more/backup"
        app.launch()
        XCTAssertTrue(app.staticTexts["backup.status"].waitForExistence(timeout: 20), "the Backup page opened")
    }

    /// Form rows below the fold exist only once scrolled to: swipe up until it can be tapped.
    @discardableResult
    func reveal(_ e: XCUIElement, file: StaticString = #filePath, line: UInt = #line) -> XCUIElement {
        for _ in 0..<10 {
            if e.exists && e.isHittable { return e }
            app.swipeUp()
        }
        XCTAssertTrue(e.exists, "found \(e)", file: file, line: line)
        return e
    }

    /// The status card says where things stand, and Pause / Resume change it.
    func testStatusPauseAndResume() throws {
        let status = app.staticTexts["backup.status"]
        XCTAssertTrue(status.waitForExistence(timeout: 20), "the Backup page opened")
        XCTAssertEqual(status.label, "Backing up · 312 left")
        XCTAssertTrue(app.buttons["backup.now"].exists)

        app.buttons["backup.pause"].tap()
        let hour = app.buttons["For an hour"]
        XCTAssertTrue(hour.waitForExistence(timeout: 5), "the pause menu opened")
        hour.tap()
        XCTAssertTrue(status.label.hasPrefix("Paused until"), status.label)

        let resume = app.buttons["backup.resume"]
        XCTAssertTrue(resume.waitForExistence(timeout: 5))
        resume.tap()
        XCTAssertEqual(status.label, "Backing up · 312 left")
    }

    /// Videos on mobile data only shows once mobile data is allowed.
    func testMobileDataOptions() throws {
        let cellular = reveal(app.switches["backup.cellular"])
        XCTAssertFalse(app.switches["backup.cellularVideos"].exists)
        cellular.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
        XCTAssertTrue(app.switches["backup.cellularVideos"].waitForExistence(timeout: 5), "the video switch appears")
        cellular.coordinate(withNormalizedOffset: CGVector(dx: 0.94, dy: 0.5)).tap()
        XCTAssertFalse(app.switches["backup.cellularVideos"].waitForExistence(timeout: 2))
    }

    /// The issues list retries what did not go through.
    func testIssuesRetryAll() throws {
        reveal(app.buttons["backup.issues"]).tap()
        XCTAssertTrue(app.staticTexts["IMG_8812.MOV"].waitForExistence(timeout: 5), "the issues are listed")
        app.buttons["backup.retryAll"].tap()
        XCTAssertTrue(app.staticTexts["Nothing needs a look. Every photo went through or is on its way."].waitForExistence(timeout: 5))
    }

    /// Needs a look groups photos by what went wrong and fixes them one by one; a skipped photo
    /// can come back.
    func testIssuesFixOptions() throws {
        reveal(app.buttons["backup.issues"]).tap()
        XCTAssertTrue(app.staticTexts["IMG_8655.HEIC"].waitForExistence(timeout: 5), "the issues are listed")
        app.buttons["backup.fix.demo-3"].tap()
        let original = app.buttons["Back up the original instead"]
        XCTAssertTrue(original.waitForExistence(timeout: 5), "a refused edit offers the original")
        original.tap()
        XCTAssertTrue(app.staticTexts["IMG_8655.HEIC"].waitForNonExistence(timeout: 5))
        app.buttons["backup.fix.demo-1"].tap()
        XCTAssertTrue(app.buttons["Open Photos to download it"].waitForExistence(timeout: 5), "only in iCloud: Photos downloads it")
        app.buttons["Don't back up this one"].tap()
        XCTAssertTrue(app.staticTexts["Skipped by you"].waitForExistence(timeout: 5))
        app.buttons["Back up"].tap()
        XCTAssertTrue(app.staticTexts["Skipped by you"].waitForNonExistence(timeout: 5))
    }

    /// Deleted in Photos: a row with the count, a sheet that explains, Back up again clears it.
    func testDeletedInPhotos() throws {
        let row = reveal(app.buttons["backup.deleted"])
        XCTAssertTrue(row.label.contains("Deleted in OwnWing Photos"), row.label)
        row.tap()
        XCTAssertTrue(app.staticTexts["1 in the OwnWing Photos trash · 2 deleted"].waitForExistence(timeout: 5), "the sheet says where they are")
        XCTAssertTrue(app.buttons["deleted.delete"].exists, "Delete from iPhone too is offered")
        app.buttons["deleted.backup"].tap()
        XCTAssertTrue(app.buttons["backup.deleted"].waitForNonExistence(timeout: 5), "nothing left deleted in OwnWing Photos")
    }

    /// Albums: choose one, and the row says so.
    func testChooseAlbums() throws {
        reveal(app.buttons["backup.albums"]).tap()
        let trip = app.buttons["backup.album.Trip to Rabat"]
        XCTAssertTrue(trip.waitForExistence(timeout: 5), "the albums are listed")
        trip.tap()
        app.navigationBars["Albums"].buttons["Back"].tap() // Home's bar is behind the app: name this one
        let row = reveal(app.buttons["backup.albums"])
        XCTAssertTrue(row.label.contains("1 chosen"), row.label)
    }
}

/// A phone with nothing backed up yet: the status says so (never "All 0 … backed up") and
/// Back up now waits for something to send.
final class BackupEmptyUITests: XCTestCase {
    func testNothingToBackUpYet() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["OWNWING_DEV_STILL"] = "1"
        app.launchEnvironment["OWNWING_DEV_BACKUP_DEMO"] = "empty"
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "photos/more/backup"
        app.launch()
        let status = app.staticTexts["backup.status"]
        XCTAssertTrue(status.waitForExistence(timeout: 20))
        XCTAssertEqual(status.label, "Nothing to back up yet")
        XCTAssertFalse(app.buttons["backup.now"].isEnabled, "nothing waits: Back up now is off")
        XCTAssertFalse(app.buttons["freeup.button"].exists, "nothing backed up: nothing to free")
    }
}
