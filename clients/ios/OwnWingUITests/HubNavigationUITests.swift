import XCTest

/// Leaving an app always lands on the hub (owner, 2026-12-01: "the back button should take us back
/// to the home, not a list of apps"), however the app was opened: a tile on Home, Settings › Apps,
/// the back button's menu, or a dev route. Demo mode (OWNWING_DEV_BACKUP_DEMO): Photos signed in to nothing,
/// so it runs anywhere.
final class HubNavigationUITests: XCTestCase {
    var app: XCUIApplication!

    override func setUpWithError() throws {
        continueAfterFailure = false
        app = XCUIApplication()
        app.launchEnvironment["OWNWING_DEV_STILL"] = "1"
        app.launchEnvironment["OWNWING_DEV_BACKUP_DEMO"] = "1"
    }

    var hub: XCUIElement { app.staticTexts["hub.greeting"] }
    var back: XCUIElement { app.buttons["module.home"].firstMatch }

    /// "‹ Home" goes to the hub, with no launcher or Settings left over it.
    func assertBackLandsOnHub(file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(back.waitForExistence(timeout: 20), "the app opened", file: file, line: line)
        back.tap()
        XCTAssertTrue(hub.waitForExistence(timeout: 6), "back on the hub", file: file, line: line)
        XCTAssertTrue(hub.isHittable, "the hub is on top", file: file, line: line)
        XCTAssertFalse(app.staticTexts["launcher.title"].exists, "not the app list", file: file, line: line)
        XCTAssertFalse(app.navigationBars["Settings"].exists, "not Settings", file: file, line: line)
    }

    func testBackFromAnAppOpenedByRoute() throws {
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "photos/home"
        app.launch()
        assertBackLandsOnHub()
    }

    /// "All apps" in an app's menu opens the app list (`launcher.title`); closed, back is still the hub.
    func testBackAfterTheAppList() throws {
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "photos/home"
        app.launch()
        let account = app.buttons["Your account"].firstMatch
        XCTAssertTrue(account.waitForExistence(timeout: 20), "Photos opened")
        account.tap()
        let all = app.buttons["All apps"]
        XCTAssertTrue(all.waitForExistence(timeout: 5), "the menu has All apps")
        all.tap()
        XCTAssertTrue(app.staticTexts["launcher.title"].waitForExistence(timeout: 5), "the app list opened")
        app.buttons["Close"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["launcher.title"].waitForNonExistence(timeout: 5), "and closed")
        assertBackLandsOnHub()
    }

    func testBackFromATile() throws {
        app.launch()
        let tile = app.buttons["hub.app.photos"]
        XCTAssertTrue(tile.waitForExistence(timeout: 20))
        tile.tap()
        assertBackLandsOnHub()
    }

    func testBackFromAnAppOpenedInSettings() throws {
        app.launch()
        let settings = app.buttons["hub.settings"]
        XCTAssertTrue(settings.waitForExistence(timeout: 20))
        settings.tap()
        let row = app.buttons["settings.app.photos"]
        XCTAssertTrue(row.waitForExistence(timeout: 5), "Settings opened")
        row.tap()
        let open = app.buttons["settings.app.open"]
        XCTAssertTrue(open.waitForExistence(timeout: 5), "Photos' page in Settings")
        open.tap()
        assertBackLandsOnHub()
    }

    /// Settings › Apps › Photos › Photos Settings opens Photos at its own Settings; back from there,
    /// then "‹ Home", is the hub again.
    func testAppSettingsFromSettings() throws {
        app.launch()
        let settings = app.buttons["hub.settings"]
        XCTAssertTrue(settings.waitForExistence(timeout: 20))
        settings.tap()
        app.buttons["settings.app.photos"].tap()
        let open = app.buttons["settings.app.settings"]
        XCTAssertTrue(open.waitForExistence(timeout: 5), "Photos' page in Settings")
        open.tap()
        let photosSettings = app.navigationBars["Settings"]
        XCTAssertTrue(photosSettings.waitForExistence(timeout: 20), "Photos opened at its Settings")
        XCTAssertFalse(app.buttons["settings.app.open"].exists, "OwnWing's Settings has gone")
        photosSettings.buttons.firstMatch.tap()
        assertBackLandsOnHub()
    }

    /// Holding "‹ Home" lists the other apps; picking one switches straight to it, and back
    /// from there is the hub.
    func testSwitchFromTheBackButtonsMenu() throws {
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "photos"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "photos/home"
        app.launch()
        XCTAssertTrue(back.waitForExistence(timeout: 20), "Photos opened")
        back.press(forDuration: 1.0)
        // Home's own Files logo (hub.app.files) is still in the tree behind Photos
        let files = app.buttons.matching(NSPredicate(format: "label == 'Files' AND identifier == ''")).firstMatch
        XCTAssertTrue(files.waitForExistence(timeout: 5), "the menu lists the other apps")
        files.tap()
        let filesScreen = app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'Files'")).firstMatch
        XCTAssertTrue(filesScreen.waitForExistence(timeout: 10), "Files opened")
        XCTAssertFalse(app.buttons["Backup"].exists && app.buttons["Memories"].exists, "Photos has gone")
        assertBackLandsOnHub()
    }
}
