import XCTest
@testable import OwnWingCore

/// Back to Home from a module: the item Home opened, the left-edge swipe (Android's `HomeReturnTest` holds the same cases).
final class ModuleReturnTests: XCTestCase {
    func testClosingTheItemGoesHome() {
        // Files: a file over its folder (folder 1 deep, the viewer one more)
        var r = HomeReturn()
        r.open(depth: 2)
        XCTAssertFalse(r.moved(to: 1), "the folder is there before the file opens over it")
        XCTAssertFalse(r.moved(to: 2), "the file")
        XCTAssertFalse(r.moved(to: 3), "a page opened from it")
        XCTAssertFalse(r.moved(to: 2), "back to it")
        XCTAssertTrue(r.moved(to: 1), "the file closed: Home")
        XCTAssertNil(r.item)
        XCTAssertFalse(r.moved(to: 0), "once")
    }

    func testAnItemAlreadyOnScreen() {
        // a note, an event, a contact: one page, there when the module appears
        var r = HomeReturn()
        r.open(depth: 1)
        XCTAssertFalse(r.moved(to: 1))
        XCTAssertTrue(r.moved(to: 0))
    }

    func testOpenedFromItsTile() {
        var r = HomeReturn()
        XCTAssertFalse(r.moved(to: 2))
        XCTAssertFalse(r.moved(to: 0))
        r.open(depth: 0)
        XCTAssertNil(r.item, "the module's first screen: nothing to come back from")
        XCTAssertFalse(r.moved(to: 0))
    }

    func testGoingOnInTheModule() {
        var r = HomeReturn()
        r.open(depth: 1)
        XCTAssertFalse(r.moved(to: 1))
        r.clear()
        XCTAssertFalse(r.moved(to: 0), "another tab: back is the module's own")
    }

    func testStackDepths() {
        var d = StackDepths()
        XCTAssertFalse(d.atRoot, "nothing reported: an extension's own back")
        d.set("drive", 0)
        XCTAssertTrue(d.atRoot)
        d.set("drive", 1)
        XCTAssertFalse(d.atRoot)
        d.set("drive", nil)
        d.set("shared", 0)
        XCTAssertTrue(d.atRoot, "the stack that left the screen no longer counts")
    }

    func testEdgeSwipe() {
        XCTAssertTrue(EdgeSwipe.commits(translation: 150, velocity: 0, width: 390))
        XCTAssertFalse(EdgeSwipe.commits(translation: 100, velocity: 0, width: 390))
        XCTAssertTrue(EdgeSwipe.commits(translation: 60, velocity: 900, width: 390), "a flick")
        XCTAssertFalse(EdgeSwipe.commits(translation: 20, velocity: 900, width: 390))
        XCTAssertFalse(EdgeSwipe.commits(translation: 300, velocity: -400, width: 390), "moving back")
        XCTAssertFalse(EdgeSwipe.commits(translation: 0, velocity: 0, width: 390))
    }
}
