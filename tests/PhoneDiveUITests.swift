import XCTest

@MainActor
final class PhoneDiveUITests: XCTestCase {
    let app = XCUIApplication()
    func shot(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name; a.lifetime = .keepAlways; add(a)
        print("SCREEN \(name):", app.staticTexts.allElementsBoundByIndex.prefix(40).map(\.label))
    }
    func allowAlerts() {
        let board = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        for _ in 0..<4 {
            let b = board.alerts.buttons.matching(NSPredicate(format: "label IN {'Allow','OK','Allow While Using App'}")).firstMatch
            guard b.waitForExistence(timeout: 2) else { return }
            b.tap()
        }
    }
    func testSetupReachesTheTunnel() {
        app.launch(); allowAlerts()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 20)); sleep(3); shot("1-first-screen")
        for name in ["Allow microphone", "Use a free Gemini key instead", "Check my iPhone"] {
            let b = app.buttons[name]
            print("BUTTON", name, b.exists)
            if b.exists { b.tap(); allowAlerts(); sleep(2); shot("2-after-\(name)") }
        }
        let check = app.buttons["Check my iPhone"]
        if app.navigationBars["iPhone Control"].exists == false, check.exists { check.tap(); sleep(2) }
        XCTAssertTrue(app.navigationBars["iPhone Control"].waitForExistence(timeout: 5))
        let connected = app.staticTexts["Connected (your VPN)"]
        if !connected.waitForExistence(timeout: 12), app.buttons["Continue"].exists { app.buttons["Continue"].tap() }
        XCTAssertTrue(connected.waitForExistence(timeout: 12), "tunnel not found by the app")
        allowAlerts(); sleep(4); shot("3-tunnel-connected")
        XCUIDevice.shared.press(.home); sleep(3); app.activate(); sleep(4); shot("4-back-from-background")
        XCTAssertEqual(app.state, .runningForeground)
    }
}
