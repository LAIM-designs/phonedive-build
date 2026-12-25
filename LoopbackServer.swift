import Foundation
import UIKit

@_silgen_name("pd_loopback_start") private func pd_loopback_start()
@_silgen_name("pd_loopback_stop") private func pd_loopback_stop()
@_silgen_name("pd_loopback_state") private func pd_loopback_state() -> Int32

/// Answers the "Loopback" tunnel of the WireGuard app (loopback/src/lib.rs).
/// The port is freed when PhoneDive goes to the background with nothing to do,
/// so siboot, SideInstaller or SideStore can answer the same tunnel.
@MainActor
enum LoopbackServer {
    private static var observers: [NSObjectProtocol] = []

    static var portTaken: Bool { pd_loopback_state() == 2 }

    static func start() { pd_loopback_start() }

    static func begin() {
        start()
        guard observers.isEmpty else { return }
        let center = NotificationCenter.default
        observers.append(center.addObserver(forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { start() }
        })
        observers.append(center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated {
                let agent = PhoneDiveAgent.shared
                let phone = agent.controller
                guard !agent.sessionActive, !phone.pairing, !phone.connecting, !phone.preparingDDI else { return }
                pd_loopback_stop()
            }
        })
    }

    /// WireGuard needs a moment for its first handshake, so ask a few times.
    static func reachesPhone() async -> Bool {
        start()
        let tries = UserVPNLoopbackProbe.hasOtherVPN() ? 8 : 1
        for attempt in 0..<tries {
            if await UserVPNLoopbackProbe.returns() { return true }
            if attempt + 1 < tries { try? await Task.sleep(for: .milliseconds(300)) }
        }
        return false
    }

    static var help: String {
        portTaken
            ? "Another app is using Loopback. Close a-Shell, SideInstaller and SideStore in the App Switcher, then try again."
            : "Loopback is off. Join Wi-Fi, turn off Airplane Mode, turn on Loopback in WireGuard, then come back."
    }
}
