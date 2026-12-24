import XCTest

/// Photos' Free up space in demo mode (OWNWING_DEV_BACKUP_DEMO: fixed numbers, nothing is deleted,
/// no photo permission): the floating button, the sheet, its choices, the big button.
final class FreeUpUITests: XCTestCase {
    var app: XCUIApplication!

    func launch(_ route: String) {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchEnvironment["OWNWING_DEV_STILL"] = "1"
        app.launchEnvironment["OWNWING_DEV_BACKUP_DEMO"] = "1"
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = route
        app.launch()
    }

    /// The floating button on Home opens the sheet; it checks, then frees 2.4 GB in one tap.
    func testFloatingButtonFreesSpace() throws {
        launch("photos/home")
        let button = app.buttons["freeup.button"]
        XCTAssertTrue(button.waitForExistence(timeout: 20), "the floating button shows on Home")
        XCTAssertTrue(button.label.contains("Free up 2.4 GB"), button.label)
        button.tap()
        let confirm = app.buttons["freeup.confirm"]
        XCTAssertTrue(confirm.waitForExistence(timeout: 10), "the check finished")
        XCTAssertEqual(app.staticTexts["freeup.title"].label, "Free up 2.4 GB")
        XCTAssertTrue(confirm.label.contains("Delete 1,284 items from this iPhone"), confirm.label)
        XCTAssertTrue(app.staticTexts["4 aren't backed up yet"].exists, "what stays, and why")
        confirm.tap()
        XCTAssertTrue(app.buttons["freeup.done"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.staticTexts["freeup.title"].label, "2.4 GB freed")
        app.buttons["freeup.done"].tap()
        XCTAssertTrue(app.buttons["freeup.done"].waitForNonExistence(timeout: 5), "the sheet closed")
    }

    /// The same action as a row on the Backup page.
    func testBackupRowOpensTheSheet() throws {
        launch("photos/more/backup")
        let row = app.buttons["backup.freeup"]
        XCTAssertTrue(row.waitForExistence(timeout: 20), "the row is on the Backup page")
        row.tap()
        XCTAssertTrue(app.buttons["freeup.confirm"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.switches["freeup.keepFavorites"].exists)
    }
}
