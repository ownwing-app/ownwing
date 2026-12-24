import XCTest

/// Settings › Health with the sample extension: Connect asks the system, everything is allowed, and every HealthKit
/// query runs to its end on the simulator's empty health data (a query HealthKit dislikes stops the app).
final class HealthUITests: XCTestCase {
    func testConnectReadsHealth() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["OWNWING_DEV_STILL"] = "1"
        app.launchEnvironment["OWNWING_DEV_HOME"] = "1"
        app.launchEnvironment["OWNWING_DEV_OPEN"] = "settings"
        app.launchEnvironment["OWNWING_DEV_ROUTE"] = "settings/health"
        app.launchEnvironment["OWNWING_DEV_PERSON"] = #"{"sub":"owner","username":"alice","name":"Alice Martin","kind":"admin"}"#
        app.launch()
        let toggle = app.switches["health.app.sample-notes"]
        XCTAssertTrue(toggle.waitForExistence(timeout: 30), "Settings › Health opened")
        toggle.switches.firstMatch.exists ? toggle.switches.firstMatch.tap() : toggle.tap()

        // the system's sheet, the first time on this simulator
        for sheet in [app, XCUIApplication(bundleIdentifier: "com.apple.HealthPrivacyService")] {
            let all = sheet.descendants(matching: .any).matching(NSPredicate(format: "label == 'Turn On All'")).firstMatch
            if all.waitForExistence(timeout: 12) {
                all.tap()
                sheet.buttons["Allow"].firstMatch.tap()
                break
            }
        }
        XCTAssertTrue(app.buttons["health.sync.sample-notes"].waitForExistence(timeout: 20), "it is on")
        let nothing = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Apple Health has nothing to send yet'")).firstMatch
        XCTAssertTrue(nothing.waitForExistence(timeout: 20), "the queries ended, with no data and no error")
        XCTAssertEqual(app.state, .runningForeground)
    }
}
