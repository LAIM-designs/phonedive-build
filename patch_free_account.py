#!/usr/bin/env python3
"""Make a PhoneDive source tree signable with a free Apple Account.

Free accounts cannot sign Network Extensions, so the embedded tunnel is removed.
The free WireGuard app carries the tunnel instead, and PhoneDive answers it itself.
Every edit must match exactly once, or the build stops.
"""
import pathlib
import shutil
import sys

here = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(sys.argv[1]) / "ios"


def edit(name, *changes):
    path = root / name
    text = path.read_text(encoding="utf-8")
    for old, new in changes:
        if text.count(old) != 1:
            raise SystemExit(f"{name}: expected 1 match, found {text.count(old)}: {old[:70]!r}")
        text = text.replace(old, new)
    path.write_text(text, encoding="utf-8")
    print("patched", name)


project = root / "project.yml"
text = project.read_text(encoding="utf-8")
start, end = text.index("  PhoneDiveTunnel:\n"), text.index("  PhoneDiveActivity:\n")
project.write_text(text[:start] + text[end:], encoding="utf-8")
edit("project.yml",
     ("      - target: PhoneDiveTunnel\n        embed: true\n", ""),
     ("        CODE_SIGN_ENTITLEMENTS: Templates/EmbeddedTunnel/Host.entitlements\n", ""),
     ("        PhoneDiveTunnel: all\n", ""),
     ("      - framework: .build/sdk/WebRTC.xcframework\n",
      "      - framework: .build/sdk/Loopback.xcframework\n        embed: true\n        codeSign: true\n"
      "      - framework: .build/sdk/WebRTC.xcframework\n"))
shutil.copy(here / "LoopbackServer.swift", root / "PhoneDiveApp/LoopbackServer.swift")
edit("PhoneDiveApp/PhoneDiveApp.swift",
     ("                    await agent.boot()\n", "                    LoopbackServer.begin()\n                    await agent.boot()\n"))
if "PhoneDiveTunnel" in project.read_text(encoding="utf-8"):
    raise SystemExit("project.yml still names the tunnel")

controller = (root / "PhoneDiveApp/PhoneController.swift").read_text(encoding="utf-8")
a = controller.index('        usingSharedVPN = false\n\n        statusMessage = L10n.t("ctrl.tunnel_starting")')
b = controller.index("    func stopTunnel() async {")
edit("PhoneDiveApp/PhoneController.swift",
     (controller[a:b],
      "        // Free-account build: WireGuard carries the only tunnel.\n"
      "        usingSharedVPN = false\n"
      "        lastError = LoopbackServer.help\n"
      "        statusMessage = LoopbackServer.help\n"
      '        recordTimeline("loopback-off")\n'
      "    }\n\n"),
     ("if UserVPNLoopbackProbe.hasOtherVPN(), await UserVPNLoopbackProbe.returns() {",
      "if await LoopbackServer.reachesPhone() {"),
     ("            let saved = (try? await NETunnelProviderManager.loadAllFromPreferences()) ?? []\n"
      "            tunnelProfileMissing = saved.isEmpty\n"
      "            if !loadOnly && !tunnelProfileMissing { await ensureTunnelUp() }\n",
      "            tunnelProfileMissing = false\n"
      "            if !loadOnly { await ensureTunnelUp() }\n"))

edit("PhoneDiveApp/Resources/en.lproj/Localizable.strings",
     ('"pair.step1" = "Allow the local connection";', '"pair.step1" = "Turn on Loopback";'),
     ('"pair.tunnel_body" = "iOS asks two questions: to add a VPN configuration, and to find devices on the local network. Tap Allow for each one. This connection stays inside this iPhone. It sends no data to the internet.";',
      '"pair.tunnel_body" = "Join Wi-Fi, open the WireGuard app and turn on Loopback. Come back here and tap Continue. If iOS asks about the local network, tap Allow.";'))
