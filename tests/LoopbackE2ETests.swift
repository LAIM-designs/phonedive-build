import XCTest
@testable import PhoneDiveLogic

final class LoopbackE2ETests: XCTestCase {
    /// PhoneDive's own check, over a real WireGuard tunnel.
    func testAppFindsTheTunnel() async throws {
        guard ProcessInfo.processInfo.environment["PD_TUNNEL"] == "1" else { throw XCTSkip("needs the tunnel") }
        XCTAssertTrue(UserVPNLoopbackProbe.hasOtherVPN())
        let found = await UserVPNLoopbackProbe.returns()
        XCTAssertTrue(found)
    }
}
